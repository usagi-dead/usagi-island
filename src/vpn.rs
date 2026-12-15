use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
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

pub fn is_vpn_connected(conf_path: &str, explicit_name: &str) -> bool {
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
