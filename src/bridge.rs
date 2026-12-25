use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const MAX_WS_CONNECTIONS: usize = 16;
const MAX_COVER_URL_LEN: usize = 2048;

fn is_private_or_loopback_host(host: &str) -> bool {
    let h = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h == "0.0.0.0"
    {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.is_multicast()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
    }
    false
}

/// Strictly validates a cover image URL: only public `https://` or `http://` URLs,
/// no control characters/whitespace, no userinfo, and no loopback/private hosts.
fn is_valid_cover_url(url: &str) -> bool {
    if url.is_empty() || url.len() > MAX_COVER_URL_LEN {
        return false;
    }
    if url.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    let rest = if let Some(r) = url.strip_prefix("https://") {
        r
    } else if let Some(r) = url.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let authority = rest.split(&['/', '?', '#'][..]).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|s| &s[1..])
            .unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    !is_private_or_loopback_host(host)
}

fn is_allowed_ws_origin(origin: &str) -> bool {
    let o = origin.trim();
    if o.is_empty() {
        return false;
    }
    let low = o.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "https://soundcloud.com"
            | "https://music.yandex.ru"
            | "https://music.yandex.com"
            | "https://open.spotify.com"
    ) || low
        .strip_prefix("chrome-extension://")
        .map(|id| !id.is_empty() && !id.contains('/'))
        .unwrap_or(false)
        || low
            .strip_prefix("moz-extension://")
            .map(|id| !id.is_empty() && !id.contains('/'))
            .unwrap_or(false)
}

struct WsConnGuard(Arc<AtomicUsize>);
impl Drop for WsConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn download_cover_url(url: &str) -> Option<Vec<u8>> {
    if !is_valid_cover_url(url) {
        return None;
    }
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(g) = cache.lock() {
        if let Some(hit) = g.get(url) {
            return Some(hit.clone());
        }
    }
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "--max-time",
            "5",
            "--max-filesize",
            "10485760",
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
            "--url",
            url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < 1024 {
        return None;
    }
    if let Ok(mut g) = cache.lock() {
        if g.len() >= 64 {
            g.clear();
        }
        g.insert(url.to_string(), out.stdout.clone());
    }
    Some(out.stdout)
}

const CREATE_NO_WINDOW: u32 = 0x08000000;
pub const BRIDGE_WS_PORT: u16 = 41937;

#[derive(Debug, Clone, Default)]
pub struct BridgeSnapshot {
    pub connected: bool,
    pub app_name: String,
    pub browser: String,
    pub liked: bool,
    pub shuffle: bool,
    /// 0 = Off, 1 = List/All, 2 = Track/One
    pub repeat: u8,
    pub can_shuffle: bool,
    pub can_repeat: bool,
    pub volume: Option<f32>,
    pub cover_url: String,
    pub cover_bytes: Option<Arc<Vec<u8>>>,
    pub cover_ver: u64,
    pub updated_at: Option<Instant>,
    pub hold_until: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
pub enum BridgeCommand {
    ToggleLike,
    ToggleShuffle,
    ToggleRepeat,
    SetVolume(f32),
}

impl BridgeCommand {
    fn to_ws_json(self) -> String {
        match self {
            BridgeCommand::ToggleLike => r#"{"cmd":"toggle_like"}"#.to_string(),
            BridgeCommand::ToggleShuffle => r#"{"cmd":"toggle_shuffle"}"#.to_string(),
            BridgeCommand::ToggleRepeat => r#"{"cmd":"toggle_repeat"}"#.to_string(),
            BridgeCommand::SetVolume(v) => format!(r#"{{"cmd":"set_volume","value":{:.3}}}"#, v.clamp(0.0, 1.0)),
        }
    }
}

#[derive(Clone)]
pub struct MediaBridge {
    ws_state: Arc<Mutex<BridgeSnapshot>>,
    ws_cmds: Arc<Mutex<Vec<BridgeCommand>>>,
    cdp_state: Arc<Mutex<BridgeSnapshot>>,
    cdp_cmds: Arc<Mutex<Vec<BridgeCommand>>>,
}

fn is_browser_source(source_display_name: &str) -> bool {
    let s = source_display_name.to_lowercase();
    s.contains("chrome")
        || s.contains("firefox")
        || s.contains("edge")
        || s.contains("brave")
        || s.contains("opera")
        || s.contains("vivaldi")
}

impl MediaBridge {
    pub fn start() -> Self {
        let ws_state = Arc::new(Mutex::new(BridgeSnapshot::default()));
        let ws_cmds = Arc::new(Mutex::new(Vec::new()));
        let cdp_state = Arc::new(Mutex::new(BridgeSnapshot::default()));
        let cdp_cmds = Arc::new(Mutex::new(Vec::new()));

        // 1. Local WebSocket server for Browser Extension (ws://127.0.0.1:41937)
        let st_ws = Arc::clone(&ws_state);
        let cmd_ws = Arc::clone(&ws_cmds);
        thread::spawn(move || {
            run_ws_server(st_ws, cmd_ws);
        });

        // 2. Local CDP bridge poller for Desktop Electron apps (SoundCloud 9222, Yandex 9223, Spotify 9224)
        let st_cdp = Arc::clone(&cdp_state);
        let cmd_cdp = Arc::clone(&cdp_cmds);
        thread::spawn(move || {
            run_cdp_loop(st_cdp, cmd_cdp);
        });

        Self {
            ws_state,
            ws_cmds,
            cdp_state,
            cdp_cmds,
        }
    }

