use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

use crate::player_bridge::{
    detect_player_kind, invoke_desktop_control, query_desktop_playback_modes,
    query_desktop_timeline, DesktopPlayerKind,
};
use crate::volume::query_or_set_app_volume;

pub fn friendly_app_name(app_id: &str) -> String {
    let low = app_id.to_lowercase();
    if low.contains("soundcloud") || low.contains("soundcouch") {
        "SoundCloud".to_string()
    } else if low.contains("yandex") || low.contains("яндекс") {
        "Яндекс Музыка".to_string()
    } else if low.contains("spotify") {
        "Spotify".to_string()
    } else if low.contains("firefox") || low.contains("308046b0af4a39cb") {
        "Firefox".to_string()
    } else if low.contains("chrome") {
        "Chrome".to_string()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".to_string()
    } else {
        app_id
            .split('!')
            .next()
            .unwrap_or("Media")
            .split('.')
            .last()
            .unwrap_or("Media")
            .to_string()
    }
}

#[derive(Debug, Clone)]
pub struct MediaState {
    pub has_session: bool,
    pub is_playing: bool,
    pub source_app_id: String,
    pub source_display_name: String,
    pub session_index: usize,
    pub session_count: usize,
    pub app_volume: Option<f32>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub shuffle_active: bool,
    /// 0 = None, 1 = List, 2 = Track
    pub repeat_mode: u8,
    pub liked: bool,
    pub can_shuffle: bool,
    pub can_repeat: bool,
    pub bridge_connected: bool,
    pub sample_instant: Option<Instant>,
    pub cover_bytes: Option<Arc<Vec<u8>>>,
    pub hd_cover_key: String,
    pub cover_version: u64,
    pub accent_rgb: [f32; 3],
    pub secondary_rgb: [f32; 3],
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            has_session: false,
            is_playing: false,
            source_app_id: String::new(),
            source_display_name: String::new(),
            session_index: 0,
            session_count: 0,
            app_volume: None,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            position_secs: 0.0,
            duration_secs: 0.0,
            shuffle_active: false,
            repeat_mode: 0,
            liked: false,
            can_shuffle: true,
            can_repeat: true,
            bridge_connected: false,
            sample_instant: None,
            cover_bytes: None,
            hd_cover_key: String::new(),
            cover_version: 0,
            accent_rgb: [0.42, 0.74, 1.0],
            secondary_rgb: [0.16, 0.22, 0.34],
        }
    }
}

impl MediaState {
    pub fn live_position_secs(&self) -> f64 {
        let mut pos = self.position_secs;
        if self.is_playing {
            if let Some(t0) = self.sample_instant {
                pos += t0.elapsed().as_secs_f64();
            }
        }
        if self.duration_secs > 0.0 {
            pos.clamp(0.0, self.duration_secs)
        } else {
            pos.max(0.0)
        }
    }

    pub fn progress_ratio(&self) -> f32 {
        if self.duration_secs > 0.5 {
            (self.live_position_secs() / self.duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    PrevSession,
    NextSession,
    SetVolume(f32),
    SeekRatio(f64),
}

pub struct MediaController {
    pub state: Arc<Mutex<MediaState>>,
    cmd_tx: mpsc::Sender<MediaCommand>,
}

impl MediaController {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(MediaState::default()));
        let (cmd_tx, cmd_rx) = mpsc::channel::<MediaCommand>();
        let state_bg = Arc::clone(&state);

        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            media_loop(state_bg, cmd_rx);
            unsafe {
                CoUninitialize();
            }
        });

