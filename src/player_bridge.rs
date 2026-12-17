use windows::core::VARIANT;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationLegacyIAccessiblePattern, IUIAutomationTogglePattern, TreeScope_Descendants,
    ToggleState_On, UIA_AriaPropertiesPropertyId, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ControlTypePropertyId, UIA_CustomControlTypeId,
    UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId, UIA_TextControlTypeId,
    UIA_TogglePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible,
};

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(hwnd: HWND, hdcblt: HDC, nflags: u32) -> BOOL;
}

const PW_RENDERFULLCONTENT: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopPlayerKind {
    SoundCloud,
    YandexMusic,
    Other,
}

pub fn detect_player_kind(app_id: &str) -> DesktopPlayerKind {
    let low = app_id.to_lowercase();
    if low.contains("soundcloud") || low.contains("soundcouch") {
        DesktopPlayerKind::SoundCloud
    } else if low.contains("yandex") || low.contains("яндекс") {
        DesktopPlayerKind::YandexMusic
    } else {
        DesktopPlayerKind::Other
    }
}

fn find_player_window(kind: DesktopPlayerKind) -> Option<HWND> {
    struct Search {
        kind: DesktopPlayerKind,
        found: HWND,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let s = &mut *(lparam.0 as *mut Search);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let mut buf = [0u16; 256];
        let tlen = GetWindowTextW(hwnd, &mut buf);
        let title_low = if tlen > 0 {
            String::from_utf16_lossy(&buf[..tlen as usize]).to_lowercase()
        } else {
            String::new()
        };

        // 1. Fast title match (important for UWP SoundCloud hosted in ApplicationFrameHost.exe!)
        let by_title = match s.kind {
            DesktopPlayerKind::SoundCloud => title_low.contains("soundcloud"),
            DesktopPlayerKind::YandexMusic => {
                title_low.contains("яндекс музыка") || title_low.contains("yandex music")
            }
            DesktopPlayerKind::Other => false,
        };
        if by_title {
            s.found = hwnd;
            return BOOL(0);
        }

        // 2. Process image name match (important for Electron Yandex Music whose title changes to track name!)
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut path_buf = [0u16; 512];
                let mut len = path_buf.len() as u32;
                let ok = QueryFullProcessImageNameW(
                    proc_h,
                    PROCESS_NAME_WIN32,
                    windows::core::PWSTR(path_buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok();
                let _ = CloseHandle(proc_h);
                if ok {
                    let exe = String::from_utf16_lossy(&path_buf[..len as usize]).to_lowercase();
                    let by_exe = match s.kind {
                        DesktopPlayerKind::SoundCloud => exe.contains("soundcouch"),
                        DesktopPlayerKind::YandexMusic => {
                            exe.contains("яндекс музыка")
                                || exe.contains("yandexmusic")
                                || exe.contains("yandex music")
                        }
                        DesktopPlayerKind::Other => false,
                    };
                    if by_exe {
                        let mut rc = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut rc);
                        if (rc.right - rc.left) > 120 && (rc.bottom - rc.top) > 120 || IsIconic(hwnd).as_bool() {
                            s.found = hwnd;
                            return BOOL(0);
                        }
                    }
                }
            }
        }
        BOOL(1)
    }

    let mut search = Search {
        kind,
        found: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut _ as isize));
    }
    if search.found.is_invalid() || search.found.0.is_null() {
        None
    } else {
        Some(search.found)
    }
}

fn parse_mm_ss(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.len() > 10 {
        return None;
    }
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() == 2 {
        let m: u32 = parts[0].parse().ok()?;
        let sec: u32 = parts[1].parse().ok()?;
        if sec < 60 && m < 600 {
            return Some((m * 60 + sec) as f64);
        }
    } else if parts.len() == 3 {
        let h: u32 = parts[0].parse().ok()?;
        let m: u32 = parts[1].parse().ok()?;
        let sec: u32 = parts[2].parse().ok()?;
        if m < 60 && sec < 60 && h < 24 {
            return Some((h * 3600 + m * 60 + sec) as f64);
        }
    }
    None
}