    fn read_slot(slot: &Arc<Mutex<BridgeSnapshot>>) -> BridgeSnapshot {
        let mut snap = slot.lock().map(|g| g.clone()).unwrap_or_default();
        if let Some(t) = snap.updated_at {
            if t.elapsed() > Duration::from_secs(30) {
                snap.connected = false;
            }
        } else {
            snap.connected = false;
        }
        snap
    }

    pub fn snapshot_for(&self, source_display_name: &str) -> BridgeSnapshot {
        if is_browser_source(source_display_name) {
            Self::read_slot(&self.ws_state)
        } else {
            let cdp = Self::read_slot(&self.cdp_state);
            if cdp.connected {
                cdp
            } else {
                Self::read_slot(&self.ws_state)
            }
        }
    }

    pub fn snapshot(&self) -> BridgeSnapshot {
        let cdp = Self::read_slot(&self.cdp_state);
        if cdp.connected {
            cdp
        } else {
            Self::read_slot(&self.ws_state)
        }
    }

    pub fn send_for(&self, source_display_name: &str, cmd: BridgeCommand) {
        let (state_arc, cmds_arc) = if is_browser_source(source_display_name) {
            (&self.ws_state, &self.ws_cmds)
        } else {
            (&self.cdp_state, &self.cdp_cmds)
        };
        if let Ok(mut q) = cmds_arc.lock() {
            q.push(cmd);
        }
        // Optimistic UI toggle + 450ms anti-flicker hold so stale in-flight poll packets can't revert it!
        if let Ok(mut g) = state_arc.lock() {
            g.hold_until = Some(Instant::now() + Duration::from_millis(450));
            match cmd {
                BridgeCommand::ToggleLike => g.liked = !g.liked,
                BridgeCommand::ToggleShuffle => g.shuffle = !g.shuffle,
                BridgeCommand::ToggleRepeat => {
                    if g.app_name == "SoundCloud" {
                        // SoundCloud native cycle: Off (0) -> Track (2) -> Playlist (1) -> Off (0)
                        g.repeat = match g.repeat {
                            0 => 2,
                            2 => 1,
                            _ => 0,
                        };
                    } else {
                        g.repeat = (g.repeat + 1) % 3;
                    }
                }
                BridgeCommand::SetVolume(v) => g.volume = Some(v.clamp(0.0, 1.0)),
            }
        }
    }
}

// ==================== Minimal Pure-Rust RFC 6455 WebSocket Helpers ====================

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn ws_send_text(stream: &mut TcpStream, text: &str, masked: bool) -> std::io::Result<()> {
    let payload = text.as_bytes();
    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(0x81); // FIN + Text
    let mask_bit = if masked { 0x80 } else { 0x00 };
    if payload.len() < 126 {
        frame.push(mask_bit | (payload.len() as u8));
    } else if payload.len() < 65536 {
        frame.push(mask_bit | 126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        frame.push(mask_bit | 127);
        frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    if masked {
        let mask = [0x37u8, 0xFA, 0x21, 0x3D];
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i % 4]);
        }
    } else {
        frame.extend_from_slice(payload);
    }
    stream.write_all(&frame)
}

fn ws_read_text(stream: &mut TcpStream) -> Option<String> {
    let mut hdr = [0u8; 2];
    if stream.read_exact(&mut hdr).is_err() {
        return None;
    }
    let opcode = hdr[0] & 0x0F;
    if opcode == 0x8 {
        return None; // Close
    }
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as usize;
    if len == 126 {
        let mut b = [0u8; 2];
        stream.read_exact(&mut b).ok()?;
        len = u16::from_be_bytes(b) as usize;
    } else if len == 127 {
        let mut b = [0u8; 8];
        stream.read_exact(&mut b).ok()?;
        len = u64::from_be_bytes(b) as usize;
    }
    if len > 256 * 1024 {
        return None;
    }
    let mut mask = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask).ok()?;
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).ok()?;
    if masked {
        for (i, b) in buf.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
    }
    if opcode == 0x1 {
        String::from_utf8(buf).ok()
    } else {
        Some(String::new())
    }
}

