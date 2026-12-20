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

fn fetch_soundcloud_500(query: &str) -> Option<String> {
    let url = format!(
        "https://soundcloud.com/search/sounds?q={}",
        url_encode(query)
    );
    let data = curl_get(&url)?;
    let html = String::from_utf8_lossy(&data);
    // SoundCloud embeds track artwork URLs like https://i1.sndcdn.com/artworks-XXXX-large.jpg
    let prefix = "https://i1.sndcdn.com/artworks-";
    if let Some(pos) = html.find(prefix) {
        let rest = &html[pos..];
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c == '\\' || c == '<' || c.is_whitespace())
            .unwrap_or(rest.len().min(160));
        let raw_url = &rest[..end];
        if raw_url.len() > prefix.len() + 6 {
            let hd = raw_url
                .replace("-large.", "-t500x500.")
                .replace("-t200x200.", "-t500x500.")
                .replace("-t300x300.", "-t500x500.")
                .replace("-badge.", "-t500x500.")
                .replace("-small.", "-t500x500.");
            return Some(hd);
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
    on_ready: impl FnOnce(String, Vec<u8>) + Send + 'static,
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

        let img_url = if is_sc {
            fetch_soundcloud_500(&query)
                .or_else(|| fetch_itunes_hd(&query, &clean_title, &artist))
                .or_else(|| fetch_deezer_hd(&query, &clean_title, &artist))
        } else {
            fetch_itunes_hd(&query, &clean_title, &artist)
                .or_else(|| fetch_deezer_hd(&query, &clean_title, &artist))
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
                    on_ready(key.clone(), bytes);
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
