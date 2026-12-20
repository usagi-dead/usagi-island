use crate::config::{AppConfig, VpnSplitMode};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static VPN_CACHED: AtomicBool = AtomicBool::new(false);

/// Checks VPN status once (used at startup and right after a manual toggle click).
pub fn refresh_vpn_status(conf_path: &str, explicit_name: &str) -> bool {
    let res = is_vpn_connected(conf_path, explicit_name);
    VPN_CACHED.store(res, Ordering::Release);
    res
}

/// Pure O(1) atomic read for the 60fps UI thread — zero background polling, 0% CPU!
pub fn is_vpn_connected_cached() -> bool {
    VPN_CACHED.load(Ordering::Acquire)
}
use windows::core::PCWSTR;
use windows::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
    ENUM_SERVICE_STATUS_PROCESSW, SC_ENUM_PROCESS_INFO, SC_MANAGER_CONNECT,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_STATUS, SERVICE_WIN32,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn run_schtask(task_name: &str) -> bool {
    Command::new("schtasks")
        .args(["/run", "/tn", task_name])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn any_wg_service_running() -> bool {
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else {
            return false;
        };
        let mut bytes_needed = 0u32;
        let mut services_returned = 0u32;
        let mut resume_handle = 0u32;
        let _ = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_ACTIVE,
            None,
            &mut bytes_needed,
            &mut services_returned,
            Some(&mut resume_handle),
            None,
        );
        if bytes_needed == 0 {
            let _ = CloseServiceHandle(scm);
            return false;
        }
        let mut buf = vec![0u8; bytes_needed as usize];
        let ok = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_ACTIVE,
            Some(&mut buf),
            &mut bytes_needed,
            &mut services_returned,
            Some(&mut resume_handle),
            None,
        )
        .is_ok();
        let _ = CloseServiceHandle(scm);
        if !ok {
            return false;
        }
        let entries = std::slice::from_raw_parts(
            buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
            services_returned as usize,
        );
        for e in entries {
            if let Ok(name) = e.lpServiceName.to_string() {
                if name.starts_with("WireGuardTunnel$") || name.starts_with("AmneziaWGTunnel$") {
                    return true;
                }
            }
        }
        false
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Auto-discovers WireGuard or AmneziaWG executable if configured path doesn't exist
pub fn resolve_vpn_exe(configured: &str) -> Option<String> {
    if !configured.trim().is_empty() && Path::new(configured.trim()).exists() {
        return Some(configured.trim().to_string());
    }
    let candidates = [
        r"C:\Program Files\WireGuard\wireguard.exe",
        r"C:\Program Files\AmneziaWG\amneziawg.exe",
        r"C:\Program Files (x86)\WireGuard\wireguard.exe",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

/// Auto-discovers the first `.conf` / `.conf.dpapi` tunnel config if user hasn't specified one
pub fn resolve_vpn_conf(configured: &str) -> Option<PathBuf> {
    if !configured.trim().is_empty() {
        let p = PathBuf::from(configured.trim());
        if p.exists() {
            return Some(p);
        }
    }
    let mut dirs = vec![
        PathBuf::from(r"C:\Program Files\WireGuard\Data\Configurations"),
        PathBuf::from(r"C:\Program Files\AmneziaWG\Data\Configurations"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(&local).join("WireGuard").join("Configurations"));
        dirs.push(PathBuf::from(&local).join("AmneziaWG").join("Configurations"));
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(&profile));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(&appdata).join("UsagiIsland"));
    }
    for d in dirs {
        if let Ok(entries) = fs::read_dir(&d) {
            for e in entries.flatten() {
                let p = e.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    let low = name.to_ascii_lowercase();
                    if low.ends_with(".conf") || low.ends_with(".conf.dpapi") {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

pub fn resolve_tunnel_name(conf_path: &str, explicit_name: &str) -> String {
    if !explicit_name.trim().is_empty() {
        return explicit_name.trim().to_string();
    }
    if let Some(p) = resolve_vpn_conf(conf_path) {
        if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
            let trimmed = fname
                .strip_suffix(".conf.dpapi")
                .or_else(|| fname.strip_suffix(".conf"))
                .unwrap_or(fname);
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    String::new()
}

pub fn resolve_wiresock_exe(configured: &str) -> Option<String> {
    let candidates = [
        configured.trim(),
        r"C:\Program Files\WireSock Secure Connect\command-line\wiresock-connect-cli.exe",
        r"C:\Program Files\WireSock VPN Client\bin\wiresock-client.exe",
        r"C:\Program Files (x86)\WireSock Secure Connect\command-line\wiresock-connect-cli.exe",
    ];
    for c in candidates {
        if !c.is_empty() && Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

pub fn is_wiresock_running() -> bool {
    if let Some(cli) = resolve_wiresock_exe("") {
        if cli.to_ascii_lowercase().contains("wiresock-connect-cli") {
            if let Ok(out) = Command::new(&cli)
                .arg("status")
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                // Connected output always contains ASCII profile name or external IPv4 (e.g. "usagi_split" / "213.165.32.48"),
                // while disconnected ("Нет подключения" / "Not connected") has neither — 100% immune to CP866 encoding!
                let txt = String::from_utf8_lossy(&out.stdout);
                return txt.contains("usagi_split")
                    || txt.contains("IP")
                    || txt.bytes().filter(|&b| b == b'.').count() >= 3;
            }
        }
    }
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq wiresock-client.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains("wiresock-client.exe")
        })
        .unwrap_or(false)
}

fn build_wiresock_conf(orig_conf: &Path, mode: VpnSplitMode, apps: &[String]) -> Option<PathBuf> {
    let raw = fs::read_to_string(orig_conf).ok()?;
    let key = match mode {
        VpnSplitMode::ExcludeApps => Some("DisallowedApps"),
        VpnSplitMode::IncludeApps => Some("AllowedApps"),
        VpnSplitMode::Off => None,
    };
    let list = apps
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = String::with_capacity(raw.len() + list.len() + 64);
    let mut inserted = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if low.starts_with("disallowedapps") || low.starts_with("allowedapps") {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
        if !inserted && low == "[peer]" {
            if let Some(k) = key {
                if !list.is_empty() {
                    out.push_str(&format!("{} = {}\r\n", k, list));
                }
            }
            inserted = true;
        }
    }
    if !inserted {
        if let Some(k) = key {
            if !list.is_empty() {
                out.push_str(&format!("\r\n{} = {}\r\n", k, list));
            }
        }
    }
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let dir = base.join("UsagiIsland");
    let _ = fs::create_dir_all(&dir);
    let dst = dir.join("usagi_split.conf");
    fs::write(&dst, out).ok()?;
    Some(dst)
}

pub fn toggle_vpn_with_cfg(cfg: &AppConfig) {
    // Unified WireSock Secure Connect backend (works for BOTH full VPN and Split Tunneling, zero UAC!)
    if let Some(ws_cli) = resolve_wiresock_exe(&cfg.wiresock_exe_path) {
        if ws_cli.to_ascii_lowercase().contains("wiresock-connect-cli") {
            if is_wiresock_running() {
                let _ = Command::new(&ws_cli)
                    .arg("disconnect")
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                VPN_CACHED.store(false, Ordering::Release);
                return;
            }
            if let Some(orig) = resolve_vpn_conf(&cfg.vpn_conf_path) {
                if orig.to_string_lossy().to_ascii_lowercase().ends_with(".conf") {
                    if let Some(active_conf) =
                        build_wiresock_conf(&orig, cfg.vpn_split_mode, &cfg.vpn_split_apps)
                    {
                        // WireSockConnect.exe tray GUI has a bug where it disconnects CLI-initiated tunnels 300ms after connect.
                        // Closing only the tray GUI leaves WireSockConnectService running cleanly in the background!
                        let _ = Command::new("taskkill.exe")
                            .args(["/IM", "WireSockConnect.exe", "/F"])
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                        let _ = Command::new(&ws_cli)
                            .args(["delete", "usagi_split"])
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                        let _ = Command::new(&ws_cli)
                            .args(["import", &active_conf.to_string_lossy()])
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                        let _ = Command::new(&ws_cli)
                            .args(["connect", "usagi_split", "-exit"])
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                        refresh_vpn_status(&cfg.vpn_conf_path, &cfg.vpn_tunnel_name);
                        return;
                    }
                }
            }
        }
    }
    toggle_vpn(&cfg.vpn_exe_path, &cfg.vpn_conf_path, &cfg.vpn_tunnel_name);
    std::thread::sleep(std::time::Duration::from_millis(1200));
    refresh_vpn_status(&cfg.vpn_conf_path, &cfg.vpn_tunnel_name);
}

pub fn is_vpn_connected(conf_path: &str, explicit_name: &str) -> bool {
    if is_wiresock_running() {
        return true;
    }
    let name = resolve_tunnel_name(conf_path, explicit_name);
    if name.is_empty() {
        return any_wg_service_running();
    }

    let candidates = [
        format!("WireGuardTunnel${}", name),
        format!("AmneziaWGTunnel${}", name),
    ];

    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return false;
        };

        let mut connected = false;
        for svc_name in &candidates {
            let wide = to_wide(svc_name);
            if let Ok(svc) = OpenServiceW(scm, PCWSTR(wide.as_ptr()), SERVICE_QUERY_STATUS) {
                let mut status = SERVICE_STATUS::default();
                if QueryServiceStatus(svc, &mut status).is_ok()
                    && status.dwCurrentState == SERVICE_RUNNING
                {
                    connected = true;
                }
                let _ = CloseServiceHandle(svc);
                if connected {
                    break;
                }
            }
        }
        let _ = CloseServiceHandle(scm);
        connected
    }
}

pub fn toggle_vpn(exe_path: &str, conf_path: &str, explicit_name: &str) {
    let connected = is_vpn_connected(conf_path, explicit_name);

    // 1. Prefer existing passwordless WindhawkVPN_Start / WindhawkVPN_Stop scheduled tasks (instant, zero UAC!)
    let task = if connected {
        "WindhawkVPN_Stop"
    } else {
        "WindhawkVPN_Start"
    };
    if run_schtask(task) {
        return;
    }

    // 2. Fallback to direct UAC WireGuard / AmneziaWG tunnel service toggle
    let Some(exe) = resolve_vpn_exe(exe_path) else {
        return;
    };
    let name = resolve_tunnel_name(conf_path, explicit_name);
    if name.is_empty() {
        let file = to_wide(&exe);
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR::null(),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                None,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
        }
        return;
    }

    let args = if connected {
        format!("/uninstalltunnelservice \"{}\"", name)
    } else {
        let Some(conf) = resolve_vpn_conf(conf_path) else {
            return;
        };
        format!("/installtunnelservice \"{}\"", conf.to_string_lossy())
    };

    let verb = to_wide("runas");
    let file = to_wide(&exe);
    let params = to_wide(&args);

    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            None,
            SW_HIDE,
        );
    }
}
