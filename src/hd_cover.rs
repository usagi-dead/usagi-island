use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn curl_get(url: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "--max-time",
            "5",
            "-A",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_good_match(req_title: &str, req_artist: &str, got_title: &str, got_artist: &str) -> bool {
    let rt = norm(req_title);
    let ra = norm(req_artist);
    let gt = norm(got_title);
    let ga = norm(got_artist);
    if rt.is_empty() || gt.is_empty() {
        return false;
    }
    // Never replace SoundCloud remixes / speed-ups / slowed / edits with unrelated official covers
    for noise in ["speed up", "sped up", "slowed", "reverb", "remix", "bootleg", "mashup", "edit"] {
        if rt.contains(noise) && !gt.contains(noise) {
            return false;
        }
    }
    let title_exact = gt == rt;
    let artist_exact = !ra.is_empty() && (ga == ra || ga.contains(&ra) || ra.contains(&ga));
    // Require exact title match + artist match (or exact "artist title" match when artist is embedded in title)
    if title_exact && (ra.is_empty() || artist_exact) {
        return true;
    }
    // Handle SoundCloud titles formatted as "Artist - Track" where req_artist is the uploader name
    let full_got = format!("{} {}", ga, gt);
    rt == full_got || (rt.contains(&ga) && rt.contains(&gt) && gt.len() >= 4 && ga.len() >= 3)
}

fn fetch_itunes_hd(query: &str, req_title: &str, req_artist: &str) -> Option<String> {
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=3",
        url_encode(query)
    );
    let data = curl_get(&url)?;
    let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
    for item in json.get("results")?.as_array()? {
        let gt = item.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
        let ga = item.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
        if is_good_match(req_title, req_artist, gt, ga) {
            if let Some(art) = item.get("artworkUrl100").and_then(|v| v.as_str()) {
                return Some(art.replace("100x100bb", "600x600bb"));
            }
        }
    }
    None
}

