use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        download_url: String,
    },
    Downloading,
    Error(String),
}

#[derive(Clone)]
pub struct UpdaterState {
    pub inner: Arc<Mutex<UpdateStatus>>,
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(UpdateStatus::Idle)),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.inner
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateStatus::Idle)
    }

    pub fn set(&self, st: UpdateStatus) {
        if let Ok(mut g) = self.inner.lock() {
            *g = st;
        }
    }
}

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = trimmed.split('.');
    let maj = parts.next()?.parse().ok()?;
    let min = parts.next().unwrap_or("0").parse().ok()?;
    let pat = parts
        .next()
        .unwrap_or("0")
        .split('-')
        .next()
        .unwrap_or("0")
        .parse()
        .ok()?;
    Some((maj, min, pat))
}

fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn curl_get(url: &str, timeout_secs: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "--max-time",
            timeout_secs,
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "UsagiIsland-Updater/1.0",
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

fn fetch_latest_tag_via_redirect(repo: &str) -> Option<String> {
    let url = format!("https://github.com/{}/releases/latest", repo);
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "-I",
            "--max-time",
            "8",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            "-A",
            "UsagiIsland-Updater/1.0",
            &url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let eff = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let tag = eff.rsplit("/tag/").next()?.trim();
    if tag.is_empty() || tag.contains('/') || tag.contains("releases") {
        None
    } else {
        Some(tag.to_string())
    }
}

/// Checks GitHub Releases API (`https://api.github.com/repos/<repo>/releases/latest`) in a background thread,
/// with automatic rate-limit-free fallback to `https://github.com/<repo>/releases/latest` redirect!
pub fn spawn_check_update(repo: String, state: UpdaterState) {
    let repo = repo.trim().trim_matches('/').to_string();
    if repo.is_empty() || !repo.contains('/') {
        state.set(UpdateStatus::Error("Укажите GitHub repo в config.json".into()));
        return;
    }
    state.set(UpdateStatus::Checking);

    std::thread::spawn(move || {
        let url = format!("https://api.github.com/repos/{}/releases/latest", repo);
        let api_tag_and_dl: Option<(String, Option<String>)> = curl_get(&url, "8")
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|json| {
                let tag = json.get("tag_name").and_then(|v| v.as_str())?.to_string();
                let dl = json
                    .get("assets")
                    .and_then(|a| a.as_array())
                    .and_then(|arr| {
                        arr.iter().find_map(|item| {
                            let name = item.get("name")?.as_str()?.to_lowercase();
                            if name.ends_with(".exe") {
                                item.get("browser_download_url")?
                                    .as_str()
                                    .map(|s| s.to_string())
                            } else {
                                None
                            }
                        })
                    });
                Some((tag, dl))
            });

        let (tag, dl_opt) = if let Some(pair) = api_tag_and_dl {
            pair
        } else if let Some(fallback_tag) = fetch_latest_tag_via_redirect(&repo) {
            let dl = format!(
                "https://github.com/{}/releases/download/{}/usagi-island.exe",
                repo, fallback_tag
            );
            (fallback_tag, Some(dl))
        } else {
            state.set(UpdateStatus::Error("Нет ответа от GitHub".into()));
            return;
        };

        if !is_newer(&tag, CURRENT_VERSION) {
            state.set(UpdateStatus::UpToDate);
            return;
        }

        let download_url = dl_opt.unwrap_or_else(|| {
            format!(
                "https://github.com/{}/releases/download/{}/usagi-island.exe",
                repo, tag
            )
        });
        state.set(UpdateStatus::Available {
            version: tag.trim_start_matches(['v', 'V']).to_string(),
            download_url,
        });
    });
}

/// Downloads the new `.exe` to `%TEMP%`, launches a self-replacing `.cmd` script, and exits the current process.
pub fn spawn_install_update(
    download_url: String,
    state: UpdaterState,
    on_ready_to_exit: impl FnOnce() + Send + 'static,
) {
    state.set(UpdateStatus::Downloading);
    std::thread::spawn(move || {
        let Ok(cur_exe) = std::env::current_exe() else {
            state.set(UpdateStatus::Error("Не найден путь к exe".into()));
            return;
        };
        let temp_dir = std::env::temp_dir();
        let new_exe = temp_dir.join("usagi-island-update.exe");
        let helper_cmd = temp_dir.join("usagi-island-apply.cmd");

        let status = Command::new("curl.exe")
            .args([
                "-sL",
                "--max-time",
                "45",
                "-A",
                "UsagiIsland-Updater/1.0",
                "-o",
                &new_exe.to_string_lossy(),
                &download_url,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        let valid = status.map(|s| s.success()).unwrap_or(false)
            && std::fs::read(&new_exe)
                .map(|b| b.len() > 100_000 && b.starts_with(b"MZ"))
                .unwrap_or(false);

        if !valid {
            let _ = std::fs::remove_file(&new_exe);
            state.set(UpdateStatus::Error("Ошибка скачивания обновления".into()));
            return;
        }

        let script = format!(
            "@echo off\r\n\
             set \"SRC={}\"\r\n\
             set \"DST={}\"\r\n\
             set /a tries=0\r\n\
             :retry\r\n\
             ping -n 2 127.0.0.1 >nul\r\n\
             copy /y \"%SRC%\" \"%DST%\" >nul 2>&1\r\n\
             if errorlevel 1 (\r\n\
                 set /a tries+=1\r\n\
                 if %tries% lss 15 goto retry\r\n\
             )\r\n\
             del /f /q \"%SRC%\" >nul 2>&1\r\n\
             start \"\" \"%DST%\"\r\n\
             del /f /q \"%~f0\" >nul 2>&1\r\n",
            new_exe.to_string_lossy(),
            cur_exe.to_string_lossy(),
        );

        if std::fs::write(&helper_cmd, script).is_err() {
            state.set(UpdateStatus::Error("Не удалось создать скрипт".into()));
            return;
        }

        let launched = Command::new("cmd.exe")
            .args(["/C", &helper_cmd.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok();

        if launched {
            on_ready_to_exit();
        } else {
            state.set(UpdateStatus::Error("Не удалось запустить установщик".into()));
        }
    });
}
