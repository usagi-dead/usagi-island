use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::Foundation::CloseHandle;
use windows::core::Interface;

fn process_name_for_pid(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            return full
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or("")
                .to_lowercase();
        }
    }
    String::new()
}

fn app_matches_process(source_app_id: &str, proc_name: &str) -> bool {
    if proc_name.is_empty() {
        return false;
    }
    let app = source_app_id.to_lowercase();
    if app.contains("soundcloud") || app.contains("soundcouch") {
        proc_name.contains("soundcouch") || proc_name.contains("soundcloud")
    } else if app.contains("yandex") || app.contains("яндекс") {
        proc_name.contains("яндекс") || proc_name.contains("yandex")
    } else if app.contains("spotify") {
        proc_name.contains("spotify")
    } else if app.contains("firefox") || app.contains("308046b0af4a39cb") {
        proc_name.contains("firefox")
    } else if app.contains("chrome") {
        proc_name.contains("chrome")
    } else if app.contains("msedge") || app.contains("edge") {
        proc_name.contains("msedge")
    } else {
        let stem = proc_name.strip_suffix(".exe").unwrap_or(proc_name);
        !stem.is_empty() && app.contains(stem)
    }
}

thread_local! {
    static CACHED_ENUM: std::cell::RefCell<Option<IMMDeviceEnumerator>> = const { std::cell::RefCell::new(None) };
}

/// Gets or sets the WASAPI per-application volume (`0.0..=1.0`) for the active SMTC app
/// (works natively for SoundCloud Desktop, Yandex Music Desktop, Firefox, Chrome, Spotify, etc.).
pub fn query_or_set_app_volume(source_app_id: &str, set_vol: Option<f32>) -> Option<f32> {
    if source_app_id.is_empty() {
        return None;
    }
    unsafe {
        let enumerator: IMMDeviceEnumerator = CACHED_ENUM.with(|cell| {
            let mut opt = cell.borrow_mut();
            if opt.is_none() {
                *opt = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            }
            opt.clone()
        })?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let list = mgr.GetSessionEnumerator().ok()?;
        let count = list.GetCount().ok()?;

        let mut active_vol: Option<f32> = None;
        let mut fallback_vol: Option<f32> = None;
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            let pname = process_name_for_pid(pid);
            if app_matches_process(source_app_id, &pname) {
                if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                    if let Some(target) = set_vol {
                        let clamped = target.clamp(0.0, 1.0);
                        let _ = vol.SetMasterVolume(clamped, std::ptr::null());
                        active_vol = Some(clamped);
                    } else if let Ok(cur) = vol.GetMasterVolume() {
                        let clamped = cur.clamp(0.0, 1.0);
                        let is_active = ctrl
                            .GetState()
                            .map(|st| {
                                st == windows::Win32::Media::Audio::AudioSessionStateActive
                            })
                            .unwrap_or(false);
                        if is_active {
                            active_vol = Some(clamped);
                        } else if fallback_vol.is_none() {
                            fallback_vol = Some(clamped);
                        }
                    }
                }
            }
        }
        active_vol.or(fallback_vol)
    }
}

/// Finds the active audio session PID for the given SMTC `source_app_id`.
/// Prefers sessions in `AudioSessionStateActive`, falling back to the first matching session.
pub fn find_active_app_pid(source_app_id: &str) -> Option<u32> {
    if source_app_id.is_empty() {
        return None;
    }
    unsafe {
        let enumerator: IMMDeviceEnumerator = CACHED_ENUM.with(|cell| {
            let mut opt = cell.borrow_mut();
            if opt.is_none() {
                *opt = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            }
            opt.clone()
        })?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let list = mgr.GetSessionEnumerator().ok()?;
        let count = list.GetCount().ok()?;

        let mut active_pid: Option<u32> = None;
        let mut fallback_pid: Option<u32> = None;
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let pname = process_name_for_pid(pid);
            if app_matches_process(source_app_id, &pname) {
                let is_active = ctrl
                    .GetState()
                    .map(|st| st == windows::Win32::Media::Audio::AudioSessionStateActive)
                    .unwrap_or(false);
                if is_active {
                    active_pid = Some(pid);
                    break;
                } else if fallback_pid.is_none() {
                    fallback_pid = Some(pid);
                }
            }
        }
        active_pid.or(fallback_pid)
    }
}