// ==================== 1. Browser Extension WebSocket Server ====================

fn run_ws_server(state: Arc<Mutex<BridgeSnapshot>>, cmds: Arc<Mutex<Vec<BridgeCommand>>>) {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", BRIDGE_WS_PORT)) else {
        return;
    };
    let active_conns = Arc::new(AtomicUsize::new(0));
    for incoming in listener.incoming() {
        let Ok(mut stream) = incoming else { continue };
        // Enforce a hard cap on concurrent WebSocket connections/threads
        let prev = active_conns.fetch_add(1, Ordering::AcqRel);
        if prev >= MAX_WS_CONNECTIONS {
            active_conns.fetch_sub(1, Ordering::AcqRel);
            let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n");
            continue;
        }
        let guard = WsConnGuard(Arc::clone(&active_conns));
        let st = Arc::clone(&state);
        let cm = Arc::clone(&cmds);
        thread::spawn(move || {
            let _conn_guard = guard;
            let _ = stream.set_read_timeout(Some(Duration::from_millis(120)));
            let mut req_buf = [0u8; 2048];
            let Ok(n) = stream.read(&mut req_buf) else {
                return;
            };
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let origin = req.lines().find_map(|l| {
                let low = l.to_ascii_lowercase();
                if low.starts_with("origin:") {
                    Some(l.split_once(':')?.1.trim().to_string())
                } else {
                    None
                }
            });
            if !origin.as_deref().map(is_allowed_ws_origin).unwrap_or(false) {
                let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
                return;
            }
            let key = req.lines().find_map(|l| {
                let low = l.to_ascii_lowercase();
                if low.starts_with("sec-websocket-key:") {
                    Some(l.split_once(':')?.1.trim().to_string())
                } else {
                    None
                }
            });
            let Some(key) = key else { return };
            let accept_src = format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key);
            let accept = base64_encode(&sha1(accept_src.as_bytes()));
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                accept
            );
            if stream.write_all(resp.as_bytes()).is_err() {
                return;
            }

            loop {
                // Flush pending commands to browser extension
                let to_send: Vec<BridgeCommand> = cm
                    .lock()
                    .map(|mut q| std::mem::take(&mut *q))
                    .unwrap_or_default();
                for c in to_send {
                    let msg = c.to_ws_json();
                    if ws_send_text(&mut stream, &msg, false).is_err() {
                        return;
                    }
                }

                // Read state update from browser extension
                if let Some(txt) = ws_read_text(&mut stream) {
                    if !txt.is_empty() {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                            if let Ok(mut g) = st.lock() {
                                g.connected = true;
                                g.updated_at = Some(Instant::now());
                                if let Some(a) = v.get("app").and_then(|x| x.as_str()) {
                                    g.app_name = a.to_string();
                                }
                                if let Some(br) = v.get("browser").and_then(|x| x.as_str()) {
                                    g.browser = br.to_lowercase();
                                }
                                let held = g
                                    .hold_until
                                    .map(|t| Instant::now() < t)
                                    .unwrap_or(false);
                                if !held {
                                    if let Some(l) = v.get("liked").and_then(|x| x.as_bool()) {
                                        g.liked = l;
                                    }
                                    if let Some(s) = v.get("shuffle").and_then(|x| x.as_bool()) {
                                        g.shuffle = s;
                                    }
                                    if let Some(r) = v.get("repeat").and_then(|x| x.as_u64()) {
                                        g.repeat = (r as u8).min(2);
                                    }
                                    if let Some(vol) = v.get("volume").and_then(|x| x.as_f64()) {
                                        let incoming = (vol as f32).clamp(0.0, 1.0);
                                        let ignore_quant = match g.volume {
                                            Some(cur)
                                                if incoming > 0.01
                                                    && incoming < 0.99
                                                    && (incoming - cur).abs() <= 0.015 =>
                                            {
                                                true
                                            }
                                            _ => false,
                                        };
                                        if !ignore_quant {
                                            g.volume = Some(incoming);
                                        }
                                    }
                                }
                                if let Some(cu) = v.get("cover_url").and_then(|x| x.as_str()) {
                                    if cu.is_empty() && !g.cover_url.is_empty() {
                                        g.cover_url.clear();
                                        g.cover_bytes = None;
                                        g.cover_ver = g.cover_ver.wrapping_add(1);
                                    } else if is_valid_cover_url(cu) && cu != g.cover_url {
                                        g.cover_url = cu.to_string();
                                        let url_owned = cu.to_string();
                                        let st_dl = Arc::clone(&st);
                                        thread::spawn(move || {
                                            if let Some(bytes) = download_cover_url(&url_owned) {
                                                if let Ok(mut g2) = st_dl.lock() {
                                                    if g2.cover_url == url_owned {
                                                        g2.cover_bytes = Some(Arc::new(bytes));
                                                        g2.cover_ver = g2.cover_ver.wrapping_add(1);
                                                    }
                                                }
                                            }
                                        });
                                    }
                                }
                                g.can_shuffle = v
                                    .get("can_shuffle")
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(true);
                                g.can_repeat = v
                                    .get("can_repeat")
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(true);
                            }
                        }
                    }
                } else {
                    // Timeout is normal; check if connection is still alive on next write or sleep briefly
                    thread::sleep(Duration::from_millis(60));
                }
            }
        });
    }
}