        Self { state, cmd_tx }
    }

    pub fn send(&self, cmd: MediaCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    /// Immediately updates the local timeline state on seek release so there is
    /// zero snap-back while SMTC/UIA confirms the new position.
    pub fn set_optimistic_position_ratio(&self, ratio: f64) {
        if let Ok(mut st) = self.state.lock() {
            if st.duration_secs > 0.5 {
                st.position_secs = (ratio.clamp(0.0, 1.0) * st.duration_secs).clamp(0.0, st.duration_secs);
                st.sample_instant = Some(Instant::now());
            }
        }
    }

    pub fn snapshot(&self) -> MediaState {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

fn current_utc_filetime_100ns() -> i64 {
    unsafe {
        let ft = GetSystemTimeAsFileTime();
        ((ft.dwHighDateTime as i64) << 32) | (ft.dwLowDateTime as i64)
    }
}

fn pick_session_with_override(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    preferred: Option<&(String, usize, bool)>,
) -> Option<(GlobalSystemMediaTransportControlsSession, usize, usize)> {
    if let Ok(sessions) = mgr.GetSessions() {
        let count = sessions.Size().unwrap_or(0) as usize;
        if count == 0 {
            return None;
        }
        if let Some((pref_app, pref_idx, is_manual)) = preferred {
            // Find the preferred session first
            let mut pref_match: Option<(GlobalSystemMediaTransportControlsSession, usize)> = None;
            if *pref_idx < count {
                if let Ok(s) = sessions.GetAt(*pref_idx as u32) {
                    let app = s
                        .SourceAppUserModelId()
                        .map(|h| h.to_string())
                        .unwrap_or_default();
                    if &app == pref_app {
                        pref_match = Some((s, *pref_idx));
                    }
                }
            }
            if pref_match.is_none() {
                for i in 0..count {
                    if let Ok(s) = sessions.GetAt(i as u32) {
                        let app = s
                            .SourceAppUserModelId()
                            .map(|h| h.to_string())
                            .unwrap_or_default();
                        if &app == pref_app {
                            pref_match = Some((s, i));
                            break;
                        }
                    }
                }
            }
            if let Some((ps, pidx)) = pref_match {
                let pref_playing = ps
                    .GetPlaybackInfo()
                    .and_then(|info| info.PlaybackStatus())
                    .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    .unwrap_or(false);
                if pref_playing || *is_manual {
                    return Some((ps, pidx, count));
                }
                // Preferred is paused: if ANOTHER session is actively Playing, auto-follow it!
                // If all other sessions are also paused, stay pinned on preferred!
                for i in 0..count {
                    if i == pidx {
                        continue;
                    }
                    if let Ok(s) = sessions.GetAt(i as u32) {
                        let playing = s
                            .GetPlaybackInfo()
                            .and_then(|info| info.PlaybackStatus())
                            .map(|st| {
                                st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                            })
                            .unwrap_or(false);
                        if playing {
                            return Some((s, i, count));
                        }
                    }
                }
                return Some((ps, pidx, count));
            }
        }
        let mut best: Option<(i32, usize, GlobalSystemMediaTransportControlsSession)> = None;
        for i in 0..count {
            let Ok(s) = sessions.GetAt(i as u32) else {
                continue;
            };
            let app = s
                .SourceAppUserModelId()
                .map(|h| h.to_string().to_lowercase())
                .unwrap_or_default();
            let playing = s
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                .unwrap_or(false);
            let is_music_app = app.contains("soundcloud")
                || app.contains("yandex")
                || app.contains("spotify")
                || app.contains("aimp")
                || app.contains("music");
            let score = (if playing { 100 } else { 0 }) + (if is_music_app { 20 } else { 0 });
            if best.as_ref().map(|(sc, _, _)| score > *sc).unwrap_or(true) {
                best = Some((score, i, s));
            }
        }
        if let Some((_, idx, s)) = best {
            return Some((s, idx, count));
        }
    }
    mgr.GetCurrentSession().ok().map(|s| (s, 0, 1))
}

fn read_thumbnail_bytes(thumb: &IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 6 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn extract_cover_palette(bytes: &[u8]) -> Option<([f32; 3], [f32; 3])> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, 16, 16, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;

        let mut pixels = [0u8; 16 * 16 * 4];
        conv.CopyPixels(std::ptr::null(), 16 * 4, &mut pixels)
            .ok()?;

        let mut best_score = -1.0f32;
        let mut vibrant = [0.42f32, 0.74, 1.0];
        let mut avg_r = 0.0f32;
        let mut avg_g = 0.0f32;
        let mut avg_b = 0.0f32;
        let mut count = 0.0f32;

        for px in pixels.chunks_exact(4) {
            let b = px[0] as f32 / 255.0;
            let g = px[1] as f32 / 255.0;
            let r = px[2] as f32 / 255.0;

            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let sat = if max_c > 0.01 {
                (max_c - min_c) / max_c
            } else {
                0.0
            };

            avg_r += r;
            avg_g += g;
            avg_b += b;
            count += 1.0;

            if lum > 0.12 && lum < 0.90 {
                let score = sat * 2.2 + (1.0 - (lum - 0.55).abs());
                if score > best_score {
                    best_score = score;
                    vibrant = [r, g, b];
                }
            }
        }

        if count > 0.0 {
            avg_r /= count;
            avg_g /= count;
            avg_b /= count;
        }

        let max_v = vibrant[0].max(vibrant[1]).max(vibrant[2]).max(0.01);
        if max_v < 0.65 {
            let boost = 0.75 / max_v;
            vibrant[0] = (vibrant[0] * boost).min(1.0);
            vibrant[1] = (vibrant[1] * boost).min(1.0);
            vibrant[2] = (vibrant[2] * boost).min(1.0);
        }

        let secondary = [
            (avg_r * 0.65 + vibrant[0] * 0.20).clamp(0.06, 0.65),
            (avg_g * 0.65 + vibrant[1] * 0.20).clamp(0.06, 0.65),
            (avg_b * 0.65 + vibrant[2] * 0.20).clamp(0.08, 0.70),
        ];

        Some((vibrant, secondary))
    }
}

static LAST_SEEK: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_VOL_SET: Mutex<Option<Instant>> = Mutex::new(None);

fn dispatch_cmd(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    state: &Arc<Mutex<MediaState>>,
    preferred: &mut Option<(String, usize, bool)>,
    cmd: MediaCommand,
) {
    if matches!(cmd, MediaCommand::PrevSession | MediaCommand::NextSession) {
        if let Ok(sessions) = mgr.GetSessions() {
            let count = sessions.Size().unwrap_or(0) as usize;
            if count > 1 {
                let cur_idx = state.lock().map(|g| g.session_index).unwrap_or(0);
                let next_idx = if matches!(cmd, MediaCommand::PrevSession) {
                    (cur_idx + count - 1) % count
                } else {
                    (cur_idx + 1) % count
                };
                if let Ok(s) = sessions.GetAt(next_idx as u32) {
                    if let Ok(app) = s.SourceAppUserModelId() {
                        *preferred = Some((app.to_string(), next_idx, true));
                        if let Ok(mut g) = state.lock() {
                            g.session_index = next_idx;
                            g.shuffle_active = false;
                            g.repeat_mode = 0;
                        }
                    }
                }
            }
        }
        return;
    }

    let Some((session, sess_idx, _)) = pick_session_with_override(mgr, preferred.as_ref()) else {
        return;
    };
    let app_id = session
        .SourceAppUserModelId()
        .map(|h| h.to_string())
        .unwrap_or_default();
    let kind = detect_player_kind(&app_id);

    match cmd {
        MediaCommand::SetVolume(v) => {
            if let Ok(mut lv) = LAST_VOL_SET.lock() {
                *lv = Some(Instant::now());
            }
            if let Some(new_v) = query_or_set_app_volume(&app_id, Some(v)) {
                if let Ok(mut g) = state.lock() {
                    g.app_volume = Some(new_v);
                }
            }
        }
        MediaCommand::PrevSession | MediaCommand::NextSession => {}
        MediaCommand::TogglePlayPause => {
            // Keep focus on this session when pausing so clicking Play again resumes it instead of jumping to another paused app!
            *preferred = Some((app_id.clone(), sess_idx, false));
            let _ = session.TryTogglePlayPauseAsync().and_then(|op| op.get());
        }
        MediaCommand::Next => {
            let _ = session.TrySkipNextAsync().and_then(|op| op.get());
        }
        MediaCommand::Previous => {
            let _ = session.TrySkipPreviousAsync().and_then(|op| op.get());
        }
        MediaCommand::ToggleShuffle => {
            let cur = state.lock().map(|g| g.shuffle_active).unwrap_or(false);
            if kind != DesktopPlayerKind::Other {
                if invoke_desktop_control(kind, true) {
                    // Optimistic update first for instant UI feel, then read back real app state after 55ms!
                    if let Ok(mut g) = state.lock() {
                        g.shuffle_active = !cur;
                    }
                    thread::sleep(Duration::from_millis(55));
                    if let Some((real_sh, real_rp)) = query_desktop_playback_modes(kind) {
                        if let Ok(mut g) = state.lock() {
                            g.shuffle_active = real_sh;
                            g.repeat_mode = real_rp;
                        }
                    }
                }
            } else {
                let _ = session
                    .TryChangeShuffleActiveAsync(!cur)
                    .and_then(|op| op.get());
            }
        }
        MediaCommand::CycleRepeat => {
            let cur = state.lock().map(|g| g.repeat_mode).unwrap_or(0);
            if kind != DesktopPlayerKind::Other {
                if invoke_desktop_control(kind, false) {
                    if let Ok(mut g) = state.lock() {
                        g.repeat_mode = if kind == DesktopPlayerKind::SoundCloud {
                            match cur {
                                0 => 2,
                                2 => 1,
                                _ => 0,
                            }
                        } else {
                            (cur + 1) % 3
                        };
                    }
                    thread::sleep(Duration::from_millis(55));
                    if let Some((real_sh, real_rp)) = query_desktop_playback_modes(kind) {
                        if let Ok(mut g) = state.lock() {
                            g.shuffle_active = real_sh;
                            g.repeat_mode = real_rp;
                        }
                    }
                }
            } else {
                let next_mode = match cur {
                    0 => MediaPlaybackAutoRepeatMode::List,
                    1 => MediaPlaybackAutoRepeatMode::Track,
                    _ => MediaPlaybackAutoRepeatMode::None,
                };
                let _ = session
                    .TryChangeAutoRepeatModeAsync(next_mode)
                    .and_then(|op| op.get());
            }
        }
        MediaCommand::SeekRatio(ratio) => {
            let dur = state.lock().map(|g| g.duration_secs).unwrap_or(0.0);
            if dur > 0.5 {
                let target_secs = (dur * ratio.clamp(0.0, 1.0)).max(0.0);
                let ticks = (target_secs * 10_000_000.0) as i64;
                let _ = session
                    .TryChangePlaybackPositionAsync(ticks)
                    .and_then(|op| op.get());
                if let Ok(mut g) = state.lock() {
                    g.position_secs = target_secs;
                    g.sample_instant = Some(Instant::now());
                }
                if let Ok(mut ls) = LAST_SEEK.lock() {
                    *ls = Some(Instant::now());
                }
            }
        }
    }
}

fn media_loop(state: Arc<Mutex<MediaState>>, cmd_rx: mpsc::Receiver<MediaCommand>) {
    let mut last_track_key = String::new();
    let mut last_track_change = Instant::now() - Duration::from_secs(10);
    let mut last_cover_recheck = Instant::now() - Duration::from_secs(10);
    let mut last_smtc_cover: Option<Vec<u8>> = None;
    let mut last_palette: ([f32; 3], [f32; 3]) = ([0.42, 0.74, 1.0], [0.16, 0.22, 0.34]);
    let mut last_is_playing = false;
    let mut last_play_toggle = Instant::now() - Duration::from_secs(10);
    let mut cover_ver: u64 = 0;
    let mut last_uia_poll = Instant::now() - Duration::from_secs(5);
    let mut last_modes_poll = Instant::now() - Duration::from_secs(5);
    let mut last_vol_poll = Instant::now() - Duration::from_secs(5);
    let mut last_vol_app = String::new();
    let mut preferred_app: Option<(String, usize, bool)> = None;
    let mut last_playing_music: Option<(String, Instant)> = None;
    let mut cached_mgr: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

    loop {
        if cached_mgr.is_none() {
            match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .and_then(|op| op.get())
            {
                Ok(m) => cached_mgr = Some(m),
                Err(_) => {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }
            }
        }
        let mgr = cached_mgr.as_ref().unwrap();

        while let Ok(cmd) = cmd_rx.try_recv() {
            if matches!(cmd, MediaCommand::PrevSession | MediaCommand::NextSession) {
                last_playing_music = None;
            }
            dispatch_cmd(mgr, &state, &mut preferred_app, cmd);
        }

        if let Some((session, sess_idx, sess_cnt)) =
            pick_session_with_override(mgr, preferred_app.as_ref())
        {
            let app_id = session
                .SourceAppUserModelId()
                .map(|h| h.to_string())
                .unwrap_or_default();
            let source_changed = app_id != last_vol_app;
            let vol_locked = LAST_VOL_SET
                .lock()
                .ok()
                .and_then(|g| *g)
                .map(|t| t.elapsed() < Duration::from_millis(1500))
                .unwrap_or(false);
            let app_vol = if !vol_locked
                && (source_changed || last_vol_poll.elapsed() >= Duration::from_millis(5000))
            {
                last_vol_app = app_id.clone();
                last_vol_poll = Instant::now();
                query_or_set_app_volume(&app_id, None)
            } else {
                None
            };
            let kind = detect_player_kind(&app_id);

            let (is_playing, smtc_shuffle, smtc_repeat) = match session.GetPlaybackInfo() {
                Ok(info) => {
                    let pl = info
                        .PlaybackStatus()
                        .map(|st| {
                            st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                        })
                        .unwrap_or(false);
                    let sh = info.IsShuffleActive().and_then(|r| r.Value()).ok();
                    let rp = info
                        .AutoRepeatMode()
                        .and_then(|r| r.Value())
                        .ok()
                        .map(|m| match m {
                            MediaPlaybackAutoRepeatMode::List => 1u8,
                            MediaPlaybackAutoRepeatMode::Track => 2u8,
                            _ => 0u8,
                        });
                    (pl, sh, rp)
                }
                Err(_) => (false, None, None),
            };

            // Prevent brief blip to paused browser/YouTube when Yandex Music / SoundCloud
            // drops its SMTC session for 300-900ms during a track switch!
            let is_dedicated_music = kind != DesktopPlayerKind::Other
                || app_id.to_lowercase().contains("spotify");
            let user_chose_this = preferred_app
                .as_ref()
                .map(|(a, _, _)| a == &app_id)
                .unwrap_or(false);
            if is_playing && is_dedicated_music {
                last_playing_music = Some((app_id.clone(), Instant::now()));
            } else if !is_playing && !user_chose_this {
                if let Some((ref prev_app, prev_t)) = last_playing_music {
                    if prev_app != &app_id && prev_t.elapsed() < Duration::from_millis(2000) {
                        if let Ok(cmd) = cmd_rx.recv_timeout(Duration::from_millis(220)) {
                            if matches!(cmd, MediaCommand::PrevSession | MediaCommand::NextSession) {
                                last_playing_music = None;
                            }
                            dispatch_cmd(mgr, &state, &mut preferred_app, cmd);
                        }
                        continue;
                    }
                }
            }

            let (mut pos_secs, mut dur_secs) = match session.GetTimelineProperties() {
                Ok(tl) => {
                    let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
                    let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
                    let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
                    let dur_s = ((end - start).max(0) as f64) / 10_000_000.0;
                    let mut pos_s = ((pos - start).max(0) as f64) / 10_000_000.0;
                    if is_playing && dur_s > 0.5 {
                        if let Ok(updated) = tl.LastUpdatedTime() {
                            if updated.UniversalTime > 0 {
                                let delta_s = ((current_utc_filetime_100ns()
                                    - updated.UniversalTime)
                                    .max(0) as f64)
                                    / 10_000_000.0;
                                if delta_s < 3600.0 {
                                    pos_s = (pos_s + delta_s).clamp(0.0, dur_s);
                                }
                            }
                        }
                    }
                    (pos_s, dur_s)
                }
                Err(_) => (0.0, 0.0),
            };

            let live_modes: Option<(bool, u8)> = None;
            let _ = &mut last_modes_poll;
            let cur_known_dur = state.lock().map(|g| g.duration_secs).unwrap_or(0.0);
            let uia_interval = if is_playing { 1500 } else { 5000 };
            let need_uia = dur_secs < 0.5
                && kind != DesktopPlayerKind::Other
                && (source_changed
                    || (cur_known_dur < 0.5 && last_uia_poll.elapsed() >= Duration::from_millis(450))
                    || last_uia_poll.elapsed() >= Duration::from_millis(uia_interval));
            if need_uia {
                last_uia_poll = Instant::now();
                if let Some((u_pos, u_dur)) = query_desktop_timeline(kind) {
                    pos_secs = u_pos;
                    dur_secs = u_dur;
                }
            }

            let (title, artist, album, thumb) = match session
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.get())
            {
                Ok(props) => {
                    let t = props.Title().map(|s| s.to_string()).unwrap_or_default();
                    let a = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                    let al = props
                        .AlbumTitle()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let th = props.Thumbnail().ok();
                    (t, a, al, th)
                }
                Err(_) => (String::new(), String::new(), String::new(), None),
            };

            let track_key = format!("{}|{}|{}|{}", app_id, title, artist, album);
            let track_changed = track_key != last_track_key;
            let mut new_cover: Option<(Option<Vec<u8>>, [f32; 3], [f32; 3])> = None;

            // SoundCloud & browsers often update SMTC Title/Artist 300-2500ms BEFORE updating Thumbnail.
            // Re-check the SMTC thumbnail for 12 seconds after a track change so we never stay stuck on the old cover!
            let should_recheck_thumb = !track_changed
                && last_track_change.elapsed() < Duration::from_secs(12)
                && last_cover_recheck.elapsed() >= Duration::from_millis(500);

            if track_changed {
                last_track_key = track_key.clone();
                last_track_change = Instant::now();
                last_cover_recheck = Instant::now();
                let bytes = thumb.as_ref().and_then(read_thumbnail_bytes);
                let is_same_stale = bytes.is_some() && bytes == last_smtc_cover;
                let mut fresh_bytes = if is_same_stale { None } else { bytes.clone() };
                if !is_same_stale {
                    last_smtc_cover = bytes.clone();
                }
                cover_ver = cover_ver.wrapping_add(1);

                // Fetch SoundCloud 500x500 / Yandex Music HD cover in background
                let mut hd_from_cache = false;
                let mut cached_sc_dur: Option<f64> = None;
                if !title.trim().is_empty() {
                    static HD_CACHE: std::sync::OnceLock<
                        Arc<Mutex<std::collections::HashMap<String, Option<Vec<u8>>>>>,
                    > = std::sync::OnceLock::new();
                    static SC_DUR_CACHE: std::sync::OnceLock<
                        Arc<Mutex<std::collections::HashMap<String, f64>>>,
                    > = std::sync::OnceLock::new();
                    let hd_cache = HD_CACHE
                        .get_or_init(|| Arc::new(Mutex::new(std::collections::HashMap::new())));
                    let dur_cache = SC_DUR_CACHE
                        .get_or_init(|| Arc::new(Mutex::new(std::collections::HashMap::new())));

                    cached_sc_dur = dur_cache.lock().ok().and_then(|m| m.get(&track_key).copied());

                    // Instant RAM cache hit: apply HD cover immediately before state.lock()!
                    let cached_hd = hd_cache
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&track_key).and_then(|v| v.clone()));

                    if let Some(hd_bytes) = cached_hd {
                        fresh_bytes = Some(hd_bytes);
                        hd_from_cache = true;
                    } else {
                        let st_ref = Arc::clone(&state);
                        let dur_cache_ref = Arc::clone(dur_cache);
                        let t_clone = title.clone();
                        let a_clone = artist.clone();
                        crate::hd_cover::spawn_hd_cover_fetch(
                            track_key.clone(),
                            friendly_app_name(&app_id),
                            title.clone(),
                            artist.clone(),
                            fresh_bytes.is_some(),
                            Arc::clone(hd_cache),
                            move |_k, hd_bytes, sc_dur| {
                                if let Some(d) = sc_dur {
                                    if let Ok(mut dm) = dur_cache_ref.lock() {
                                        dm.insert(_k.clone(), d);
                                    }
                                }
                                let (acc_hd, sec_hd) = extract_cover_palette(&hd_bytes)
                                    .unwrap_or(([0.42, 0.74, 1.0], [0.16, 0.22, 0.34]));
                                if let Ok(mut g) = st_ref.lock() {
                                    if g.title == t_clone && g.artist == a_clone {
                                        g.cover_bytes = Some(Arc::new(hd_bytes));
                                        g.hd_cover_key = _k;
                                        g.cover_version = g.cover_version.wrapping_add(1);
                                        g.accent_rgb = acc_hd;
                                        g.secondary_rgb = sec_hd;
                                        if g.duration_secs < 0.5 {
                                            if let Some(d) = sc_dur {
                                                g.duration_secs = d;
                                                if g.sample_instant.is_none() {
                                                    g.position_secs = 0.0;
                                                    g.sample_instant = Some(Instant::now());
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                        );
                    }
                }
                let (acc, sec) = fresh_bytes
                    .as_deref()
                    .and_then(extract_cover_palette)
                    .unwrap_or(last_palette);
                last_palette = (acc, sec);
                new_cover = Some((fresh_bytes, acc, sec));
                if let Some(d) = cached_sc_dur {
                    if dur_secs < 0.5 {
                        dur_secs = d;
                    }
                }
                if hd_from_cache {
                    if let Ok(mut g) = state.lock() {
                        g.hd_cover_key = track_key.clone();
                    }
                }
            } else if should_recheck_thumb {
                last_cover_recheck = Instant::now();
                // Do not overwrite an already-loaded HD cover FOR THIS EXACT TRACK with a blurry SMTC thumbnail
                let already_has_hd = state
                    .lock()
                    .ok()
                    .map(|g| g.hd_cover_key == track_key)
                    .unwrap_or(false);
                if !already_has_hd {
                    let bytes = thumb.as_ref().and_then(read_thumbnail_bytes);
                    if bytes.is_some() && bytes != last_smtc_cover {
                        last_smtc_cover = bytes.clone();
                        cover_ver = cover_ver.wrapping_add(1);
                        let (acc, sec) = bytes
                            .as_deref()
                            .and_then(extract_cover_palette)
                            .unwrap_or(last_palette);
                        last_palette = (acc, sec);
                        new_cover = Some((bytes, acc, sec));
                    }
                }
            }

            if let Ok(mut guard) = state.lock() {
                let play_toggled = !track_changed && !source_changed && (is_playing != last_is_playing);
                if play_toggled {
                    // Freeze exact live position BEFORE updating guard.is_playing so stale SMTC Position/LastUpdatedTime never jumps!
                    let frozen = guard.live_position_secs();
                    guard.position_secs = frozen;
                    guard.sample_instant = Some(Instant::now());
                    last_play_toggle = Instant::now();
                }
                last_is_playing = is_playing;

                guard.has_session = true;
                guard.is_playing = is_playing;
                guard.source_display_name = friendly_app_name(&app_id);
                guard.source_app_id = app_id;
                guard.session_index = sess_idx;
                guard.session_count = sess_cnt;
                if app_vol.is_some() {
                    guard.app_volume = app_vol;
                }
                if kind == DesktopPlayerKind::Other {
                    if let Some(sh) = smtc_shuffle {
                        guard.shuffle_active = sh;
                    }
                    if let Some(rp) = smtc_repeat {
                        guard.repeat_mode = rp;
                    }
                } else if let Some((l_sh, l_rp)) = live_modes {
                    guard.shuffle_active = l_sh;
                    guard.repeat_mode = l_rp;
                }
                guard.title = title;
                guard.artist = artist;
                guard.album = album;

                if track_changed || source_changed {
                    // NEVER inherit stale duration/position from a previous app (like a 27-min YouTube tab!)
                    guard.position_secs = pos_secs;
                    guard.duration_secs = dur_secs;
                    guard.sample_instant = Some(Instant::now());
                } else if dur_secs > 0.5 {
                    guard.duration_secs = dur_secs;
                    // Skip SMTC timeline resync for 1.5s right after Play/Pause toggle or Seek to prevent jump!
                    let recently_sought = LAST_SEEK
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .map(|t| t.elapsed() < Duration::from_millis(1500))
                        .unwrap_or(false);
                    if !play_toggled
                        && !recently_sought
                        && last_play_toggle.elapsed() >= Duration::from_millis(1500)
                    {
                        let drift = (pos_secs - guard.live_position_secs()).abs();
                        if drift > 2.2 || guard.sample_instant.is_none() {
                            guard.position_secs = pos_secs;
                            guard.sample_instant = Some(Instant::now());
                        }
                    }
                } else if kind == DesktopPlayerKind::Other {
                    // App explicitly stopped reporting a timeline
                    guard.position_secs = 0.0;
                    guard.duration_secs = 0.0;
                    guard.sample_instant = None;
                }

                if let Some((cov, acc, sec)) = new_cover {
                    guard.cover_bytes = cov.map(Arc::new);
                    guard.cover_version = guard.cover_version.wrapping_add(1);
                    guard.accent_rgb = acc;
                    guard.secondary_rgb = sec;
                }
            }
        } else {
            last_track_key.clear();
            if let Ok(mut guard) = state.lock() {
                if guard.has_session {
                    *guard = MediaState::default();
                }
            }
        }

        if let Ok(cmd) = cmd_rx.recv_timeout(Duration::from_millis(320)) {
            dispatch_cmd(mgr, &state, &mut preferred_app, cmd);
            while let Ok(more) = cmd_rx.try_recv() {
                dispatch_cmd(mgr, &state, &mut preferred_app, more);
            }
        }
    }
}