thread_local! {
    static CACHED_UIA: std::cell::RefCell<Option<IUIAutomation>> = const { std::cell::RefCell::new(None) };
}

unsafe fn get_uia() -> Option<IUIAutomation> {
    CACHED_UIA.with(|cell| {
        let mut opt = cell.borrow_mut();
        if opt.is_none() {
            *opt = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
        }
        opt.clone()
    })
}

/// Reads `(elapsed_secs, duration_secs)` from SoundCloud Desktop / Yandex Music Desktop UIAutomation text controls
pub fn query_desktop_timeline(kind: DesktopPlayerKind) -> Option<(f64, f64)> {
    if kind == DesktopPlayerKind::Other {
        return None;
    }
    let hwnd = find_player_window(kind)?;
    unsafe {
        let uia = get_uia()?;
        let root = uia.ElementFromHandle(hwnd).ok()?;
        let cond = uia
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_TextControlTypeId.0 as i32),
            )
            .ok()?;
        let arr = root.FindAll(TreeScope_Descendants, &cond).ok()?;
        let count = arr.Length().unwrap_or(0).min(160);

        let mut times: Vec<(i32, f64)> = Vec::new();
        for i in 0..count {
            let Ok(el) = arr.GetElement(i) else { continue };
            let name = el
                .CurrentName()
                .map(|b| b.to_string())
                .unwrap_or_default();
            if let Some(secs) = parse_mm_ss(&name) {
                let x = el
                    .CurrentBoundingRectangle()
                    .map(|r| r.left)
                    .unwrap_or(0);
                times.push((x, secs));
            }
        }

        if times.len() >= 2 {
            times.sort_by_key(|&(x, _)| x);
            let pos = times[0].1;
            let dur = times[times.len() - 1].1;
            if dur >= 1.0 && pos <= dur + 2.0 {
                return Some((pos, dur));
            }
        }
    }
    None
}

unsafe fn is_element_toggled_on(el: &IUIAutomationElement) -> bool {
    if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
        if let Ok(st) = pat.CurrentToggleState() {
            return st == ToggleState_On;
        }
    }
    if let Ok(v) = el.GetCurrentPropertyValue(UIA_AriaPropertiesPropertyId) {
        if let Ok(b) = windows::core::BSTR::try_from(&v) {
            let s = b.to_string().to_lowercase();
            if s.contains("pressed=true") || s.contains("checked=true") {
                return true;
            }
            if s.contains("pressed=false") || s.contains("checked=false") {
                return false;
            }
        }
    }
    if let Ok(leg) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
        UIA_LegacyIAccessiblePatternId,
    ) {
        if let Ok(st) = leg.CurrentState() {
            // STATE_SYSTEM_PRESSED (0x08) | STATE_SYSTEM_CHECKED (0x10)
            if (st & 0x18) != 0 {
                return true;
            }
        }
    }
    false
}

unsafe fn click_uia_element(el: &IUIAutomationElement) -> bool {
    if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        if pat.Invoke().is_ok() {
            return true;
        }
    }
    if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
        if pat.Toggle().is_ok() {
            return true;
        }
    }
    if let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
        UIA_LegacyIAccessiblePatternId,
    ) {
        if pat.DoDefaultAction().is_ok() {
            return true;
        }
    }
    false
}

fn is_ym_shuffle_name(name: &str, aid: &str) -> bool {
    name.contains("в случайном порядке")
        || name == "shuffle"
        || name.contains("перемеш")
        || name.contains("случайн")
        || aid.contains("shuffle")
}

fn classify_ym_repeat_name(name: &str, aid: &str) -> Option<u8> {
    if name.contains("повтор трека") || name.contains("repeat track") || aid.contains("repeat_one")
    {
        Some(2)
    } else if name.contains("повтор списка")
        || name.contains("repeat playlist")
        || aid.contains("repeat_context")
    {
        Some(1)
    } else if name == "повтор"
        || name == "повторять"
        || name == "repeat"
        || aid.contains("repeat_button")
    {
        Some(0)
    } else {
        None
    }
}