// ==================== 2. Desktop CDP Bridge (SoundCloud / Yandex / Spotify) ====================

fn cdp_query_js() -> &'static str {
    r#"(function(){
        const h = location.hostname || '';
        let liked = false, shuffle = false, repeat = 0, can_shuffle = false, can_repeat = false, app = '';
        if (h.includes('soundcloud')) {
            app = 'SoundCloud';
            const lb = document.querySelector('.playbackSoundBadge__like') || document.querySelector('.playControls button.sc-button-like');
            if (lb) liked = lb.classList.contains('sc-button-selected') || lb.getAttribute('aria-pressed') === 'true';
            const sb = document.querySelector('.shuffleControl');
            can_shuffle = !!(sb && !sb.disabled);
            if (sb) shuffle = sb.classList.contains('m-shuffling');
            const rb = document.querySelector('.repeatControl');
            can_repeat = !!(rb && !rb.disabled);
            if (rb) repeat = rb.classList.contains('m-one') ? 2 : (rb.classList.contains('m-all') ? 1 : 0);
        } else if (h.includes('yandex') || document.title.includes('Яндекс')) {
            app = 'Яндекс Музыка';
            const bar = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"], [class*="PlayerBarDesktop"], [class*="VibePlayerBar"], section[class*="PlayerBar"]');
            const lb = (bar && bar.querySelector('button[data-test-id="LIKE_BUTTON"]'))
                || Array.from(document.querySelectorAll('button[data-test-id="LIKE_BUTTON"]')).pop()
                || document.querySelector('button[aria-label*="Нравится"]');
            if (lb) liked = lb.getAttribute('aria-pressed') === 'true' || lb.classList.contains('d-like_on');
            const sb = document.querySelector('button[data-test-id^="SHUFFLE_BUTTON"]') || document.querySelector('button[aria-label*="случайн"], button[aria-label*="Перемеш"]');
            can_shuffle = !!(sb && !sb.disabled);
            if (sb) {
                const sdt = (sb.getAttribute('data-test-id') || '');
                shuffle = sdt.includes('_ON') || sb.getAttribute('aria-pressed') === 'true';
            }
            const rb = document.querySelector('button[data-test-id^="REPEAT_BUTTON"]') || document.querySelector('button[aria-label*="Повтор"]');
            can_repeat = !!(rb && !rb.disabled);
            if (rb) {
                const rdt = (rb.getAttribute('data-test-id') || '');
                const ar = (rb.getAttribute('aria-label') || '').toLowerCase();
                repeat = (rdt.includes('ONE') || ar.includes('трек') || ar.includes('one')) ? 2
                    : (rdt.includes('CONTEXT') || rdt.includes('ALL') || rb.getAttribute('aria-pressed') === 'true' ? 1 : 0);
            }
        } else if (h.includes('spotify')) {
            app = 'Spotify';
            const lb = document.querySelector('button[data-testid="add-button"], button[aria-label*="Save to"], button[aria-label*="Remove from"]');
            if (lb) liked = lb.getAttribute('aria-checked') === 'true';
            const sb = document.querySelector('button[data-testid="control-button-shuffle"]');
            can_shuffle = !!(sb && !sb.disabled);
            if (sb) shuffle = sb.getAttribute('aria-checked') === 'true';
            const rb = document.querySelector('button[data-testid="control-button-repeat"]');
            can_repeat = !!(rb && !rb.disabled);
            if (rb) {
                const st = rb.getAttribute('aria-checked');
                repeat = st === 'mixed' ? 2 : (st === 'true' ? 1 : 0);
            }
        }
        return JSON.stringify({app, liked, shuffle, repeat, can_shuffle, can_repeat});
    })()"#
}

