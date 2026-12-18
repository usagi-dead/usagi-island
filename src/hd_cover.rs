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
        .args(["-sL", "--max-time", "4", "-A", "UsagiIsland/1.0", url])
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
    let full_req = if ra.is_empty() {
        rt.clone()
    } else {
        format!("{} {}", ra, rt)
    };
    let title_ok = gt.contains(&rt) || rt.contains(&gt) || full_req.contains(&gt);
    let artist_ok = ra.is_empty()
        || ga.contains(&ra)
        || ra.contains(&ga)
        || full_req.contains(&ga);
    title_ok && artist_ok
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

/// Fetches a 600x600 / 1000x1000 HD cover image in the background for tracks whose SMTC thumbnail is tiny.
pub fn spawn_hd_cover_fetch(
    key: String,
    title: String,
    artist: String,
    cache: Arc<Mutex<HashMap<String, Option<Vec<u8>>>>>,
    on_ready: impl FnOnce(String, Vec<u8>) + Send + 'static,
) {
    {
        let mut map = cache.lock().unwrap();
        if let Some(existing) = map.get(&key) {
            if let Some(bytes) = existing.clone() {
                drop(map);
                on_ready(key, bytes);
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

        let img_url = fetch_itunes_hd(&query, &clean_title, &artist)
            .or_else(|| fetch_deezer_hd(&query, &clean_title, &artist));
        if let Some(url) = img_url {
            if let Some(bytes) = curl_get(&url) {
                if bytes.len() > 2048 {
                    if let Ok(mut map) = cache.lock() {
                        if map.len() > 64 {
                            map.clear();
                        }
                        map.insert(key.clone(), Some(bytes.clone()));
                    }
                    on_ready(key, bytes);
                }
            }
        }
    });
}