/// Finds SoundCloud's horizontal transport row `[Volume, Shuffle, Prev, Play/Pause, Next, Repeat, Speed]`
unsafe fn find_sc_transport_buttons(
    uia: &IUIAutomation,
    root: &IUIAutomationElement,
) -> Option<(IUIAutomationElement, IUIAutomationElement)> {
    let c_btn = uia
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_ButtonControlTypeId.0 as i32),
        )
        .ok()?;
    let c_cus = uia
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_CustomControlTypeId.0 as i32),
        )
        .ok()?;
    let cond = uia.CreateOrCondition(&c_btn, &c_cus).ok()?;
    let arr = root.FindAll(TreeScope_Descendants, &cond).ok()?;
    let count = arr.Length().unwrap_or(0).min(240);

    let mut row: Vec<(i32, i32, IUIAutomationElement)> = Vec::new();
    for i in 0..count {
        let Ok(el) = arr.GetElement(i) else { continue };
        let name = el
            .CurrentName()
            .map(|b| b.to_string())
            .unwrap_or_default()
            .to_lowercase();
        let aid = el
            .CurrentAutomationId()
            .map(|b| b.to_string())
            .unwrap_or_default()
            .to_lowercase();
        if let Ok(rc) = el.CurrentBoundingRectangle() {
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if (20..=76).contains(&w) && (20..=76).contains(&h) {
                let _ = (name, aid);
                row.push((rc.left, (rc.top + rc.bottom) / 2, el));
            }
        }
    }

    if row.len() < 5 {
        return None;
    }

    let mut best_group: Vec<(i32, IUIAutomationElement)> = Vec::new();
    for &(_, cy, _) in &row {
        let mut grp: Vec<(i32, IUIAutomationElement)> = row
            .iter()
            .filter(|&&(_, y2, _)| (y2 - cy).abs() <= 18)
            .map(|(x, _, el)| (*x, el.clone()))
            .collect();
        grp.sort_by_key(|(x, _)| *x);
        // Deduplicate overlapping wrapper elements at the same X coordinate (±10px)
        grp.dedup_by(|a, b| (a.0 - b.0).abs() <= 10);
        if grp.len() > best_group.len() {
            best_group = grp;
        }
    }

    if best_group.len() >= 5 {
        // SoundCloud transport bar is always `[ Volume (0), Shuffle (1), Prev, Play/Pause, Next, Repeat (len-2), Speed (len-1) ]`
        let shuf = if best_group.len() >= 7 {
            best_group.get(1)?.1.clone()
        } else {
            best_group.first()?.1.clone()
        };
        let rep = if best_group.len() >= 7 {
            best_group.get(best_group.len() - 2)?.1.clone()
        } else {
            best_group.last()?.1.clone()
        };
        Some((shuf, rep))
    } else {
        None
    }
}