fn cdp_cmd_js(cmd: BridgeCommand) -> &'static str {
    match cmd {
        BridgeCommand::ToggleLike => {
            r#"(function(){
                const h = location.hostname || '';
                let b = null;
                if (h.includes('soundcloud')) {
                    b = document.querySelector('.playControls__soundBadge .playbackSoundBadge__like')
                        || document.querySelector('.playControls button.sc-button-like');
                } else if (h.includes('yandex') || document.title.includes('Яндекс')) {
                    const bar = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"], [class*="PlayerBarDesktop"], [class*="VibePlayerBar"], section[class*="PlayerBar"]');
                    b = (bar && bar.querySelector('button[data-test-id="LIKE_BUTTON"]'))
                        || Array.from(document.querySelectorAll('button[data-test-id="LIKE_BUTTON"]')).pop()
                        || document.querySelector('button[aria-label*="Нравится"]');
                } else if (h.includes('spotify')) {
                    b = document.querySelector('button[data-testid="add-button"]');
                }
                if (b) b.click();
            })()"#
        }
        BridgeCommand::ToggleShuffle => {
            r#"(function(){
                const b = document.querySelector('button[data-test-id^="SHUFFLE_BUTTON"]')
                    || document.querySelector('.shuffleControl, button[data-testid="control-button-shuffle"]')
                    || document.querySelector('button[aria-label*="случайн"], button[aria-label*="Перемеш"]');
                if (b) b.click();
            })()"#
        }
        BridgeCommand::ToggleRepeat => {
            r#"(function(){
                const b = document.querySelector('button[data-test-id^="REPEAT_BUTTON"]')
                    || document.querySelector('.repeatControl, button[data-testid="control-button-repeat"]')
                    || document.querySelector('button[aria-label*="Повтор"]');
                if (b) b.click();
            })()"#
        }
        BridgeCommand::SetVolume(_) => "(function(){})()",
    }
}

fn fetch_cdp_ws_path(port: u16) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(120),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let req = format!("GET /json HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", port);
    stream.write_all(req.as_bytes()).ok()?;
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    let body = resp.split_once("\r\n\r\n")?.1;
    let arr: Vec<serde_json::Value> = serde_json::from_str(body).ok()?;
    for item in arr {
        if item.get("type").and_then(|v| v.as_str()) == Some("page") {
            if let Some(ws) = item.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
                if let Some(pos) = ws.find("/devtools/") {
                    return Some(ws[pos..].to_string());
                }
            }
        }
    }
    None
}