fn fetch_deezer_hd(query: &str, req_title: &str, req_artist: &str) -> Option<String> {
    let url = format!(
        "https://api.deezer.com/search?q={}&limit=3",
        url_encode(query)
    );
    let data = curl_get(&url)?;
    let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
    for item in json.get("data")?.as_array()? {
        let gt = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let ga = item
            .get("artist")
            .and_then(|a| a.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_good_match(req_title, req_artist, gt, ga) {
            if let Some(album) = item.get("album") {
                if let Some(u) = album
                    .get("cover_xl")
                    .or_else(|| album.get("cover_big"))
                    .and_then(|v| v.as_str())
                {
                    return Some(u.to_string());
                }
            }
        }
    }
    None
}

fn get_soundcloud_client_id() -> Option<String> {
    static SC_CID: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
    let lock = SC_CID.get_or_init(|| Mutex::new(None));
    if let Ok(g) = lock.lock() {
        if let Some(ref cid) = *g {
            return Some(cid.clone());
        }
    }

    let html_bytes = curl_get("https://soundcloud.com/")?;
    let html = String::from_utf8_lossy(&html_bytes);
    let mut script_urls = Vec::new();
    let mut rest = html.as_ref();
    while let Some(pos) = rest.find("https://a-v2.sndcdn.com/assets/") {
        let sub = &rest[pos..];
        if let Some(end) = sub.find(".js") {
            script_urls.push(sub[..end + 3].to_string());
            rest = &sub[end + 3..];
        } else {
            break;
        }
    }
    // Check the last 8 JS bundles (client_id is typically in one of the last bundles)
    for url in script_urls.into_iter().rev().take(8) {
        if let Some(js_bytes) = curl_get(&url) {
            let js = String::from_utf8_lossy(&js_bytes);
            for pat in ["client_id:\"", "client_id=\"", "client_id:'"] {
                if let Some(p) = js.find(pat) {
                    let after = &js[p + pat.len()..];
                    let end = after
                        .find(|c: char| !c.is_ascii_alphanumeric())
                        .unwrap_or(0);
                    if end >= 20 && end <= 48 {
                        let cid = after[..end].to_string();
                        if let Ok(mut g) = lock.lock() {
                            *g = Some(cid.clone());
                        }
                        return Some(cid);
                    }
                }
            }
        }
    }
    None
}

fn fetch_soundcloud_500(query: &str) -> Option<(String, Option<f64>)> {
    let cid = get_soundcloud_client_id()?;
    let url = format!(
        "https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=3",
        url_encode(query),
        url_encode(&cid)
    );
    let data = curl_get(&url)?;
    let val: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let col = val.get("collection")?.as_array()?;
    for item in col {
        let dur_secs = item
            .get("duration")
            .and_then(|v| v.as_f64())
            .map(|ms| ms / 1000.0)
            .filter(|&s| s > 1.0 && s < 36_000.0);
        let art = item
            .get("artwork_url")
            .and_then(|v| v.as_str())
            .or_else(|| {
                item.get("user")
                    .and_then(|u| u.get("avatar_url"))
                    .and_then(|v| v.as_str())
            });
        if let Some(raw) = art {
            if raw.contains("sndcdn.com") {
                let hd = raw
                    .replace("-large.", "-t500x500.")
                    .replace("-t200x200.", "-t500x500.")
                    .replace("-t300x300.", "-t500x500.")
                    .replace("-badge.", "-t500x500.")
                    .replace("-small.", "-t500x500.");
                return Some((hd, dur_secs));
            }
        }
    }
    None
}

/// Fetches a 500x500 / 600x600 HD cover image in the background:
/// - SoundCloud: SoundCloud 500x500 artwork first, then strict iTunes/Deezer fallback
/// - Yandex Music: strict iTunes/Deezer 600x600 / 1000x1000
/// - Other apps: only when SMTC has no thumbnail
pub fn spawn_hd_cover_fetch(
    key: String,
    source_name: String,
    title: String,
    artist: String,
    has_smtc_cover: bool,
    cache: Arc<Mutex<HashMap<String, Option<Vec<u8>>>>>,
    on_ready: impl FnOnce(String, Vec<u8>, Option<f64>) + Send + 'static,
) {
    let is_sc = source_name == "SoundCloud";
    let is_ym = source_name == "Яндекс Музыка";
    if !is_sc && !is_ym && has_smtc_cover {
        return;
    }

    {
        let mut map = cache.lock().unwrap();
        if let Some(existing) = map.get(&key) {
            if let Some(bytes) = existing.clone() {
                drop(map);
                on_ready(key, bytes, None);
            }
            return;
        }
        // Mark in-flight so we never duplicate requests for the same track
        map.insert(key.clone(), None);
    }

    std::thread::spawn(move || {
        // Clean up common SoundCloud noise like "(prod. ...)" or "|" for better search accuracy
        let clean_title = title.replace('|', " ");
        let query = if artist.trim().is_empty() {
            clean_title.trim().to_string()
        } else {
            format!("{} {}", artist.trim(), clean_title.trim())
        };
        if query.len() < 2 {
            return;
        }

        let (img_url, sc_dur) = if is_sc {
            if let Some((u, d)) = fetch_soundcloud_500(&query).or_else(|| {
                if !artist.trim().is_empty() && clean_title.trim().len() >= 3 {
                    fetch_soundcloud_500(clean_title.trim())
                } else {
                    None
                }
            }) {
                (Some(u), d)
            } else {
                let fb = fetch_itunes_hd(&query, &clean_title, &artist)
                    .or_else(|| fetch_deezer_hd(&query, &clean_title, &artist));
                (fb, None)
            }
        } else {
            let fb = fetch_itunes_hd(&query, &clean_title, &artist)
                .or_else(|| fetch_deezer_hd(&query, &clean_title, &artist));
            (fb, None)
        };
        let mut succeeded = false;
        if let Some(url) = img_url {
            if let Some(bytes) = curl_get(&url) {
                if bytes.len() > 2048 {
                    if let Ok(mut map) = cache.lock() {
                        if map.len() > 64 {
                            map.clear();
                        }
                        map.insert(key.clone(), Some(bytes.clone()));
                    }
                    on_ready(key.clone(), bytes, sc_dur);
                    succeeded = true;
                }
            }
        }
        if !succeeded {
            if let Ok(mut map) = cache.lock() {
                map.remove(&key);
            }
        }
    });
}