/// Inspects SoundCloud's off-screen rendered pixels via `PrintWindow` (works even while occluded by our popup!)
/// to read the exact visual state of Shuffle (`bool`) and Repeat (`0 = Off, 1 = All, 2 = One`).
unsafe fn inspect_sc_visual_modes(
    hwnd: HWND,
    shuf_el: &IUIAutomationElement,
    rep_el: &IUIAutomationElement,
) -> Option<(bool, u8)> {
    if IsIconic(hwnd).as_bool() {
        return None;
    }
    let mut win_rc = RECT::default();
    if GetWindowRect(hwnd, &mut win_rc).is_err() {
        return None;
    }
    let ww = win_rc.right - win_rc.left;
    let wh = win_rc.bottom - win_rc.top;
    if ww <= 100 || wh <= 100 || ww > 4200 || wh > 3000 {
        return None;
    }

    let shuf_rc = shuf_el.CurrentBoundingRectangle().ok()?;
    let rep_rc = rep_el.CurrentBoundingRectangle().ok()?;
    if (rep_rc.right - rep_rc.left) < 16 || (shuf_rc.right - shuf_rc.left) < 16 {
        return None;
    }

    let screen_dc = GetDC(None);
    if screen_dc.is_invalid() {
        return None;
    }
    let mem_dc = CreateCompatibleDC(screen_dc);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ww,
            biHeight: -wh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        return None;
    };
    let old = SelectObject(mem_dc, hbmp);
    let pw_ok = PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT).as_bool();
    SelectObject(mem_dc, old);

    let mut result = None;
    if pw_ok && !bits.is_null() {
        let px = std::slice::from_raw_parts(bits as *const u8, (ww * wh * 4) as usize);

        let sample_rect = |rc: RECT| -> (f32, u32, u32) {
            let l = (rc.left - win_rc.left).clamp(0, ww - 1);
            let t = (rc.top - win_rc.top).clamp(0, wh - 1);
            let r = (rc.right - win_rc.left).clamp(l + 1, ww);
            let b = (rc.bottom - win_rc.top).clamp(t + 1, wh);
            let bw = (r - l).max(1);
            let bh = (b - t).max(1);
            let mut white = 0u32;
            let mut total = 0u32;
            let mut tr_white = 0u32;
            let mut bl_white = 0u32;

            for y in t..b {
                let ny = (y - t) as f32 / bh as f32;
                for x in l..r {
                    let nx = (x - l) as f32 / bw as f32;
                    let idx = ((y * ww + x) * 4) as usize;
                    let pb = px[idx];
                    let pg = px[idx + 1];
                    let pr = px[idx + 2];
                    total += 1;
                    if pr > 200 && pg > 200 && pb > 200 {
                        white += 1;
                        // Top-right badge zone vs symmetric bottom-left loop zone
                        if (0.50..=0.86).contains(&nx) && (0.14..=0.50).contains(&ny) {
                            tr_white += 1;
                        } else if (0.14..=0.50).contains(&nx) && (0.50..=0.86).contains(&ny) {
                            bl_white += 1;
                        }
                    }
                }
            }
            (white as f32 / total.max(1) as f32, tr_white, bl_white)
        };

        let (shuf_white_ratio, _, _) = sample_rect(shuf_rc);
        // Shuffle OFF in SoundCloud is dim gray (< 160 RGB -> 0.0 white ratio); Shuffle ON is solid white circle (> 0.24) or bright white (> 0.03)
        let shuffle_on = shuf_white_ratio > 0.035;

        let (rep_white_ratio, tr_w, bl_w) = sample_rect(rep_rc);
        let repeat_mode = if rep_white_ratio >= 0.24 {
            // Solid white filled circle! Check if it has a dark '1' badge asymmetry or is Repeat All:
            // In SoundCloud, solid white circle = Repeat All (1)
            1
        } else if tr_w >= bl_w + 6 && (tr_w as f32) > (bl_w as f32) * 1.28 {
            // Black background + white loop + bright white '1' badge in top-right quadrant = Repeat One (2)!
            2
        } else {
            // Symmetric thin outline (or disabled gray) = Repeat Off (0)
            0
        };

        result = Some((shuffle_on, repeat_mode));
    }

    let _ = DeleteObject(hbmp);
    let _ = DeleteDC(mem_dc);
    ReleaseDC(None, screen_dc);
    result
}