fn run_cdp_loop(state: Arc<Mutex<BridgeSnapshot>>, cmds: Arc<Mutex<Vec<BridgeCommand>>>) {
    let ports = [9222u16, 9223, 9224];
    loop {
        let mut connected_any = false;
        for port in ports {
            let Some(ws_path) = fetch_cdp_ws_path(port) else {
                continue;
            };
            let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
            let hs = format!(
                "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
                ws_path, port
            );
            if stream.write_all(hs.as_bytes()).is_err() {
                continue;
            }
            let mut hbuf = [0u8; 1024];
            if stream.read(&mut hbuf).is_err() {
                continue;
            }

            connected_any = true;
            let mut msg_id = 1u64;
            let mut last_poll = Instant::now() - Duration::from_secs(5);
            loop {
                // Execute pending commands immediately
                let to_send: Vec<BridgeCommand> = cmds
                    .lock()
                    .map(|mut q| std::mem::take(&mut *q))
                    .unwrap_or_default();
                for c in to_send {
                    let expr = serde_json::to_string(cdp_cmd_js(c)).unwrap_or_default();
                    let payload = format!(
                        r#"{{"id":{},"method":"Runtime.evaluate","params":{{"expression":{}}}}}"#,
                        msg_id, expr
                    );
                    msg_id += 1;
                    if ws_send_text(&mut stream, &payload, true).is_err() {
                        break;
                    }
                    let _ = ws_read_text(&mut stream);
                }

                // Poll state every 1.2s
                if last_poll.elapsed() >= Duration::from_millis(1200) {
                    last_poll = Instant::now();
                    let expr = serde_json::to_string(cdp_query_js()).unwrap_or_default();
                    let payload = format!(
                        r#"{{"id":{},"method":"Runtime.evaluate","params":{{"expression":{},"returnByValue":true}}}}"#,
                        msg_id, expr
                    );
                    msg_id += 1;
                    if ws_send_text(&mut stream, &payload, true).is_err() {
                        break;
                    }
                    if let Some(resp) = ws_read_text(&mut stream) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&resp) {
                            if let Some(s) = v
                                .pointer("/result/result/value")
                                .and_then(|x| x.as_str())
                            {
                                if let Ok(st_json) = serde_json::from_str::<serde_json::Value>(s) {
                                    if let Ok(mut g) = state.lock() {
                                        g.connected = true;
                                        g.updated_at = Some(Instant::now());
                                        if let Some(a) = st_json.get("app").and_then(|x| x.as_str()) {
                                            g.app_name = a.to_string();
                                        }
                                        if let Some(l) = st_json.get("liked").and_then(|x| x.as_bool()) {
                                            g.liked = l;
                                        }
                                        if let Some(sh) = st_json.get("shuffle").and_then(|x| x.as_bool()) {
                                            g.shuffle = sh;
                                        }
                                        if let Some(rp) = st_json.get("repeat").and_then(|x| x.as_u64()) {
                                            g.repeat = (rp as u8).min(2);
                                        }
                                        g.can_shuffle = st_json
                                            .get("can_shuffle")
                                            .and_then(|x| x.as_bool())
                                            .unwrap_or(true);
                                        g.can_repeat = st_json
                                            .get("can_repeat")
                                            .and_then(|x| x.as_bool())
                                            .unwrap_or(true);
                                    }
                                }
                            }
                        }
                    } else {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(120));
            }
        }
        thread::sleep(Duration::from_secs(if connected_any { 1 } else { 4 }));
    }
}

// ==================== 3. One-Click Desktop Shortcut Patcher ====================

/// Finds SoundCloud, Yandex Music, and Spotify shortcuts in Start Menu, Desktop & Taskbar
/// (matching ASCII TargetPath so Cyrillic filenames like "Яндекс Музыка.lnk" always match!)
/// and appends `--remote-debugging-port=9222/9223/9224` so CDP works automatically!
pub fn patch_desktop_shortcuts() -> usize {
    let ps = r#"
$wsh = New-Object -ComObject WScript.Shell
$dirs = @(
    "$env:APPDATA\Microsoft\Windows\Start Menu\Programs",
    "$env:USERPROFILE\Desktop",
    "$env:PROGRAMDATA\Microsoft\Windows\Start Menu\Programs",
    "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
)
$rules = @(
    @{ Match = 'soundcloud|soundcouch'; Port = 9222 },
    @{ Match = 'yandex'; Port = 9223 },
    @{ Match = 'spotify'; Port = 9224 }
)
$browsers = 'firefox\.exe|chrome\.exe|msedge\.exe|brave\.exe|opera\.exe|vivaldi\.exe|browser\.exe|chromium\.exe|waterfox\.exe|zen\.exe'
$count = 0
foreach ($d in $dirs) {
    if (-not (Test-Path $d)) { continue }
    Get-ChildItem -Path $d -Filter *.lnk -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
        try {
            $sc = $wsh.CreateShortcut($_.FullName)
            $tp = ($sc.TargetPath + "").ToLower()
            # NEVER patch browser or PWA shortcuts (prevents "under remote control" warning in Firefox/Chrome!)
            if ($tp -match $browsers) {
                if ($sc.Arguments -match '--remote-debugging-port=\d+') {
                    $sc.Arguments = ($sc.Arguments -replace '\s*--remote-debugging-port=\d+', '').Trim()
                    $sc.Save()
                }
                return
            }
            $hay = ($_.Name + " " + $tp).ToLower()
            foreach ($r in $rules) {
                if ($hay -match $r.Match) {
                    $flag = "--remote-debugging-port=$($r.Port)"
                    if ($sc.Arguments -notmatch '--remote-debugging-port=') {
                        $sc.Arguments = ($sc.Arguments + " " + $flag).Trim()
                        $sc.Save()
                        $count++
                    }
                }
            }
        } catch {}
    }
}
Write-Output $count
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    out.ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
        .unwrap_or(0)
}

/// Reverts any `--remote-debugging-port=9222/9223/9224` flags added to desktop `.lnk` shortcuts during `--uninstall`.
pub fn unpatch_desktop_shortcuts() {
    let ps = r#"
$wsh = New-Object -ComObject WScript.Shell
$dirs = @(
    "$env:APPDATA\Microsoft\Windows\Start Menu\Programs",
    "$env:USERPROFILE\Desktop",
    "$env:PROGRAMDATA\Microsoft\Windows\Start Menu\Programs",
    "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
)
foreach ($d in $dirs) {
    if (-not (Test-Path $d)) { continue }
    Get-ChildItem -Path $d -Filter *.lnk -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
        try {
            $sc = $wsh.CreateShortcut($_.FullName)
            if ($sc.Arguments -match '--remote-debugging-port=(9222|9223|9224)') {
                $sc.Arguments = ($sc.Arguments -replace '\s*--remote-debugging-port=(9222|9223|9224)', '').Trim()
                $sc.Save()
            }
        } catch {}
    }
}
"#;
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// Extracts the built-in browser extension + Russian setup guide to `%APPDATA%\UsagiIsland\browser-extension`,
/// copies the folder path to clipboard, and opens Explorer so the user can install it in 2 clicks.
pub fn install_extension_helper() -> String {
    const MANIFEST: &str = include_str!("../browser-extension/manifest.json");
    const CONTENT: &str = include_str!("../browser-extension/content.js");
    const GUIDE: &str = "=== Установка расширения Usagi Island (10 секунд) ===\r\n\
\r\n\
Поддерживает: SoundCloud (вкладка и Chrome PWA), Яндекс Музыка (веб), Spotify (веб).\r\n\
\r\n\
Для Chrome / Edge / Brave / Яндекс.Браузера:\r\n\
1. Откройте в браузере страницу:  chrome://extensions\r\n\
2. В правом верхнем углу включите «Режим разработчика» (Developer mode).\r\n\
3. Нажмите «Загрузить распакованное расширение» (Load unpacked).\r\n\
4. Вставьте путь к этой папке (он уже скопирован в буфер обмена — просто нажмите Ctrl+V и Enter) и нажмите «Выбор папки».\r\n\
5. Обновите вкладку или PWA SoundCloud (F5) — кнопки Лайк, Shuffle и Repeat сразу заработают!\r\n\
\r\n\
Для Firefox:\r\n\
1. Откройте about:debugging#/runtime/this-firefox\r\n\
2. Нажмите «Загрузить временное дополнение...» и выберите manifest.json из этой папки.\r\n";

    let base = std::env::var("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let ext_dir = base.join("UsagiIsland").join("browser-extension");
    let _ = std::fs::create_dir_all(&ext_dir);
    let _ = std::fs::write(ext_dir.join("manifest.json"), MANIFEST);
    let _ = std::fs::write(ext_dir.join("content.js"), CONTENT);
    let _ = std::fs::write(ext_dir.join("README_INSTALL.txt"), GUIDE);

    let path_str = ext_dir.to_string_lossy().to_string();
    let ps = format!(
        "Set-Clipboard -Value '{}'",
        path_str.replace('\'', "''")
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let _ = Command::new("explorer.exe").arg(&ext_dir).spawn();
    path_str
}