/// Queries live `(shuffle_active, repeat_mode)` directly from SoundCloud Desktop or Yandex Music Desktop!
pub fn query_desktop_playback_modes(kind: DesktopPlayerKind) -> Option<(bool, u8)> {
    if kind == DesktopPlayerKind::Other {
        return None;
    }
    let hwnd = find_player_window(kind)?;
    unsafe {
        let uia = get_uia()?;
        let root = uia.ElementFromHandle(hwnd).ok()?;

        match kind {
            DesktopPlayerKind::YandexMusic => {
                // Fast targeted scan of Buttons & CheckBoxes only (~40 elements instead of 3,000 DOM nodes!)
                let c_btn = uia
                    .CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_ButtonControlTypeId.0 as i32),
                    )
                    .ok()?;
                let c_chk = uia
                    .CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_CheckBoxControlTypeId.0 as i32),
                    )
                    .ok()?;
                let cond = uia.CreateOrCondition(&c_btn, &c_chk).ok()?;
                let arr = root.FindAll(TreeScope_Descendants, &cond).ok()?;
                let count = arr.Length().unwrap_or(0).min(220);

                let mut found_shuf: Option<bool> = None;
                let mut found_rep: Option<u8> = None;

                for i in 0..count {
                    let Ok(el) = arr.GetElement(i) else { continue };
                    let name = el
                        .CurrentName()
                        .map(|b| b.to_string())
                        .unwrap_or_default()
                        .to_lowercase();
                    let aid = el
                        .CurrentAutomationId()
                        .map(|b| b.to_string())
                        .unwrap_or_default()
                        .to_lowercase();
                    if name.is_empty() && aid.is_empty() {
                        continue;
                    }
                    if found_shuf.is_none() && is_ym_shuffle_name(&name, &aid) {
                        found_shuf = Some(is_element_toggled_on(&el));
                    } else if found_rep.is_none() {
                        if let Some(m) = classify_ym_repeat_name(&name, &aid) {
                            let mode = if m == 0 && is_element_toggled_on(&el) {
                                1
                            } else {
                                m
                            };
                            found_rep = Some(mode);
                        }
                    }
                    if found_shuf.is_some() && found_rep.is_some() {
                        break;
                    }
                }
                if found_shuf.is_some() || found_rep.is_some() {
                    return Some((found_shuf.unwrap_or(false), found_rep.unwrap_or(0)));
                }
                None
            }
            DesktopPlayerKind::SoundCloud => {
                let (shuf_el, rep_el) = find_sc_transport_buttons(&uia, &root)?;
                inspect_sc_visual_modes(hwnd, &shuf_el, &rep_el)
            }
            DesktopPlayerKind::Other => None,
        }
    }
}

/// Invokes the Shuffle or Repeat button inside SoundCloud Desktop or Yandex Music Desktop via UIAutomation.
pub fn invoke_desktop_control(kind: DesktopPlayerKind, is_shuffle: bool) -> bool {
    if kind == DesktopPlayerKind::Other {
        return false;
    }
    let Some(hwnd) = find_player_window(kind) else {
        return false;
    };

    unsafe {
        let Some(uia) = get_uia() else {
            return false;
        };
        let Ok(root) = uia.ElementFromHandle(hwnd) else {
            return false;
        };

        match kind {
            DesktopPlayerKind::YandexMusic => {
                let Ok(c_btn) = uia.CreatePropertyCondition(
                    UIA_ControlTypePropertyId,
                    &VARIANT::from(UIA_ButtonControlTypeId.0 as i32),
                ) else {
                    return false;
                };
                let Ok(c_chk) = uia.CreatePropertyCondition(
                    UIA_ControlTypePropertyId,
                    &VARIANT::from(UIA_CheckBoxControlTypeId.0 as i32),
                ) else {
                    return false;
                };
                let Ok(cond) = uia.CreateOrCondition(&c_btn, &c_chk) else {
                    return false;
                };
                let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond) else {
                    return false;
                };
                let count = arr.Length().unwrap_or(0).min(220);

                // Iterate in reverse because Yandex Music's player bar is at the bottom of the DOM!
                for i in (0..count).rev() {
                    let Ok(el) = arr.GetElement(i) else { continue };
                    let name = el
                        .CurrentName()
                        .map(|b| b.to_string())
                        .unwrap_or_default()
                        .to_lowercase();
                    let aid = el
                        .CurrentAutomationId()
                        .map(|b| b.to_string())
                        .unwrap_or_default()
                        .to_lowercase();
                    let matched = if is_shuffle {
                        is_ym_shuffle_name(&name, &aid)
                    } else {
                        classify_ym_repeat_name(&name, &aid).is_some()
                    };
                    if matched && click_uia_element(&el) {
                        return true;
                    }
                }
                false
            }
            DesktopPlayerKind::SoundCloud => {
                if let Some((shuf_el, rep_el)) = find_sc_transport_buttons(&uia, &root) {
                    let target = if is_shuffle { &shuf_el } else { &rep_el };
                    return click_uia_element(target);
                }
                false
            }
            DesktopPlayerKind::Other => false,
        }
    }
}
