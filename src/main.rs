#![windows_subsystem = "windows"]

mod anim;
mod bridge;
mod config;
mod hd_cover;
mod hotkeys;
mod icons;
mod look;
mod media;
mod menu_window;
mod player_bridge;
mod player_window;
mod render;
mod settings_window;
mod updater;
mod visualizer;
mod volume;
mod vpn;

use std::cell::RefCell;
use std::time::{Duration, Instant};
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO,
    NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, QUNS_BUSY,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetWindow, GetWindowRect, IsWindowVisible, LoadCursorW, LoadIconW,
    WM_CHAR,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, GW_HWNDPREV,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDI_APPLICATION, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG,
    SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WINDOWPOS, WM_ACTIVATE,
    WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSKEYDOWN, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use anim::FrameClock;
use config::{AnchorEdge, AnimationProfile, AppConfig, PopupPlacement, PositionMode, VisualStyle};
use hotkeys::{
    apply_hotkeys, format_vk_combo, unregister_all, HK_ID_FULLSCREEN, HK_ID_NEXT,
    HK_ID_LIKE, HK_ID_PLAY_PAUSE, HK_ID_PREV, HK_ID_REPEAT, HK_ID_SHUFFLE, HK_ID_VOL_DOWN,
    HK_ID_VOL_MUTE, HK_ID_VOL_UP,
};
use media::{MediaCommand, MediaController};
use menu_window::{ContextMenuRenderer, MenuAction, MENU_DIP_H, MENU_DIP_W};
use player_window::{
    popup_dip_height, ExpandedPlayerRenderer, PlayerHit, PlayerMode, POPUP_WIN_DIP_H,
    POPUP_WIN_DIP_W,
};
use render::{HitZone, IslandRenderer};
use settings_window::{
    apply_slider_ratio, HotkeySlot, SettingsStudioRenderer, SliderId, StudioControl, STUDIO_DIP_H,
    STUDIO_DIP_W,
};
use visualizer::AudioVisualizer;

const WM_TRAY: u32 = WM_APP + 10;
const WM_SYNC_ISLAND_POS: u32 = WM_APP + 20;
const WM_OPEN_STUDIO_ASYNC: u32 = WM_APP + 21;
const WM_SET_PLAYER_ASYNC: u32 = WM_APP + 22;
const WM_OPEN_MENU_ASYNC: u32 = WM_APP + 23;

const TIMER_RENDER: usize = 1;
const TIMER_TOPMOST: usize = 2;
const TIMER_SLOW: usize = 3;

const CMD_OPEN_STUDIO: usize = 1000;
const CMD_EXIT: usize = 1001;
const CMD_OPEN_CONFIG: usize = 1002;
const CMD_RELOAD_CONFIG: usize = 1003;
const CMD_OPEN_POPUP: usize = 1007;
const CMD_OPEN_FULLSCREEN: usize = 1008;
const CMD_ANCHOR_BASE: usize = 1100;
const CMD_STYLE_BASE: usize = 1200;
const CMD_MON_BASE: usize = 2000;

/// Lock-free flags read inside `WM_WINDOWPOSCHANGING` so synchronous Win32 callbacks never touch `RefCell`
static FORCE_TOPMOST_FLAG: AtomicBool = AtomicBool::new(true);
static HIDDEN_BY_FS_FLAG: AtomicBool = AtomicBool::new(false);

struct AppState {
    hwnd_island: HWND,
    hwnd_player: HWND,
    hwnd_studio: HWND,
    hwnd_menu: HWND,
    clock: FrameClock,
    cfg: AppConfig,
    media: MediaController,
    bridge: bridge::MediaBridge,
    updater: updater::UpdaterState,
    vis: AudioVisualizer,
    renderer: IslandRenderer,
    player_renderer: ExpandedPlayerRenderer,
    studio_renderer: SettingsStudioRenderer,
    menu_renderer: ContextMenuRenderer,

    vpn_connected: bool,
    island_hover: HitZone,
    island_mouse_inside: bool,
    dragging_island: bool,
    drag_moved: bool,
    drag_start_cursor: POINT,
    drag_start_win: POINT,
    hidden_by_fs: bool,

    player_mode: PlayerMode,
    player_opens_from_bottom: bool,
    player_hover: PlayerHit,
    player_scrubbing: bool,
    player_scrub_ratio: Option<f64>,
    player_vol_dragging: bool,
    last_wheel_time: std::time::Instant,
    suppress_popup_close_until: Option<std::time::Instant>,
    hidden_by_no_media: bool,

    studio_visible: bool,
    studio_hover: Option<(f32, f32)>,
    studio_dragging_win: bool,
    studio_drag_start_cursor: POINT,
    studio_drag_start_win: POINT,
    studio_active_slider: Option<(SliderId, D2D_RECT_F)>,
    studio_recording_hk: Option<HotkeySlot>,

    menu_visible: bool,
    menu_hover: Option<(f32, f32)>,

    update_notified: bool,
    restored_vol_apps: std::collections::HashSet<String>,
    idle_skip_counter: u8,
    cached_mon_count: usize,
    last_island_interact: Instant,
    pre_mute_vol: f32,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn mode_to_wparam(mode: PlayerMode) -> WPARAM {
    WPARAM(match mode {
        PlayerMode::Hidden => 0,
        PlayerMode::Popup => 1,
        PlayerMode::Fullscreen => 2,
    })
}

fn wparam_to_mode(w: WPARAM) -> PlayerMode {
    match w.0 {
        1 => PlayerMode::Popup,
        2 => PlayerMode::Fullscreen,
        _ => PlayerMode::Hidden,
    }
}

fn post_sync_island(hwnd_island: HWND) {
    unsafe {
        let _ = PostMessageW(hwnd_island, WM_SYNC_ISLAND_POS, WPARAM(0), LPARAM(0));
    }
}

fn post_open_studio(hwnd_island: HWND) {
    unsafe {
        let _ = PostMessageW(hwnd_island, WM_OPEN_STUDIO_ASYNC, WPARAM(0), LPARAM(0));
    }
}

fn post_player_mode(hwnd_island: HWND, mode: PlayerMode) {
    unsafe {
        let _ = PostMessageW(
            hwnd_island,
            WM_SET_PLAYER_ASYNC,
            mode_to_wparam(mode),
            LPARAM(0),
        );
    }
}

fn post_open_menu(hwnd_island: HWND) {
    unsafe {
        let _ = PostMessageW(hwnd_island, WM_OPEN_MENU_ASYNC, WPARAM(0), LPARAM(0));
    }
}

fn current_volume_for(app: &AppState, raw_source: &str, wasapi_vol: Option<f32>) -> f32 {
    let bsnap = app.bridge.snapshot_for(raw_source);
    let src_low = raw_source.to_lowercase();
    let br_low = bsnap.browser.to_lowercase();
    if bsnap.connected && !br_low.is_empty() && src_low.contains(&br_low) {
        if let Some(bv) = bsnap.volume {
            return bv;
        }
    }
    wasapi_vol.unwrap_or(1.0)
}

fn apply_volume_cmd(app: &AppState, raw_source: &str, v: f32) {
    let bsnap = app.bridge.snapshot_for(raw_source);
    let src_low = raw_source.to_lowercase();
    let br_low = bsnap.browser.to_lowercase();
    if bsnap.connected && !br_low.is_empty() && src_low.contains(&br_low) && bsnap.volume.is_some() {
        app.bridge
            .send_for(raw_source, bridge::BridgeCommand::SetVolume(v));
    } else {
        app.media.send(MediaCommand::SetVolume(v));
    }
}

fn execute_open_menu() {
    let target = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        let app = borrow.as_mut()?;
        let mut pt = POINT::default();
        let mut ir = RECT::default();
        let mut mon = target_monitor_rect(&app.cfg, app.hwnd_island);
        unsafe {
            let _ = GetCursorPos(&mut pt);
            let _ = GetWindowRect(app.hwnd_island, &mut ir);
            let hmon = windows::Win32::Graphics::Gdi::MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                mon = mi.rcMonitor;
            }
        }
        let scale = dpi_scale(app.hwnd_island);
        let pw = ((MENU_DIP_W as f32) * scale).round() as i32;
        let ph = ((MENU_DIP_H as f32) * scale).round() as i32;

        let on_island = pt.x >= ir.left && pt.x <= ir.right && pt.y >= ir.top && pt.y <= ir.bottom;
        let x = pt.x.clamp(mon.left + 8, (mon.right - pw - 8).max(mon.left + 8));
        let anchor_top = if on_island { ir.top } else { pt.y };
        let y = if anchor_top - ph - 8 >= mon.top + 6 {
            anchor_top - ph - 8
        } else if on_island {
            (ir.bottom + 8).min(mon.bottom - ph - 8)
        } else {
            (pt.y + 8).min(mon.bottom - ph - 8)
        };
        app.menu_visible = true;
        app.menu_hover = None;
        Some((app.hwnd_menu, x, y, pw, ph))
    });
    if let Some((h_menu, x, y, pw, ph)) = target {
        // Hide popup if open so the context menu is always cleanly on top!
        APP.with(|cell| {
            if let Ok(mut b) = cell.try_borrow_mut() {
                if let Some(app) = b.as_mut() {
                    if app.player_mode == PlayerMode::Popup {
                        app.player_mode = PlayerMode::Hidden;
                        unsafe {
                            let _ = ShowWindow(app.hwnd_player, SW_HIDE);
                        }
                    }
                }
            }
        });
        apply_popup_blur(h_menu, true, true);
        unsafe {
            let _ = SetWindowPos(
                h_menu,
                HWND_TOPMOST,
                x,
                y,
                pw,
                ph,
                SET_WINDOW_POS_FLAGS(0),
            );
            let _ = ShowWindow(h_menu, SW_SHOW);
            let _ = SetForegroundWindow(h_menu);
        }
    }
}

fn execute_close_menu() {
    let h_opt = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        let app = borrow.as_mut()?;
        app.menu_visible = false;
        app.menu_hover = None;
        Some(app.hwnd_menu)
    });
    if let Some(h) = h_opt {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut AccentPolicy,
    cb_data: usize,
}

fn desired_autostart_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    // When installed via RustyFiles (`.../rustyfiles-addons/usagi-island/<ver>/usagi-island.exe`),
    // prefer the steady `current` junction if present so updates never break the Run entry.
    let target = exe
        .parent()
        .and_then(|ver_dir| ver_dir.parent())
        .and_then(|addon_dir| {
            let steady = addon_dir.join("current").join(exe.file_name()?);
            if steady.is_file() {
                Some(steady)
            } else {
                None
            }
        })
        .unwrap_or(exe);
    Some(format!("\"{}\"", target.to_string_lossy()))
}

fn apply_autostart_registry(enable: bool) {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
    };
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        if enable {
            if let Some(val) = desired_autostart_command() {
                let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
                // Read existing value first and only write if missing or stale
                let mut buf = [0u16; 520];
                let mut cb = (buf.len() * std::mem::size_of::<u16>()) as u32;
                let mut vtype = REG_VALUE_TYPE::default();
                let same = RegQueryValueExW(
                    hkey,
                    w!("UsagiIsland"),
                    None,
                    Some(&mut vtype),
                    Some(buf.as_mut_ptr() as *mut u8),
                    Some(&mut cb),
                )
                .is_ok()
                    && vtype == REG_SZ
                    && {
                        let len = (cb as usize / 2).min(buf.len());
                        let end = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
                        String::from_utf16_lossy(&buf[..end]).eq_ignore_ascii_case(&val)
                    };
                if !same {
                    let bytes = std::slice::from_raw_parts(
                        wide.as_ptr() as *const u8,
                        wide.len() * std::mem::size_of::<u16>(),
                    );
                    let _ = RegSetValueExW(hkey, w!("UsagiIsland"), 0, REG_SZ, Some(bytes));
                }
            }
        } else {
            let _ = RegDeleteValueW(hkey, w!("UsagiIsland"));
        }
        let _ = RegCloseKey(hkey);
    }
}

fn apply_popup_blur(hwnd: HWND, enable: bool, round_corners: bool) {
    unsafe {
        let pref = if enable && round_corners {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            size_of::<u32>() as u32,
        );
        if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
            if let Some(proc) =
                GetProcAddress(user32, windows::core::s!("SetWindowCompositionAttribute"))
            {
                let func: extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL =
                    std::mem::transmute(proc);
                let mut policy = AccentPolicy {
                    accent_state: if enable { 4 } else { 0 }, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                    accent_flags: 2,
                    gradient_color: if enable { 0x0112141A } else { 0 },
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 19,
                    pv_data: &mut policy,
                    cb_data: size_of::<AccentPolicy>(),
                };
                let _ = func(hwnd, &mut data);
            }
        }
    }
}

fn set_pointer_cursor(pointer: bool) {
    unsafe {
        let id = if pointer { IDC_HAND } else { IDC_ARROW };
        if let Ok(cur) = LoadCursorW(None, id) {
            let _ = SetCursor(cur);
        }
    }
}

fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        (dpi as f32) / 96.0
    }
}

fn enumerate_monitors() -> Vec<RECT> {
    let mut list: Vec<RECT> = Vec::new();
    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _: HDC,
        _: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let vec = &mut *(lparam.0 as *mut Vec<RECT>);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            vec.push(mi.rcMonitor);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list
}

fn target_monitor_rect(cfg: &AppConfig, fallback_hwnd: HWND) -> RECT {
    let mons = enumerate_monitors();
    if cfg.position_mode == PositionMode::Anchor {
        if let Some(&rc) = mons.get(cfg.monitor_index.saturating_sub(1)) {
            return rc;
        }
    }
    unsafe {
        let hmon = MonitorFromWindow(fallback_hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return mi.rcMonitor;
        }
    }
    mons.first().copied().unwrap_or(RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    })
}

fn compute_island_rect(hwnd: HWND, cfg: &AppConfig) -> (i32, i32, i32, i32) {
    let scale = dpi_scale(hwnd);
    let pw = ((cfg.total_window_dip_width() as f32) * scale).round() as i32;
    let ph = ((cfg.total_window_dip_height() as f32) * scale).round() as i32;
    let pad_x = (6.0 * scale).round() as i32;
    let pad_y = (4.0 * scale).round() as i32;
    let ox = ((cfg.offset_x as f32) * scale).round() as i32;
    let oy = ((cfg.offset_y as f32) * scale).round() as i32;

    let (x, y) = match cfg.position_mode {
        PositionMode::Free => (cfg.free_x, cfg.free_y),
        PositionMode::Anchor => {
            let mon = target_monitor_rect(cfg, hwnd);
            let mw = mon.right - mon.left;
            let x = match cfg.anchor {
                AnchorEdge::BottomLeft | AnchorEdge::TopLeft => mon.left + ox - pad_x,
                AnchorEdge::BottomCenter | AnchorEdge::TopCenter => mon.left + (mw - pw) / 2 + ox,
                AnchorEdge::BottomRight | AnchorEdge::TopRight => mon.right - pw - ox + pad_x,
            };
            let y = match cfg.anchor {
                AnchorEdge::TopLeft | AnchorEdge::TopCenter | AnchorEdge::TopRight => {
                    mon.top + oy - pad_y
                }
                AnchorEdge::BottomLeft | AnchorEdge::BottomCenter | AnchorEdge::BottomRight => {
                    mon.bottom - ph - oy + pad_y
                }
            };
            (x, y)
        }
    };
    (x, y, pw, ph)
}

/// Checks if any *visible* external window jumped above `hwnd_island` in Z-order (e.g. RustyFiles dock)
/// and raises our windows back to the top without ever holding a `RefCell` borrow during `SetWindowPos`.
fn enforce_topmost_above_dock_safe() {
    let snap = APP.with(|cell| {
        let Ok(borrow) = cell.try_borrow() else {
            return None;
        };
        let app = borrow.as_ref()?;
        if !app.cfg.force_topmost || app.hidden_by_fs {
            return None;
        }
        Some((
            app.hwnd_island,
            app.hwnd_player,
            app.hwnd_studio,
            app.hwnd_menu,
            app.player_mode != PlayerMode::Hidden,
            app.studio_visible,
            app.menu_visible,
        ))
    });

    let Some((h_island, h_player, h_studio, h_menu, player_vis, studio_vis, menu_vis)) = snap else {
        return;
    };

    unsafe {
        // Yield to Windows Snipping Tool (Ножницы) and system overlays — never cover them!
        let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        if !fg.is_invalid() {
            let mut cls = [0u16; 128];
            let clen = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(fg, &mut cls);
            if clen > 0 {
                let cname = String::from_utf16_lossy(&cls[..clen as usize]);
                if cname.contains("ScreenClipping")
                    || cname.contains("Snipping")
                    || cname == "Microsoft-Windows-SnippingTool"
                {
                    return;
                }
            }
        }
        if menu_vis {
            return;
        }

        let mut island_rc = RECT::default();
        if GetWindowRect(h_island, &mut island_rc).is_err() {
            return;
        }
        let mut mon_rc = RECT::default();
        let hmon = MonitorFromWindow(h_island, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            mon_rc = mi.rcMonitor;
        }
        let mon_w = (mon_rc.right - mon_rc.left).max(1);
        let mon_h = (mon_rc.bottom - mon_rc.top).max(1);

        let mut cur = GetWindow(h_island, GW_HWNDPREV).unwrap_or_default();
        let mut covered_by_visible_external = false;
        let mut steps = 0;
        while !cur.is_invalid() && steps < 48 {
            if cur != h_player && cur != h_studio && cur != h_menu && IsWindowVisible(cur).as_bool()
            {
                let mut cur_rc = RECT::default();
                let overlaps = GetWindowRect(cur, &mut cur_rc).is_ok()
                    && cur_rc.left < island_rc.right
                    && cur_rc.right > island_rc.left
                    && cur_rc.top < island_rc.bottom
                    && cur_rc.bottom > island_rc.top;
                if !overlaps {
                    cur = GetWindow(cur, GW_HWNDPREV).unwrap_or_default();
                    steps += 1;
                    continue;
                }
                // If a fullscreen game/app covers this entire monitor, never fight it for Z-order.
                if (cur_rc.right - cur_rc.left) >= mon_w && (cur_rc.bottom - cur_rc.top) >= mon_h {
                    return;
                }
                let mut cls = [0u16; 128];
                let clen = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(cur, &mut cls);
                let cname = if clen > 0 {
                    String::from_utf16_lossy(&cls[..clen as usize])
                } else {
                    String::new()
                };
                if cname.contains("ScreenClipping")
                    || cname.contains("Snipping")
                    || cname == "Windows.UI.Core.CoreWindow"
                {
                    return;
                }
                covered_by_visible_external = true;
                break;
            }
            cur = GetWindow(cur, GW_HWNDPREV).unwrap_or_default();
            steps += 1;
        }

        if covered_by_visible_external {
            let _ = SetWindowPos(
                h_island,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            if player_vis {
                let _ = SetWindowPos(
                    h_player,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            if studio_vis {
                let _ = SetWindowPos(
                    h_studio,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

fn execute_sync_island() {
    let target = APP.with(|cell| {
        let Ok(borrow) = cell.try_borrow() else {
            return None;
        };
        let app = borrow.as_ref()?;
        FORCE_TOPMOST_FLAG.store(app.cfg.force_topmost, Ordering::Relaxed);
        let (x, y, pw, ph) = compute_island_rect(app.hwnd_island, &app.cfg);
        Some((app.hwnd_island, x, y, pw, ph))
    });
    if let Some((hwnd, x, y, pw, ph)) = target {
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_NOACTIVATE);
        }
    }
}

fn execute_open_studio() {
    let mut studio_is_gpu = false;
    let target = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        let app = borrow.as_mut()?;
        let mon = target_monitor_rect(&app.cfg, app.hwnd_island);
        let scale = dpi_scale(app.hwnd_island);
        let pw = ((STUDIO_DIP_W as f32) * scale).round() as i32;
        let ph = ((STUDIO_DIP_H as f32) * scale).round() as i32;
        let x = mon.left + ((mon.right - mon.left) - pw) / 2;
        let y = mon.top + ((mon.bottom - mon.top) - ph) / 2;
        app.studio_visible = true;
        app.studio_recording_hk = None;
        studio_is_gpu = app.studio_renderer.surface.is_gpu();
        Some((app.hwnd_studio, x, y, pw, ph))
    });
    if let Some((h_studio, x, y, pw, ph)) = target {
        unsafe {
            let _ = ShowWindow(h_studio, windows::Win32::UI::WindowsAndMessaging::SW_RESTORE);
            let _ = SetWindowPos(
                h_studio,
                HWND_TOPMOST,
                x,
                y,
                pw,
                ph,
                windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW
                    | windows::Win32::UI::WindowsAndMessaging::SWP_FRAMECHANGED,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::BringWindowToTop(h_studio);
            let _ = SetForegroundWindow(h_studio);
        }
        // Apply DWM backdrop (Mica / Mica Alt / Acrylic / HyperGlass) AFTER the window is visible,
        // otherwise Windows DWM drops DWMSBT_* when a hidden window is restored.
        let mat = look::apply_window_material(h_studio, &look::now(), studio_is_gpu);
        APP.with(|cell| {
            if let Ok(mut b) = cell.try_borrow_mut() {
                if let Some(a) = b.as_mut() {
                    a.studio_renderer.material_active = mat;
                }
            }
        });
    }
}

fn execute_close_studio() {
    let h_opt = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        let app = borrow.as_mut()?;
        app.studio_visible = false;
        app.studio_recording_hk = None;
        app.studio_active_slider = None;
        let _ = app.cfg.save();
        Some(app.hwnd_studio)
    });
    if let Some(h_studio) = h_opt {
        look::detach_window_material(h_studio);
        unsafe {
            let _ = ShowWindow(h_studio, SW_HIDE);
        }
    }
}

fn execute_set_player_mode(mode: PlayerMode) {
    enum WinAction {
        None,
        Hide(HWND),
        Show(HWND, i32, i32, i32, i32),
    }

    let action = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return WinAction::None;
        };
        let Some(app) = borrow.as_mut() else {
            return WinAction::None;
        };

        if mode == PlayerMode::Hidden {
            if app.player_mode == PlayerMode::Hidden {
                return WinAction::None;
            }
            if app.cfg.anim_profile == AnimationProfile::Off {
                app.player_mode = PlayerMode::Hidden;
                app.player_renderer.open_spring.snap(0.0);
                app.player_renderer.closing_to_hidden = false;
                return WinAction::Hide(app.hwnd_player);
            } else {
                app.player_renderer.trigger_close();
                return WinAction::None;
            }
        }

        app.player_mode = mode;
        app.player_renderer.trigger_open();

        let mon = target_monitor_rect(&app.cfg, app.hwnd_island);
        let scale = dpi_scale(app.hwnd_island);

        if mode == PlayerMode::Fullscreen {
            app.player_opens_from_bottom = true;
            WinAction::Show(
                app.hwnd_player,
                mon.left,
                mon.top,
                mon.right - mon.left,
                mon.bottom - mon.top,
            )
        } else {
            let pw = ((POPUP_WIN_DIP_W as f32) * scale).round() as i32;
            let snap = app.media.snapshot();
            let dyn_h = popup_dip_height(
                &app.cfg,
                snap.session_count,
                snap.app_volume.is_some(),
            );
            let ph = ((dyn_h as f32) * scale).round() as i32;
            let gap = (8.0 * scale).round() as i32;

            let mut work_rc = mon;
            unsafe {
                let hmon = MonitorFromWindow(app.hwnd_island, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    work_rc = mi.rcWork;
                }
            }
            // Reserve at least 54px at bottom if rcWork == rcMonitor (e.g. RustyFiles overlay mode)
            if work_rc.bottom == mon.bottom {
                work_rc.bottom -= (54.0 * scale).round() as i32;
            }
            let margin = (8.0 * scale).round() as i32;

            let (x, y, from_bottom) = match app.cfg.popup_placement {
                PopupPlacement::NearIsland => {
                    let mut ir = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(app.hwnd_island, &mut ir);
                    }
                    let mut x = ir.left + (6.0 * scale).round() as i32;
                    x = x.clamp(mon.left + margin, (mon.right - pw - margin).max(mon.left + margin));
                    let mid_y = (mon.top + mon.bottom) / 2;
                    let fb = ir.top > mid_y;
                    let y = if fb {
                        (ir.top - ph - gap).max(mon.top + margin)
                    } else {
                        (ir.bottom + gap).min(mon.bottom - ph - margin)
                    };
                    (x, y, fb)
                }
                PopupPlacement::BottomLeft => {
                    (work_rc.left + margin, work_rc.bottom - ph - margin, true)
                }
                PopupPlacement::BottomCenter => (
                    work_rc.left + ((work_rc.right - work_rc.left) - pw) / 2,
                    work_rc.bottom - ph - margin,
                    true,
                ),
                PopupPlacement::BottomRight => (
                    work_rc.right - pw - margin,
                    work_rc.bottom - ph - margin,
                    true,
                ),
                PopupPlacement::TopLeft => (work_rc.left + margin, work_rc.top + margin, false),
                PopupPlacement::TopCenter => (
                    work_rc.left + ((work_rc.right - work_rc.left) - pw) / 2,
                    work_rc.top + margin,
                    false,
                ),
                PopupPlacement::TopRight => (
                    work_rc.right - pw - margin,
                    work_rc.top + margin,
                    false,
                ),
            };
            app.player_opens_from_bottom = from_bottom;
            // Add 24 DIP outer breathing room on all sides so spring overshoot never clips!
            let pad_px = (24.0 * scale).round() as i32;
            WinAction::Show(
                app.hwnd_player,
                x - pad_px,
                y - pad_px,
                pw + pad_px * 2,
                ph + pad_px * 2,
            )
        }
    });

    unsafe {
        match action {
            WinAction::None => {}
            WinAction::Hide(h) => {
                let _ = ShowWindow(h, SW_HIDE);
                APP.with(|c| {
                    if let Ok(b) = c.try_borrow() {
                        if let Some(a) = b.as_ref() {
                            if !a.hidden_by_fs {
                                let _ = ShowWindow(a.hwnd_island, SW_SHOWNOACTIVATE);
                            }
                        }
                    }
                });
            }
            WinAction::Show(h, x, y, w, hgt) => {
                let use_blur = APP.with(|c| {
                    c.try_borrow()
                        .ok()
                        .and_then(|b| {
                            b.as_ref().map(|a| {
                                if mode == PlayerMode::Popup {
                                    false
                                } else {
                                    a.cfg.fs_blur
                                }
                            })
                        })
                        .unwrap_or(false)
                });
                apply_popup_blur(h, use_blur, false);
                if mode == PlayerMode::Popup {
                    APP.with(|c| {
                        if let Ok(mut b) = c.try_borrow_mut() {
                            if let Some(app) = b.as_mut() {
                                if app.cfg.popup_blur {
                                    app.player_renderer.capture_backdrop(x, y, w, hgt);
                                }
                            }
                        }
                    });
                }
                let z_order = if mode == PlayerMode::Fullscreen {
                    windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                };
                // Hide mini-player while Fullscreen Player is open so it never floats on top of Fullscreen
                APP.with(|c| {
                    if let Ok(b) = c.try_borrow() {
                        if let Some(a) = b.as_ref() {
                            if mode == PlayerMode::Fullscreen {
                                let _ = ShowWindow(a.hwnd_island, SW_HIDE);
                            } else if !a.hidden_by_fs {
                                let _ = ShowWindow(a.hwnd_island, SW_SHOWNOACTIVATE);
                            }
                        }
                    }
                });
                let _ = SetWindowPos(
                    h,
                    z_order,
                    x,
                    y,
                    w,
                    hgt,
                    windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW,
                );
                let _ = ShowWindow(h, SW_SHOW);
                let _ = SetForegroundWindow(h);
            }
        }
    }
}

fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: GetModuleHandleW(None)
                .ok()
                .and_then(|hm| LoadIconW(hm, PCWSTR(1 as *const u16)).ok())
                .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
                .unwrap_or_default(),
            ..Default::default()
        };
        let tip: Vec<u16> = look::tr(
            "Usagi Island — ЛКМ настройки / ПКМ меню",
            "Usagi Island — Left-click Settings / Right-click Menu",
        )
        .encode_utf16()
        .collect();
        let len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&tip[..len]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn show_update_tray_balloon(hwnd: HWND, version: &str) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        let title: Vec<u16> = format!("Доступно обновление Usagi Island v{}", version)
            .encode_utf16()
            .collect();
        let tlen = title.len().min(nid.szInfoTitle.len() - 1);
        nid.szInfoTitle[..tlen].copy_from_slice(&title[..tlen]);

        let body: Vec<u16> = "Откройте настройки (клик по иконке в трее) для установки обновления."
            .encode_utf16()
            .collect();
        let blen = body.len().min(nid.szInfo.len() - 1);
        nid.szInfo[..blen].copy_from_slice(&body[..blen]);

        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_context_menu(hwnd: HWND, cfg: &AppConfig) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let mons = enumerate_monitors();

        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_OPEN_STUDIO,
            w!("Открыть настройки (Usagi Studio)..."),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_OPEN_FULLSCREEN,
            w!("Полноэкранный плеер"),
        );
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_POPUP, w!("Всплывающий плеер"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        for (i, st) in VisualStyle::ALL.iter().copied().enumerate() {
            let lbl: Vec<u16> = format!("Стиль: {}\0", st.label()).encode_utf16().collect();
            let flags = if cfg.style == st {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(menu, flags, CMD_STYLE_BASE + i, PCWSTR(lbl.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        for i in 0..mons.len().max(1) {
            let label: Vec<u16> = format!("Монитор {}\0", i + 1).encode_utf16().collect();
            let flags =
                if cfg.monitor_index == i + 1 && cfg.position_mode == PositionMode::Anchor {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
            let _ = AppendMenuW(menu, flags, CMD_MON_BASE + i, PCWSTR(label.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        for (i, edge) in AnchorEdge::ALL.iter().copied().enumerate() {
            let lbl: Vec<u16> = format!("Позиция: {}\0", edge.label())
                .encode_utf16()
                .collect();
            let checked = cfg.position_mode == PositionMode::Anchor && cfg.anchor == edge;
            let _ = AppendMenuW(
                menu,
                if checked { MF_STRING | MF_CHECKED } else { MF_STRING },
                CMD_ANCHOR_BASE + i,
                PCWSTR(lbl.as_ptr()),
            );
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_CONFIG, w!("Открыть config.json"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_RELOAD_CONFIG,
            w!("Перезагрузить config.json"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Выход"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        if cmd.0 != 0 {
            handle_menu_cmd(hwnd, cmd.0 as usize);
        }
    }
}

fn open_json_in_editor() {
    let path = AppConfig::config_path();
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNOACTIVATE,
        );
    }
}

fn handle_menu_cmd(hwnd_island: HWND, cmd: usize) {
    match cmd {
        CMD_EXIT => unsafe { PostQuitMessage(0) },
        CMD_OPEN_STUDIO => post_open_studio(hwnd_island),
        CMD_OPEN_POPUP => post_player_mode(hwnd_island, PlayerMode::Popup),
        CMD_OPEN_FULLSCREEN => post_player_mode(hwnd_island, PlayerMode::Fullscreen),
        CMD_OPEN_CONFIG => open_json_in_editor(),
        _ => {
            let mut sync = false;
            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };
                match cmd {
                    CMD_RELOAD_CONFIG => {
                        app.cfg = AppConfig::load();
                        apply_hotkeys(app.hwnd_island, &app.cfg);
                        sync = true;
                    }
                    c if (CMD_STYLE_BASE..CMD_STYLE_BASE + 6).contains(&c) => {
                        let st = VisualStyle::ALL[c - CMD_STYLE_BASE];
                        app.cfg.apply_preset(st);
                        let _ = app.cfg.save();
                        sync = true;
                    }
                    c if (CMD_ANCHOR_BASE..CMD_ANCHOR_BASE + 6).contains(&c) => {
                        app.cfg.position_mode = PositionMode::Anchor;
                        app.cfg.anchor = AnchorEdge::ALL[c - CMD_ANCHOR_BASE];
                        let _ = app.cfg.save();
                        sync = true;
                    }
                    c if (CMD_MON_BASE..CMD_MON_BASE + 16).contains(&c) => {
                        app.cfg.monitor_index = (c - CMD_MON_BASE) + 1;
                        app.cfg.position_mode = PositionMode::Anchor;
                        let _ = app.cfg.save();
                        sync = true;
                    }
                    _ => {}
                }
            });
            if sync {
                post_sync_island(hwnd_island);
            }
        }
    }
}

fn render_tick() {
    let mut hide_player_hwnd: Option<HWND> = None;

    APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return;
        };
        let Some(app) = borrow.as_mut() else { return };

        let dt = app.clock.tick();
        let mut media = app.media.snapshot();
        let bsnap = app.bridge.snapshot_for(&media.source_display_name);
        // Only activate bridge controls when the active SMTC session actually matches the bridge app
        // (prevents showing Like/Shuffle/Repeat on paused YouTube videos!)
        let src_low = media.source_display_name.to_lowercase();
        let b_low = bsnap.app_name.to_lowercase();
        let br_low = bsnap.browser.to_lowercase();
        let browser_match = !br_low.is_empty() && src_low.contains(&br_low);
        let bridge_matches = bsnap.connected
            && media.has_session
            && !b_low.is_empty()
            && (src_low == b_low || browser_match);
        if bridge_matches {
            media.bridge_connected = true;
            media.liked = bsnap.liked;
            media.shuffle_active = bsnap.shuffle;
            media.repeat_mode = bsnap.repeat;
            media.can_shuffle = bsnap.can_shuffle;
            media.can_repeat = bsnap.can_repeat;
            if !bsnap.app_name.is_empty() {
                media.source_display_name = bsnap.app_name.clone();
            }
            if let Some(bv) = bsnap.volume {
                media.app_volume = Some(bv);
            }
            if let Some(ref cb) = bsnap.cover_bytes {
                media.cover_bytes = Some(std::sync::Arc::clone(cb));
                media.cover_version = 1_000_000_000u64.wrapping_add(bsnap.cover_ver);
            } else if bsnap.app_name == "SoundCloud" && bsnap.cover_url.is_empty() {
                media.cover_bytes = None;
                media.cover_version = 1_000_000_000u64.wrapping_add(bsnap.cover_ver);
            }
        }

        // Adaptive FPS throttling to keep live CPU usage ultra-low:
        // - Active UI (Popup / Fullscreen / Settings / Menu / Hover / Drag): full 60 FPS
        // - Background Mini-Bar playing: 30 FPS (every 2nd tick) -> 2x lower CPU!
        // - Idle / Paused with no open windows: ~7 FPS (every 8th tick) -> ~0.0% CPU!
        let active_ui = app.island_mouse_inside
            || app.dragging_island
            || app.last_island_interact.elapsed().as_millis() < 650
            || app.player_mode != PlayerMode::Hidden
            || app.studio_visible
            || app.menu_visible;
        if !active_ui {
            app.idle_skip_counter = app.idle_skip_counter.wrapping_add(1);
            let div = if media.is_playing { 2 } else { 8 };
            if app.idle_skip_counter % div != 0 {
                return;
            }
        } else {
            app.idle_skip_counter = 0;
        }

        // Notify user via Windows tray balloon once when a new update is found
        if !app.update_notified {
            if let updater::UpdateStatus::Available { version, .. } = app.updater.status() {
                app.update_notified = true;
                show_update_tray_balloon(app.hwnd_island, &version);
            }
        }

        let vis_needed = ((app.cfg.taskbar_vis_placement != config::TaskbarVisPlacement::Off)
            || (app.player_mode == PlayerMode::Popup
                && app.cfg.popup_vis_placement != config::PopupVisPlacement::Off)
            || (app.player_mode == PlayerMode::Fullscreen
                && app.cfg.fs_vis_mode != config::VisualizerMode::Off))
            && media.is_playing
            && (!app.hidden_by_fs || app.player_mode == PlayerMode::Fullscreen);
        app.vis
            .set_tuning(app.cfg.vis_smoothing, app.cfg.vis_low_freq, app.cfg.vis_high_freq);
        app.vis
            .set_capture_target(app.cfg.vis_capture_active_only, &media.source_app_id);
        app.vis.set_active(vis_needed);
        let bars = app.vis.snapshot();

        if !app.hidden_by_fs {
            let scale = dpi_scale(app.hwnd_island);
            app.renderer.render(
                app.hwnd_island,
                dt,
                scale,
                &app.cfg,
                &media,
                &bars,
                app.vpn_connected,
                app.island_hover,
                app.island_mouse_inside,
            );
        }

        if app.player_mode != PlayerMode::Hidden {
            let scale = dpi_scale(app.hwnd_player);
            let mut wr = RECT::default();
            unsafe {
                let _ = GetWindowRect(app.hwnd_player, &mut wr);
            }
            let finished_closing = app.player_renderer.render(
                app.hwnd_player,
                dt,
                wr,
                scale,
                app.player_mode,
                app.player_opens_from_bottom,
                &app.cfg,
                &media,
                &bars,
                app.player_hover,
                app.player_scrub_ratio,
            );
            if finished_closing {
                app.player_mode = PlayerMode::Hidden;
                hide_player_hwnd = Some(app.hwnd_player);
                if !app.hidden_by_fs {
                    unsafe {
                        let _ = ShowWindow(app.hwnd_island, SW_SHOWNOACTIVATE);
                    }
                }
            }
        }

        if app.studio_visible {
            let scale = dpi_scale(app.hwnd_studio);
            let mut wr = RECT::default();
            unsafe {
                let _ = GetWindowRect(app.hwnd_studio, &mut wr);
            }
            if app.cached_mon_count == 0 {
                app.cached_mon_count = enumerate_monitors().len().max(1);
            }
            let mon_cnt = app.cached_mon_count;
            app.studio_renderer.render(
                app.hwnd_studio,
                wr,
                scale,
                &app.cfg,
                mon_cnt,
                app.studio_hover,
                app.studio_recording_hk,
                &app.updater.status(),
            );
        }

        if app.menu_visible {
            let scale = dpi_scale(app.hwnd_menu);
            let mut wr = RECT::default();
            unsafe {
                let _ = GetWindowRect(app.hwnd_menu, &mut wr);
            }
            app.menu_renderer.render(
                app.hwnd_menu,
                wr,
                scale,
                &app.cfg,
                app.vpn_connected,
                app.menu_hover,
            );
        }
    });

    if let Some(h) = hide_player_hwnd {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

unsafe extern "system" fn island_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            if FORCE_TOPMOST_FLAG.load(Ordering::Relaxed)
                && !HIDDEN_BY_FS_FLAG.load(Ordering::Relaxed)
                && lparam.0 != 0
            {
                let wp = &mut *(lparam.0 as *mut WINDOWPOS);
                if (wp.flags.0 & SWP_NOZORDER.0) == 0 {
                    let is_d3d_fs = SHQueryUserNotificationState()
                        .map(|st| st == QUNS_RUNNING_D3D_FULL_SCREEN)
                        .unwrap_or(false);
                    if !is_d3d_fs {
                        wp.hwndInsertAfter = HWND_TOPMOST;
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DISPLAYCHANGE => {
            execute_sync_island();
            let cur_mode = APP.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|a| (a.hwnd_island, a.player_mode)))
            });
            if let Some((hi, pm)) = cur_mode {
                if pm != PlayerMode::Hidden {
                    post_player_mode(hi, pm);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SYNC_ISLAND_POS => {
            execute_sync_island();
            LRESULT(0)
        }
        WM_OPEN_STUDIO_ASYNC => {
            execute_open_studio();
            LRESULT(0)
        }
        WM_SET_PLAYER_ASYNC => {
            execute_set_player_mode(wparam_to_mode(wparam));
            LRESULT(0)
        }
        WM_OPEN_MENU_ASYNC => {
            execute_open_menu();
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE => {
            remove_tray_icon(hwnd);
            unregister_all(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_RENDER {
                render_tick();
            } else if wparam.0 == TIMER_TOPMOST {
                enforce_topmost_above_dock_safe();
            } else if wparam.0 == TIMER_SLOW {
                let look_changed = look::poll_changed();
                let mut show_change: Option<bool> = None;
                let mut studio_mat_refresh: Option<(HWND, bool)> = None;
                APP.with(|cell| {
                    let Ok(mut borrow) = cell.try_borrow_mut() else {
                        return;
                    };
                    let Some(app) = borrow.as_mut() else { return };

                    if let Some(ref nl) = look_changed {
                        if nl.from_host {
                            app.cfg.theme = match nl.theme {
                                look::ThemeKind::Light => config::AppTheme::Light,
                                look::ThemeKind::Black => config::AppTheme::Black,
                                look::ThemeKind::Dark => config::AppTheme::Dark,
                            };
                            app.cfg.light_theme = nl.theme.is_light();
                        }
                        if app.studio_visible {
                            studio_mat_refresh =
                                Some((app.hwnd_studio, app.studio_renderer.surface.is_gpu()));
                        }
                    }

                    if app.cfg.enable_vpn {
                        app.vpn_connected = vpn::is_vpn_connected_cached();
                    }
                    if app.cfg.hide_in_fullscreen && app.player_mode != PlayerMode::Fullscreen {
                        let fs_state = SHQueryUserNotificationState()
                            .map(|st| st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_BUSY)
                            .unwrap_or(false);
                        let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
                        let same_mon = !fg.is_invalid()
                            && MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
                                == MonitorFromWindow(app.hwnd_island, MONITOR_DEFAULTTONEAREST);
                        let is_fs = fs_state && same_mon;
                        if is_fs != app.hidden_by_fs {
                            app.hidden_by_fs = is_fs;
                            HIDDEN_BY_FS_FLAG.store(is_fs, Ordering::Relaxed);
                            show_change = Some(!is_fs);
                        }
                    } else if app.hidden_by_fs {
                        app.hidden_by_fs = false;
                        HIDDEN_BY_FS_FLAG.store(false, Ordering::Relaxed);
                        show_change = Some(true);
                    }
                    // Self-heal anchor position if a 4:3 fullscreen game shifted Monitor 2's virtual coordinates
                    if app.cfg.position_mode == PositionMode::Anchor && !app.dragging_island {
                        let (wx, wy, _, _) = compute_island_rect(app.hwnd_island, &app.cfg);
                        let mut cur_rc = RECT::default();
                        if GetWindowRect(app.hwnd_island, &mut cur_rc).is_ok()
                            && ((cur_rc.left - wx).abs() > 2 || (cur_rc.top - wy).abs() > 2)
                        {
                            let _ = PostMessageW(app.hwnd_island, WM_SYNC_ISLAND_POS, WPARAM(0), LPARAM(0));
                        }
                    }
                    if app.player_mode == PlayerMode::Fullscreen {
                        let mon = target_monitor_rect(&app.cfg, app.hwnd_island);
                        let mut prc = RECT::default();
                        if GetWindowRect(app.hwnd_player, &mut prc).is_ok()
                            && ((prc.left - mon.left).abs() > 2
                                || (prc.top - mon.top).abs() > 2
                                || (prc.right - mon.right).abs() > 2
                                || (prc.bottom - mon.bottom).abs() > 2)
                        {
                            post_player_mode(app.hwnd_island, PlayerMode::Fullscreen);
                        }
                    }
                    // Reliable fallback: auto-close Popup if foreground focus moved to another window
                    if app.player_mode == PlayerMode::Popup
                        && app.player_renderer.open_spring.value > 0.65
                    {
                        let suppressed = app
                            .suppress_popup_close_until
                            .map(|t| Instant::now() < t)
                            .unwrap_or(false);
                        if !suppressed {
                            let fg =
                                windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
                            if fg != app.hwnd_player
                                && fg != app.hwnd_island
                                && fg != app.hwnd_studio
                            {
                                post_player_mode(app.hwnd_island, PlayerMode::Hidden);
                            }
                        }
                    }
                    // Only hide the whole island HWND when no media AND VPN button is disabled;
                    // if VPN is enabled, render.rs hides only the media capsule while keeping VPN visible!
                    if app.cfg.hide_when_no_media && !app.cfg.enable_vpn {
                        let no_m = !app.media.snapshot().has_session;
                        if no_m != app.hidden_by_no_media {
                            app.hidden_by_no_media = no_m;
                            show_change = Some(!no_m && !app.hidden_by_fs);
                        }
                    } else if app.hidden_by_no_media {
                        app.hidden_by_no_media = false;
                        show_change = Some(!app.hidden_by_fs);
                    }
                });
                if let Some((h_st, is_gpu)) = studio_mat_refresh {
                    let mat = look::apply_window_material(h_st, &look::now(), is_gpu);
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(a) = b.as_mut() {
                                a.studio_renderer.material_active = mat;
                            }
                        }
                    });
                }
                if let Some(vis) = show_change {
                    let _ = ShowWindow(hwnd, if vis { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let mut next_mode: Option<PlayerMode> = None;
            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };
                match wparam.0 as i32 {
                    HK_ID_PLAY_PAUSE => app.media.send(MediaCommand::TogglePlayPause),
                    HK_ID_NEXT => app.media.send(MediaCommand::Next),
                    HK_ID_PREV => app.media.send(MediaCommand::Previous),
                    HK_ID_FULLSCREEN => {
                        next_mode = Some(if app.player_mode == PlayerMode::Fullscreen {
                            PlayerMode::Hidden
                        } else {
                            PlayerMode::Fullscreen
                        });
                    }
                    HK_ID_LIKE => {
                        let msnap = app.media.snapshot();
                        let snap = app.bridge.snapshot_for(&msnap.source_display_name);
                        let will_like = !snap.liked;
                        app.bridge
                            .send_for(&msnap.source_display_name, bridge::BridgeCommand::ToggleLike);
                        app.renderer.trigger_hud(render::HudKind::Like(will_like));
                        app.renderer.trigger_like_anim(will_like);
                        app.player_renderer.trigger_like_anim(will_like);
                    }
                    HK_ID_SHUFFLE => {
                        let msnap = app.media.snapshot();
                        let snap = app.bridge.snapshot_for(&msnap.source_display_name);
                        if snap.can_shuffle {
                            app.bridge.send_for(
                                &msnap.source_display_name,
                                bridge::BridgeCommand::ToggleShuffle,
                            );
                            app.renderer
                                .trigger_hud(render::HudKind::Shuffle(!snap.shuffle));
                        }
                    }
                    HK_ID_REPEAT => {
                        let msnap = app.media.snapshot();
                        let snap = app.bridge.snapshot_for(&msnap.source_display_name);
                        if snap.can_repeat {
                            app.bridge.send_for(
                                &msnap.source_display_name,
                                bridge::BridgeCommand::ToggleRepeat,
                            );
                            app.renderer
                                .trigger_hud(render::HudKind::Repeat((snap.repeat + 1) % 3));
                        }
                    }
                    HK_ID_VOL_MUTE => {
                        let snap = app.media.snapshot();
                        let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                        let nv = if cur > 0.005 {
                            app.pre_mute_vol = cur;
                            0.0
                        } else if app.pre_mute_vol > 0.005 {
                            app.pre_mute_vol
                        } else {
                            0.5
                        };
                        apply_volume_cmd(app, &snap.source_display_name, nv);
                        app.renderer.trigger_hud(render::HudKind::Volume(nv));
                        app.player_renderer.trigger_vol_hud();
                        if !snap.source_display_name.is_empty() {
                            app.cfg
                                .saved_app_volumes
                                .insert(snap.source_display_name, nv);
                            let _ = app.cfg.save();
                        }
                    }
                    HK_ID_VOL_UP | HK_ID_VOL_DOWN => {
                        let snap = app.media.snapshot();
                        let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                        let delta = if (wparam.0 as i32) == HK_ID_VOL_UP { 0.02 } else { -0.02 };
                        let nv = (cur + delta).clamp(0.0, 1.0);
                        apply_volume_cmd(app, &snap.source_display_name, nv);
                        app.renderer.trigger_hud(render::HudKind::Volume(nv));
                        app.player_renderer.trigger_vol_hud();
                        if !snap.source_display_name.is_empty() {
                            app.cfg
                                .saved_app_volumes
                                .insert(snap.source_display_name, nv);
                            let _ = app.cfg.save();
                        }
                    }
                    _ => {}
                }
            });
            if let Some(m) = next_mode {
                post_player_mode(hwnd, m);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_ptr = APP.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| {
                        let a = b.as_ref()?;
                        if hwnd == a.hwnd_island {
                            Some(a.island_hover != HitZone::None)
                        } else if hwnd == a.hwnd_player {
                            Some(!matches!(
                                a.player_hover,
                                PlayerHit::None | PlayerHit::OutsideCard
                            ))
                        } else if hwnd == a.hwnd_studio {
                            let (hx, hy) = a.studio_hover?;
                            Some(matches!(
                                a.studio_renderer.hit_test(hx, hy),
                                Some(c) if !matches!(c, StudioControl::DragHeader)
                            ))
                        } else if hwnd == a.hwnd_menu {
                            let (hx, hy) = a.menu_hover?;
                            Some(a.menu_renderer.hit_test(hx, hy).is_some())
                        } else {
                            Some(false)
                        }
                    })
                    .unwrap_or(false)
            });
            set_pointer_cursor(is_ptr);
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            let mut drag_to: Option<(i32, i32)> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                if !app.island_mouse_inside {
                    app.island_mouse_inside = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                if app.dragging_island {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let dx = pt.x - app.drag_start_cursor.x;
                    let dy = pt.y - app.drag_start_cursor.y;
                    if dx.abs() > 4 || dy.abs() > 4 {
                        app.drag_moved = true;
                    }
                    if app.drag_moved {
                        drag_to = Some((app.drag_start_win.x + dx, app.drag_start_win.y + dy));
                    }
                } else {
                    app.island_hover = app.renderer.zones.hit_test(x, y);
                }
            });

            if let Some((nx, ny)) = drag_to {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            APP.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(app) = borrow.as_mut() {
                        app.island_mouse_inside = false;
                        app.island_hover = HitZone::None;
                        app.last_island_interact = Instant::now();
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            APP.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(app) = borrow.as_mut() {
                        let hit = app.renderer.zones.hit_test(x, y);
                        app.renderer.trigger_press_bounce(hit);
                        app.dragging_island = app.cfg.position_mode == PositionMode::Free
                            && !app.cfg.lock_free_position;
                        app.drag_moved = false;
                        let _ = GetCursorPos(&mut app.drag_start_cursor);
                        let mut wr = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut wr);
                        app.drag_start_win = POINT {
                            x: wr.left,
                            y: wr.top,
                        };
                    }
                }
            });
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        if hwnd == app.hwnd_studio {
                            let step = -(delta as f32 / 120.0) * 68.0;
                            app.studio_renderer.target_scroll_y = (app.studio_renderer.target_scroll_y + step)
                                .clamp(0.0, app.studio_renderer.max_scroll.max(0.0));
                            app.studio_renderer.open_select = None;
                        } else if hwnd == app.hwnd_player
                            && matches!(
                                app.player_hover,
                                PlayerHit::VolumeIcon | PlayerHit::VolumeBar
                            )
                        {
                            let snap = app.media.snapshot();
                            let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                            let step = if delta > 0 { 0.02 } else { -0.02 };
                            let nv = (cur + step).clamp(0.0, 1.0);
                            apply_volume_cmd(app, &snap.source_display_name, nv);
                            if !snap.source_display_name.is_empty() {
                                app.cfg
                                    .saved_app_volumes
                                    .insert(snap.source_display_name, nv);
                                let _ = app.cfg.save();
                            }
                        } else if hwnd == app.hwnd_island
                            && app.cfg.wheel_switch_track
                            && app.last_wheel_time.elapsed().as_millis() >= 250
                        {
                            app.last_wheel_time = std::time::Instant::now();
                            if delta > 0 {
                                app.media.send(MediaCommand::Previous);
                            } else if delta < 0 {
                                app.media.send(MediaCommand::Next);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            let _ = ReleaseCapture();

            let mut do_open_studio = false;
            let mut next_player: Option<PlayerMode> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                let was_dragged = app.drag_moved;
                app.dragging_island = false;
                app.drag_moved = false;

                if was_dragged && app.cfg.position_mode == PositionMode::Free {
                    let mut wr = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut wr);
                    app.cfg.free_x = wr.left;
                    app.cfg.free_y = wr.top;
                    let _ = app.cfg.save();
                } else if !was_dragged {
                    match app.renderer.zones.hit_test(x, y) {
                        HitZone::Prev => app.media.send(MediaCommand::Previous),
                        HitZone::PlayPause => app.media.send(MediaCommand::TogglePlayPause),
                        HitZone::Next => app.media.send(MediaCommand::Next),
                        HitZone::Settings => do_open_studio = true,
                        HitZone::CoverArt => {
                            if app.cfg.cover_click_play_pause {
                                app.media.send(MediaCommand::TogglePlayPause);
                            } else {
                                let open = app.player_mode != PlayerMode::Hidden
                                    && !app.player_renderer.closing_to_hidden;
                                next_player = Some(if open {
                                    PlayerMode::Hidden
                                } else {
                                    PlayerMode::Popup
                                });
                            }
                        }
                        HitZone::OpenPlayer => {
                            let open = app.player_mode != PlayerMode::Hidden
                                && !app.player_renderer.closing_to_hidden;
                            next_player = Some(if open {
                                PlayerMode::Hidden
                            } else {
                                PlayerMode::Popup
                            });
                        }
                        HitZone::Vpn => {
                            let cfg_clone = app.cfg.clone();
                            std::thread::spawn(move || vpn::toggle_vpn_with_cfg(&cfg_clone));
                        }
                        HitZone::Like => {
                            let msnap = app.media.snapshot();
                            let snap = app.bridge.snapshot_for(&msnap.source_display_name);
                            app.bridge.send_for(
                                &msnap.source_display_name,
                                bridge::BridgeCommand::ToggleLike,
                            );
                            app.renderer.trigger_like_anim(!snap.liked);
                        }
                        HitZone::None => {}
                    }
                }
            });

            if do_open_studio {
                post_open_studio(hwnd);
            }
            if let Some(m) = next_player {
                post_player_mode(hwnd, m);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            post_open_menu(hwnd);
            LRESULT(0)
        }
        WM_TRAY => {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP {
                post_open_menu(hwnd);
            } else if ev == WM_LBUTTONUP {
                post_open_studio(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unregister_all(hwnd);
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn player_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == 0 {
                let other = HWND(lparam.0 as *mut std::ffi::c_void);
                let (island_to_close, reclaim) = APP.with(|cell| {
                    let Ok(borrow) = cell.try_borrow() else {
                        return (None, false);
                    };
                    let Some(app) = borrow.as_ref() else {
                        return (None, false);
                    };
                    let suppressed = app
                        .suppress_popup_close_until
                        .map(|t| Instant::now() < t)
                        .unwrap_or(false);
                    if app.player_mode == PlayerMode::Popup
                        && other != app.hwnd_island
                        && other != app.hwnd_studio
                    {
                        if suppressed {
                            (None, true)
                        } else {
                            (Some(app.hwnd_island), false)
                        }
                    } else {
                        (None, false)
                    }
                });
                if reclaim {
                    let _ = SetForegroundWindow(hwnd);
                } else if let Some(h_isl) = island_to_close {
                    post_player_mode(h_isl, PlayerMode::Hidden);
                }
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_ptr = APP.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| {
                        let a = b.as_ref()?;
                        if hwnd == a.hwnd_island {
                            Some(a.island_hover != HitZone::None)
                        } else if hwnd == a.hwnd_player {
                            Some(!matches!(
                                a.player_hover,
                                PlayerHit::None | PlayerHit::OutsideCard
                            ))
                        } else if hwnd == a.hwnd_studio {
                            let (hx, hy) = a.studio_hover?;
                            Some(matches!(
                                a.studio_renderer.hit_test(hx, hy),
                                Some(c) if !matches!(c, StudioControl::DragHeader)
                            ))
                        } else if hwnd == a.hwnd_menu {
                            let (hx, hy) = a.menu_hover?;
                            Some(a.menu_renderer.hit_test(hx, hy).is_some())
                        } else {
                            Some(false)
                        }
                    })
                    .unwrap_or(false)
            });
            set_pointer_cursor(is_ptr);
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            APP.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(app) = borrow.as_mut() {
                        if app.player_scrubbing {
                            app.player_scrub_ratio =
                                Some(app.player_renderer.zones.seek_ratio_at(x));
                        } else if app.player_vol_dragging {
                            let v = app.player_renderer.zones.volume_ratio_at(x, y);
                            apply_volume_cmd(app, &app.media.snapshot().source_display_name, v);
                        } else {
                            let is_fs = app.player_mode == PlayerMode::Fullscreen;
                            app.player_hover = app.player_renderer.zones.hit_test(x, y, is_fs);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            let mut capture = false;
            APP.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(app) = borrow.as_mut() {
                        let is_fs = app.player_mode == PlayerMode::Fullscreen;
                        let hit = app.player_renderer.zones.hit_test(x, y, is_fs);
                        app.player_renderer.trigger_press(hit);
                        if hit == PlayerHit::SeekBar {
                            app.player_scrubbing = true;
                            app.player_scrub_ratio =
                                Some(app.player_renderer.zones.seek_ratio_at(x));
                            capture = true;
                        } else if hit == PlayerHit::VolumeBar {
                            app.player_vol_dragging = true;
                            let v = app.player_renderer.zones.volume_ratio_at(x, y);
                            apply_volume_cmd(app, &app.media.snapshot().source_display_name, v);
                            capture = true;
                        }
                    }
                }
            });
            if capture {
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        if hwnd == app.hwnd_studio {
                            let step = -(delta as f32 / 120.0) * 68.0;
                            app.studio_renderer.target_scroll_y = (app.studio_renderer.target_scroll_y + step)
                                .clamp(0.0, app.studio_renderer.max_scroll.max(0.0));
                            app.studio_renderer.open_select = None;
                        } else if hwnd == app.hwnd_player
                            && matches!(
                                app.player_hover,
                                PlayerHit::VolumeIcon | PlayerHit::VolumeBar
                            )
                        {
                            let snap = app.media.snapshot();
                            let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                            let step = if delta > 0 { 0.02 } else { -0.02 };
                            let nv = (cur + step).clamp(0.0, 1.0);
                            apply_volume_cmd(app, &snap.source_display_name, nv);
                            if !snap.source_display_name.is_empty() {
                                app.cfg
                                    .saved_app_volumes
                                    .insert(snap.source_display_name, nv);
                                let _ = app.cfg.save();
                            }
                        } else if hwnd == app.hwnd_island
                            && app.cfg.wheel_switch_track
                            && app.last_wheel_time.elapsed().as_millis() >= 250
                        {
                            app.last_wheel_time = std::time::Instant::now();
                            if delta > 0 {
                                app.media.send(MediaCommand::Previous);
                            } else if delta < 0 {
                                app.media.send(MediaCommand::Next);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;

            let mut release = false;
            let mut open_st: Option<HWND> = None;
            let mut next_mode: Option<(HWND, PlayerMode)> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                if app.player_scrubbing {
                    release = true;
                    let r = app
                        .player_scrub_ratio
                        .unwrap_or_else(|| app.player_renderer.zones.seek_ratio_at(x));
                    app.player_scrubbing = false;
                    app.player_scrub_ratio = None;
                    app.media.set_optimistic_position_ratio(r);
                    app.media.send(MediaCommand::SeekRatio(r));
                    return;
                }
                if app.player_vol_dragging {
                    release = true;
                    app.player_vol_dragging = false;
                    let v = app.player_renderer.zones.volume_ratio_at(x, y);
                    let snap = app.media.snapshot();
                    if !snap.source_display_name.is_empty() {
                        app.cfg
                            .saved_app_volumes
                            .insert(snap.source_display_name, v);
                        let _ = app.cfg.save();
                    }
                    return;
                }
                let is_fs = app.player_mode == PlayerMode::Fullscreen;
                match app.player_renderer.zones.hit_test(x, y, is_fs) {
                    PlayerHit::PrevSession => app.media.send(MediaCommand::PrevSession),
                    PlayerHit::NextSession => app.media.send(MediaCommand::NextSession),
                    PlayerHit::VolumeIcon => {
                        let snap = app.media.snapshot();
                        let cur = snap.app_volume.unwrap_or(1.0);
                        let next_v = if cur > 0.01 {
                            app.pre_mute_vol = cur;
                            0.0
                        } else {
                            app.pre_mute_vol.max(0.15)
                        };
                        apply_volume_cmd(app, &app.media.snapshot().source_display_name, next_v);
                        if !snap.source_display_name.is_empty() {
                            app.cfg
                                .saved_app_volumes
                                .insert(snap.source_display_name, next_v);
                            let _ = app.cfg.save();
                        }
                    }
                    PlayerHit::Close | PlayerHit::OutsideCard => {
                        next_mode = Some((app.hwnd_island, PlayerMode::Hidden));
                    }
                    PlayerHit::ToggleFullscreen => {
                        let nm = if is_fs {
                            PlayerMode::Popup
                        } else {
                            PlayerMode::Fullscreen
                        };
                        next_mode = Some((app.hwnd_island, nm));
                    }
                    PlayerHit::OpenSettings => open_st = Some(app.hwnd_island),
                    PlayerHit::Like => {
                        app.suppress_popup_close_until =
                            Some(Instant::now() + Duration::from_millis(800));
                        let msnap = app.media.snapshot();
                        let snap = app.bridge.snapshot_for(&msnap.source_display_name);
                        app.bridge
                            .send_for(&msnap.source_display_name, bridge::BridgeCommand::ToggleLike);
                        app.player_renderer.trigger_like_anim(!snap.liked);
                    }
                    PlayerHit::Shuffle => {
                        app.suppress_popup_close_until =
                            Some(Instant::now() + Duration::from_millis(800));
                        let msnap = app.media.snapshot();
                        if app.bridge.snapshot_for(&msnap.source_display_name).can_shuffle {
                            app.bridge.send_for(
                                &msnap.source_display_name,
                                bridge::BridgeCommand::ToggleShuffle,
                            );
                        }
                    }
                    PlayerHit::Prev => app.media.send(MediaCommand::Previous),
                    PlayerHit::PlayPause => app.media.send(MediaCommand::TogglePlayPause),
                    PlayerHit::Next => app.media.send(MediaCommand::Next),
                    PlayerHit::Repeat => {
                        app.suppress_popup_close_until =
                            Some(Instant::now() + Duration::from_millis(800));
                        let msnap = app.media.snapshot();
                        if app.bridge.snapshot_for(&msnap.source_display_name).can_repeat {
                            app.bridge.send_for(
                                &msnap.source_display_name,
                                bridge::BridgeCommand::ToggleRepeat,
                            );
                        }
                    }
                    _ => {}
                }
            });

            if release {
                let _ = ReleaseCapture();
            }
            if let Some(h_isl) = open_st {
                post_open_studio(h_isl);
            }
            if let Some((h_isl, m)) = next_mode {
                post_player_mode(h_isl, m);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let mut next_mode: Option<(HWND, PlayerMode)> = None;
            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };
                match vk {
                    x if x == VK_ESCAPE.0 as u32 => {
                        next_mode = Some((app.hwnd_island, PlayerMode::Hidden))
                    }
                    0x20 => app.media.send(MediaCommand::TogglePlayPause),
                    0x27 => app.media.send(MediaCommand::Next),
                    0x25 => app.media.send(MediaCommand::Previous),
                    0x46 | 0x7A => {
                        let nm = if app.player_mode == PlayerMode::Fullscreen {
                            PlayerMode::Popup
                        } else {
                            PlayerMode::Fullscreen
                        };
                        next_mode = Some((app.hwnd_island, nm));
                    }
                    _ => {}
                }
            });
            if let Some((h_isl, m)) = next_mode {
                post_player_mode(h_isl, m);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn studio_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CHAR => {
            let ch = wparam.0 as u32;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        if app.studio_renderer.search_focused && app.studio_recording_hk.is_none() {
                            if ch == 8 {
                                // Backspace
                                app.studio_renderer.search_query.pop();
                                app.studio_renderer.scroll_y = 0.0;
app.studio_renderer.target_scroll_y = 0.0;
                            } else if ch == 27 {
                                // Escape
                                app.studio_renderer.search_query.clear();
                                app.studio_renderer.search_focused = false;
                                app.studio_renderer.scroll_y = 0.0;
app.studio_renderer.target_scroll_y = 0.0;
                            } else if ch >= 32 {
                                if let Some(c) = char::from_u32(ch) {
                                    if app.studio_renderer.search_query.chars().count() < 32 {
                                        app.studio_renderer.search_query.push(c);
                                        app.studio_renderer.scroll_y = 0.0;
app.studio_renderer.target_scroll_y = 0.0;
                                    }
                                }
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_ptr = APP.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| {
                        let a = b.as_ref()?;
                        if hwnd == a.hwnd_island {
                            Some(a.island_hover != HitZone::None)
                        } else if hwnd == a.hwnd_player {
                            Some(!matches!(
                                a.player_hover,
                                PlayerHit::None | PlayerHit::OutsideCard
                            ))
                        } else if hwnd == a.hwnd_studio {
                            let (hx, hy) = a.studio_hover?;
                            Some(matches!(
                                a.studio_renderer.hit_test(hx, hy),
                                Some(c) if !matches!(c, StudioControl::DragHeader)
                            ))
                        } else if hwnd == a.hwnd_menu {
                            let (hx, hy) = a.menu_hover?;
                            Some(a.menu_renderer.hit_test(hx, hy).is_some())
                        } else {
                            Some(false)
                        }
                    })
                    .unwrap_or(false)
            });
            set_pointer_cursor(is_ptr);
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;

            let mut move_studio_to: Option<(i32, i32)> = None;
            let mut sync_island: Option<HWND> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };
                app.studio_hover = Some((x, y));

                if app.studio_dragging_win {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    move_studio_to = Some((
                        app.studio_drag_start_win.x + (pt.x - app.studio_drag_start_cursor.x),
                        app.studio_drag_start_win.y + (pt.y - app.studio_drag_start_cursor.y),
                    ));
                } else if let Some((sid, trk)) = app.studio_active_slider {
                    let ratio = (x - trk.left) / (trk.right - trk.left).max(1.0);
                    apply_slider_ratio(&mut app.cfg, sid, ratio);
                    if matches!(sid, SliderId::OffsetX | SliderId::OffsetY) {
                        app.cfg.position_mode = PositionMode::Anchor;
                    }
                    sync_island = Some(app.hwnd_island);
                }
            });

            if let Some((nx, ny)) = move_studio_to {
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
            }
            if let Some(h_isl) = sync_island {
                post_sync_island(h_isl);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            let mut capture = false;
            let mut sync_island: Option<HWND> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                if let Some(ctrl) = app.studio_renderer.hit_test(x, y) {
                    match ctrl {
                        StudioControl::DragHeader => {
                            app.studio_dragging_win = true;
                            let _ = GetCursorPos(&mut app.studio_drag_start_cursor);
                            let mut wr = RECT::default();
                            let _ = GetWindowRect(hwnd, &mut wr);
                            app.studio_drag_start_win = POINT {
                                x: wr.left,
                                y: wr.top,
                            };
                            capture = true;
                        }
                        StudioControl::Slider(sid, trk) => {
                            app.studio_active_slider = Some((sid, trk));
                            let ratio = (x - trk.left) / (trk.right - trk.left).max(1.0);
                            apply_slider_ratio(&mut app.cfg, sid, ratio);
                            if matches!(sid, SliderId::OffsetX | SliderId::OffsetY) {
                                app.cfg.position_mode = PositionMode::Anchor;
                            }
                            sync_island = Some(app.hwnd_island);
                            capture = true;
                        }
                        _ => {}
                    }
                }
            });

            if capture {
                SetCapture(hwnd);
            }
            if let Some(h_isl) = sync_island {
                post_sync_island(h_isl);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        if hwnd == app.hwnd_studio {
                            let step = -(delta as f32 / 120.0) * 68.0;
                            app.studio_renderer.target_scroll_y = (app.studio_renderer.target_scroll_y + step)
                                .clamp(0.0, app.studio_renderer.max_scroll.max(0.0));
                            app.studio_renderer.open_select = None;
                        } else if hwnd == app.hwnd_player
                            && matches!(
                                app.player_hover,
                                PlayerHit::VolumeIcon | PlayerHit::VolumeBar
                            )
                        {
                            let snap = app.media.snapshot();
                            let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                            let step = if delta > 0 { 0.02 } else { -0.02 };
                            let nv = (cur + step).clamp(0.0, 1.0);
                            apply_volume_cmd(app, &snap.source_display_name, nv);
                            if !snap.source_display_name.is_empty() {
                                app.cfg
                                    .saved_app_volumes
                                    .insert(snap.source_display_name, nv);
                                let _ = app.cfg.save();
                            }
                        } else if hwnd == app.hwnd_island
                            && app.cfg.wheel_switch_track
                            && app.last_wheel_time.elapsed().as_millis() >= 250
                        {
                            app.last_wheel_time = std::time::Instant::now();
                            if delta > 0 {
                                app.media.send(MediaCommand::Previous);
                            } else if delta < 0 {
                                app.media.send(MediaCommand::Next);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;

            let mut release = false;
            let mut do_close = false;
            let mut do_open_json = false;
            let mut sync_island: Option<HWND> = None;

            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                if app.studio_dragging_win || app.studio_active_slider.is_some() {
                    release = true;
                    let had_slider = app.studio_active_slider.is_some();
                    app.studio_dragging_win = false;
                    app.studio_active_slider = None;
                    if had_slider {
                        let _ = app.cfg.save();
                    }
                    return;
                }

                let Some(ctrl) = app.studio_renderer.hit_test(x, y) else {
                    app.studio_recording_hk = None;
                    return;
                };
                let is_toggle_sel = matches!(ctrl, StudioControl::ToggleSelect(_));
                if !is_toggle_sel {
                    app.studio_renderer.open_select = None;
                }
                match ctrl {
                    StudioControl::Close => do_close = true,
                    StudioControl::Tab(idx) => {
                        app.studio_renderer.active_tab = idx;
                        app.studio_renderer.scroll_y = 0.0;
app.studio_renderer.target_scroll_y = 0.0;
                        app.studio_recording_hk = None;
                    }
                    StudioControl::Preset(st) => {
                        app.cfg.apply_preset(st);
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::SetCapsuleLayout(lay) => {
                        app.cfg.capsule_layout = lay;
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::SetVpnBadge(b) => {
                        app.cfg.vpn_badge_style = b;
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::ToggleSwapOrder => {
                        app.cfg.swap_order = !app.cfg.swap_order;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetPopupLayout(pl) => {
                        app.cfg.popup_layout = pl;
                        let _ = app.cfg.save();
                    }
                    StudioControl::TogglePopupFluentCard => {
                        app.cfg.popup_fluent_card = !app.cfg.popup_fluent_card;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleShowBorder => {
                        app.cfg.show_border = !app.cfg.show_border;
                        let _ = app.cfg.save();
                    }
                    StudioControl::NudgeOffsetX(delta) => {
                        app.cfg.position_mode = PositionMode::Anchor;
                        app.cfg.offset_x = (app.cfg.offset_x + delta).clamp(0, 600);
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::NudgeOffsetY(delta) => {
                        app.cfg.position_mode = PositionMode::Anchor;
                        app.cfg.offset_y = (app.cfg.offset_y + delta).clamp(0, 200);
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::ToggleHoverControls => {
                        app.cfg.hover_controls = !app.cfg.hover_controls;
                        let _ = app.cfg.save();
                    }
                    StudioControl::Monitor(m) => {
                        app.cfg.monitor_index = m;
                        app.cfg.position_mode = PositionMode::Anchor;
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::SetPosMode(pm) => {
                        if pm == PositionMode::Free && app.cfg.position_mode != PositionMode::Free {
                            let (ix, iy, _, _) = compute_island_rect(app.hwnd_island, &app.cfg);
                            app.cfg.free_x = ix;
                            app.cfg.free_y = iy;
                        }
                        app.cfg.position_mode = pm;
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::ToggleLockFreePos => {
                        app.cfg.lock_free_position = !app.cfg.lock_free_position;
                        let _ = app.cfg.save();
                    }
                    StudioControl::Anchor(edge) => {
                        app.cfg.anchor = edge;
                        app.cfg.position_mode = PositionMode::Anchor;
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::Visualizer(vm) => {
                        app.cfg.visualizer_mode = vm;
                        let _ = app.cfg.save();
                    }
                    StudioControl::VisDir(vd) => {
                        app.cfg.vis_direction = vd;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetVisFreqPreset(p) => {
                        app.cfg.apply_vis_freq_preset(p);
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleVisCaptureActiveOnly => {
                        app.cfg.vis_capture_active_only = !app.cfg.vis_capture_active_only;
                        let _ = app.cfg.save();
                    }
                    StudioControl::TaskbarVis(tp) => {
                        app.cfg.taskbar_vis_placement = tp;
                        let _ = app.cfg.save();
                    }
                    StudioControl::PopupVis(pp) => {
                        app.cfg.popup_vis_placement = pp;
                        let _ = app.cfg.save();
                    }
                    StudioControl::PopupVisMode(vm) => {
                        app.cfg.popup_vis_mode = vm;
                        let _ = app.cfg.save();
                    }
                    StudioControl::PopupVisDir(vd) => {
                        app.cfg.popup_vis_dir = vd;
                        let _ = app.cfg.save();
                    }
                    StudioControl::FsLayout(fl) => {
                        app.cfg.fs_layout = fl;
                        let _ = app.cfg.save();
                    }
                    StudioControl::FsVisMode(vm) => {
                        app.cfg.fs_vis_mode = vm;
                        let _ = app.cfg.save();
                    }
                    StudioControl::FsVis(fv) => {
                        app.cfg.fs_vis_placement = fv;
                        let _ = app.cfg.save();
                    }
                    StudioControl::AnimProfile(ap) => {
                        app.cfg.anim_profile = ap;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleMedia => {
                        if app.cfg.enable_vpn || !app.cfg.enable_media {
                            app.cfg.enable_media = !app.cfg.enable_media;
                            let _ = app.cfg.save();
                            sync_island = Some(app.hwnd_island);
                        }
                    }
                    StudioControl::ToggleProgress => {
                        app.cfg.show_progress_bar = !app.cfg.show_progress_bar;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleProgressGlow => {
                        app.cfg.progress_glow = !app.cfg.progress_glow;
                        let _ = app.cfg.save();
                    }
                    StudioControl::TogglePopupBlur => {
                        app.cfg.popup_blur = !app.cfg.popup_blur;
                        let _ = app.cfg.save();
                        if app.player_mode == PlayerMode::Popup {
                            apply_popup_blur(app.hwnd_player, false, false);
                            if app.cfg.popup_blur {
                                let mut wr = RECT::default();
                                unsafe {
                                    let _ = GetWindowRect(app.hwnd_player, &mut wr);
                                }
                                app.player_renderer.capture_backdrop(
                                    wr.left,
                                    wr.top,
                                    (wr.right - wr.left).max(1),
                                    (wr.bottom - wr.top).max(1),
                                );
                            }
                        }
                    }
                    StudioControl::TogglePopupBorder => {
                        app.cfg.popup_border = !app.cfg.popup_border;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleAutostart => {
                        app.cfg.autostart = !app.cfg.autostart;
                        let _ = app.cfg.save();
                        apply_autostart_registry(app.cfg.autostart);
                    }
                    StudioControl::ToggleGpuAcceleration => {
                        app.cfg.gpu_acceleration = !app.cfg.gpu_acceleration;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetMiniLikePos(p) => {
                        app.cfg.mini_like_pos = p;
                        let _ = app.cfg.save();
                    }
                    StudioControl::OpenExtensionFolder => {
                        let _ = bridge::install_extension_helper();
                        app.studio_renderer.bridge_ext_label =
                            Some("Путь скопирован ✓".to_string());
                    }
                    StudioControl::PatchDesktopShortcuts => {
                        let n = bridge::patch_desktop_shortcuts();
                        app.studio_renderer.bridge_patch_label = Some(if n > 0 {
                            format!("Готово ({}) ✓", n)
                        } else {
                            "Уже готово ✓".to_string()
                        });
                    }
                    StudioControl::TogglePopupVolume => {
                        app.cfg.popup_show_volume = !app.cfg.popup_show_volume;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetPopupVolumeStyle(s) => {
                        app.cfg.popup_volume_style = s;
                        app.cfg.popup_show_volume = s != config::PopupVolumeStyle::Off;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetPopupPlacement(pp) => {
                        app.cfg.popup_placement = pp;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetPopupAnimDir(pd) => {
                        app.cfg.popup_anim_dir = pd;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleCoverClickPause => {
                        app.cfg.cover_click_play_pause = !app.cfg.cover_click_play_pause;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleWheelSwitch => {
                        app.cfg.wheel_switch_track = !app.cfg.wheel_switch_track;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleHideNoMedia => {
                        app.cfg.hide_when_no_media = !app.cfg.hide_when_no_media;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetTheme(t) => {
                        app.cfg.theme = t;
                        app.cfg.light_theme = t == config::AppTheme::Light;
                        look::set_user_theme(t);
                        if app.cfg.window_material != config::AppMaterial::Auto {
                            look::set_user_material(app.cfg.window_material);
                        }
                        let is_gpu = app.studio_renderer.surface.is_gpu();
                        app.studio_renderer.material_active =
                            look::apply_window_material(app.hwnd_studio, &look::now(), is_gpu);
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetMaterial(m) => {
                        app.cfg.window_material = m;
                        look::set_user_material(m);
                        let is_gpu = app.studio_renderer.surface.is_gpu();
                        app.studio_renderer.material_active =
                            look::apply_window_material(app.hwnd_studio, &look::now(), is_gpu);
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleFsVinylRetractOnPause => {
                        app.cfg.fs_vinyl_retract_on_pause = !app.cfg.fs_vinyl_retract_on_pause;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleMiniLikeAlwaysVisible => {
                        app.cfg.mini_like_always_visible = !app.cfg.mini_like_always_visible;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleMiniVisClipCapsule => {
                        app.cfg.mini_vis_clip_capsule = !app.cfg.mini_vis_clip_capsule;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleFsBlur => {
                        app.cfg.fs_blur = !app.cfg.fs_blur;
                        let _ = app.cfg.save();
                        if app.player_mode == PlayerMode::Fullscreen {
                            apply_popup_blur(app.hwnd_player, app.cfg.fs_blur, false);
                        }
                    }
                    StudioControl::ToggleCoverTint => {
                        app.cfg.dynamic_cover_tint = !app.cfg.dynamic_cover_tint;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleMarquee => {
                        app.cfg.marquee_titles = !app.cfg.marquee_titles;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleHoverExpand => {
                        app.cfg.hover_expand = !app.cfg.hover_expand;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleForceTopmost => {
                        app.cfg.force_topmost = !app.cfg.force_topmost;
                        FORCE_TOPMOST_FLAG.store(app.cfg.force_topmost, Ordering::Relaxed);
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleVpn => {
                        if app.cfg.enable_media || !app.cfg.enable_vpn {
                            app.cfg.enable_vpn = !app.cfg.enable_vpn;
                            let _ = app.cfg.save();
                            sync_island = Some(app.hwnd_island);
                        }
                    }
                    StudioControl::ToggleVpnGreenBg => {
                        app.cfg.vpn_green_bg = !app.cfg.vpn_green_bg;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleFsHide => {
                        app.cfg.hide_in_fullscreen = !app.cfg.hide_in_fullscreen;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleHotkeys => {
                        app.cfg.enable_hotkeys = !app.cfg.enable_hotkeys;
                        apply_hotkeys(app.hwnd_island, &app.cfg);
                        let _ = app.cfg.save();
                    }
                    StudioControl::RecordHotkey(slot) => {
                        app.studio_recording_hk = if app.studio_recording_hk == Some(slot) {
                            None
                        } else {
                            Some(slot)
                        };
                    }
                    StudioControl::CheckOrInstallUpdate => {
                        match app.updater.status() {
                            updater::UpdateStatus::Available { download_url, .. } => {
                                let h_main = app.hwnd_island.0 as isize;
                                updater::spawn_install_update(
                                    download_url,
                                    app.updater.clone(),
                                    move || unsafe {
                                        let _ = PostMessageW(
                                            HWND(h_main as *mut std::ffi::c_void),
                                            WM_DESTROY,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    },
                                );
                            }
                            updater::UpdateStatus::Checking
                            | updater::UpdateStatus::Downloading => {}
                            _ => {
                                updater::spawn_check_update(
                                    app.cfg.update_repo.clone(),
                                    app.updater.clone(),
                                );
                            }
                        }
                    }
                    StudioControl::OpenJson => do_open_json = true,
                    StudioControl::FocusSearch => {
                        app.studio_renderer.search_focused = true;
                        app.studio_renderer.open_select = None;
                    }
                    StudioControl::ClearSearch => {
                        app.studio_renderer.search_query.clear();
                        app.studio_renderer.search_focused = false;
                        app.studio_renderer.scroll_y = 0.0;
app.studio_renderer.target_scroll_y = 0.0;
                    }
                    StudioControl::SetProgressBarStyle(s) => {
                        app.cfg.progress_bar_style = s;
                        app.cfg.show_progress_bar = s != config::ProgressBarStyle::Off;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetVinylMode(v) => {
                        app.cfg.vinyl_mode = v;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleMiniVinyl => {
                        app.cfg.mini_vinyl = !app.cfg.mini_vinyl;
                        let _ = app.cfg.save();
                    }
                    StudioControl::TogglePopupVinyl => {
                        app.cfg.popup_vinyl = !app.cfg.popup_vinyl;
                        let _ = app.cfg.save();
                    }
                    StudioControl::TogglePopupProgressGlow => {
                        app.cfg.popup_progress_glow = !app.cfg.popup_progress_glow;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ToggleFsProgressGlow => {
                        app.cfg.fs_progress_glow = !app.cfg.fs_progress_glow;
                        let _ = app.cfg.save();
                    }
                    StudioControl::SetFsCoverStyle(s) => {
                        app.cfg.fs_cover_style = s;
                        let _ = app.cfg.save();
                    }
                    StudioControl::ExportConfig => {
                        use std::os::windows::process::CommandExt;
                        let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'Usagi Island Config (*.json)|*.json'; $d.FileName = 'usagi-island-config.json'; $d.Title = 'Экспорт настроек Usagi Island'; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
                        if let Ok(out) = std::process::Command::new("powershell.exe")
                            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps_cmd])
                            .creation_flags(0x08000000)
                            .output()
                        {
                            let dst = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !dst.is_empty() {
                                if let Ok(json) = serde_json::to_string_pretty(&app.cfg) {
                                    let _ = std::fs::write(dst, json);
                                }
                            }
                        }
                    }
                    StudioControl::ImportConfig => {
                        use std::os::windows::process::CommandExt;
                        let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Usagi Island Config (*.json)|*.json|All files (*.*)|*.*'; $d.Title = 'Импорт настроек Usagi Island'; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
                        if let Ok(out) = std::process::Command::new("powershell.exe")
                            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps_cmd])
                            .creation_flags(0x08000000)
                            .output()
                        {
                            let src = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !src.is_empty() {
                                if let Ok(text) = std::fs::read_to_string(&src) {
                                    if let Ok(new_cfg) = serde_json::from_str::<AppConfig>(&text) {
                                        app.cfg = new_cfg;
                                        let _ = app.cfg.save();
                                        sync_island = Some(app.hwnd_island);
                                        apply_hotkeys(app.hwnd_island, &app.cfg);
                                    }
                                }
                            }
                        }
                    }
                    StudioControl::ToggleSelect(id) => {
                        app.studio_renderer.open_select = if app.studio_renderer.open_select == Some(id) {
                            None
                        } else {
                            Some(id)
                        };
                    }
                    StudioControl::SetVpnSplitMode(sm) => {
                        app.cfg.vpn_split_mode = sm;
                        let _ = app.cfg.save();
                    }
                    StudioControl::PickVpnConf => {
                        use std::os::windows::process::CommandExt;
                        let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'WireGuard Config (*.conf)|*.conf|All files (*.*)|*.*'; $d.Title = 'Выберите .conf файл туннеля'; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
                        if let Ok(out) = std::process::Command::new("powershell.exe")
                            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps_cmd])
                            .creation_flags(0x08000000)
                            .output()
                        {
                            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !picked.is_empty() {
                                app.cfg.vpn_conf_path = picked;
                                let _ = app.cfg.save();
                            }
                        }
                    }
                    StudioControl::RemoveVpnSplitApp(idx) => {
                        if idx < app.cfg.vpn_split_apps.len() {
                            app.cfg.vpn_split_apps.remove(idx);
                            let _ = app.cfg.save();
                        }
                    }
                    StudioControl::AddVpnSplitApp => {
                        use std::os::windows::process::CommandExt;
                        let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Executables (*.exe)|*.exe'; $d.Title = 'Выберите приложение для раздельного туннелирования'; if ($d.ShowDialog() -eq 'OK') { [System.IO.Path]::GetFileName($d.FileName) }";
                        if let Ok(out) = std::process::Command::new("powershell.exe")
                            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps_cmd])
                            .creation_flags(0x08000000)
                            .output()
                        {
                            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !picked.is_empty()
                                && !app
                                    .cfg
                                    .vpn_split_apps
                                    .iter()
                                    .any(|a| a.eq_ignore_ascii_case(&picked))
                            {
                                app.cfg.vpn_split_apps.push(picked);
                                let _ = app.cfg.save();
                            }
                        }
                    }
                    StudioControl::ResetSlider(sid) => {
                        let def = AppConfig::default();
                        match sid {
                            SliderId::Width => app.cfg.width = def.width,
                            SliderId::Height => app.cfg.height = def.height,
                            SliderId::Radius => app.cfg.corner_radius = def.corner_radius,
                            SliderId::Opacity => app.cfg.opacity = def.opacity,
                            SliderId::BorderOpacity => app.cfg.border_opacity = def.border_opacity,
                            SliderId::CoverGlow => app.cfg.cover_glow_strength = def.cover_glow_strength,
                            SliderId::CapsuleGap => app.cfg.capsule_gap = def.capsule_gap,
                            SliderId::OffsetX => app.cfg.offset_x = def.offset_x,
                            SliderId::OffsetY => app.cfg.offset_y = def.offset_y,
                            SliderId::VisSensitivity => app.cfg.vis_sensitivity = def.vis_sensitivity,
                            SliderId::MiniVisGain => app.cfg.mini_vis_gain = def.mini_vis_gain,
                            SliderId::MiniVisBleedY => app.cfg.mini_vis_bleed_y = def.mini_vis_bleed_y,
                            SliderId::PopupVisGain => app.cfg.popup_vis_gain = def.popup_vis_gain,
                            SliderId::FsVisGain => app.cfg.fs_vis_gain = def.fs_vis_gain,
                            SliderId::VisLowFreq => app.cfg.vis_low_freq = def.vis_low_freq,
                            SliderId::VisHighFreq => app.cfg.vis_high_freq = def.vis_high_freq,
                            SliderId::VisSmoothing => app.cfg.vis_smoothing = def.vis_smoothing,
                            SliderId::PopupVisHeight => app.cfg.popup_vis_height = def.popup_vis_height,
                            SliderId::FsVisHeight => app.cfg.fs_vis_height = def.fs_vis_height,
                            SliderId::VisOpacity => app.cfg.vis_opacity = def.vis_opacity,
                            SliderId::AnimSpeed => app.cfg.anim_speed = def.anim_speed,
                            SliderId::AnimBounce => app.cfg.anim_bounce = def.anim_bounce,
                            SliderId::FsCoverSize => app.cfg.fs_cover_size = def.fs_cover_size,
                            SliderId::FsBassPulse => app.cfg.fs_bass_pulse = def.fs_bass_pulse,
                        }
                        let _ = app.cfg.save();
                        sync_island = Some(app.hwnd_island);
                    }
                    StudioControl::ResetHotkey(slot) => {
                        let def = AppConfig::default();
                        match slot {
                            HotkeySlot::PlayPause => app.cfg.hk_play_pause = def.hk_play_pause,
                            HotkeySlot::Next => app.cfg.hk_next = def.hk_next,
                            HotkeySlot::Prev => app.cfg.hk_prev = def.hk_prev,
                            HotkeySlot::Fullscreen => app.cfg.hk_fullscreen = def.hk_fullscreen,
                            HotkeySlot::VolUp => app.cfg.hk_vol_up = def.hk_vol_up,
                            HotkeySlot::VolDown => app.cfg.hk_vol_down = def.hk_vol_down,
                            HotkeySlot::VolMute => app.cfg.hk_vol_mute = def.hk_vol_mute,
                            HotkeySlot::Like => app.cfg.hk_like = def.hk_like,
                            HotkeySlot::Shuffle => app.cfg.hk_shuffle = def.hk_shuffle,
                            HotkeySlot::Repeat => app.cfg.hk_repeat = def.hk_repeat,
                        }
                        apply_hotkeys(app.hwnd_island, &app.cfg);
                        let _ = app.cfg.save();
                    }
                    StudioControl::ResetTab(tab) => {
                        let def = AppConfig::default();
                        match tab {
                            0 => {
                                app.cfg.light_theme = def.light_theme;
                                app.cfg.style = def.style;
                                app.cfg.hover_controls = def.hover_controls;
                                app.cfg.cover_click_play_pause = def.cover_click_play_pause;
                                app.cfg.wheel_switch_track = def.wheel_switch_track;
                                app.cfg.hide_when_no_media = def.hide_when_no_media;
                                app.cfg.dynamic_cover_tint = def.dynamic_cover_tint;
                                app.cfg.show_progress_bar = def.show_progress_bar;
                                app.cfg.progress_glow = def.progress_glow;
                                app.cfg.marquee_titles = def.marquee_titles;
                                app.cfg.show_border = def.show_border;
                                app.cfg.width = def.width;
                                app.cfg.height = def.height;
                                app.cfg.corner_radius = def.corner_radius;
                                app.cfg.opacity = def.opacity;
                                app.cfg.border_opacity = def.border_opacity;
                                app.cfg.cover_glow_strength = def.cover_glow_strength;
                                app.cfg.capsule_gap = def.capsule_gap;
                                sync_island = Some(app.hwnd_island);
                            }
                            1 => {
                                app.cfg.popup_placement = def.popup_placement;
                                app.cfg.popup_anim_dir = def.popup_anim_dir;
                                app.cfg.popup_blur = def.popup_blur;
                                app.cfg.popup_fluent_card = def.popup_fluent_card;
                                app.cfg.popup_border = def.popup_border;
                                app.cfg.popup_show_volume = def.popup_show_volume;
                                app.cfg.popup_vis_placement = def.popup_vis_placement;
                                app.cfg.popup_vis_height = def.popup_vis_height;
                            }
                            2 => {
                                app.cfg.fs_layout = def.fs_layout;
                                app.cfg.fs_vis_mode = def.fs_vis_mode;
                                app.cfg.fs_vis_height = def.fs_vis_height;
                                app.cfg.fs_cover_size = def.fs_cover_size;
                                app.cfg.fs_bass_pulse = def.fs_bass_pulse;
                                app.cfg.fs_blur = def.fs_blur;
                            }
                            3 => {
                                app.cfg.taskbar_vis_placement = def.taskbar_vis_placement;
                                app.cfg.visualizer_mode = def.visualizer_mode;
                                app.cfg.vis_direction = def.vis_direction;
                                app.cfg.vis_sensitivity = def.vis_sensitivity;
                                app.cfg.vis_smoothing = def.vis_smoothing;
                                app.cfg.anim_profile = def.anim_profile;
                                app.cfg.anim_speed = def.anim_speed;
                                app.cfg.anim_bounce = def.anim_bounce;
                                app.cfg.hover_expand = def.hover_expand;
                            }
                            4 => {
                                app.cfg.enable_vpn = def.enable_vpn;
                                app.cfg.capsule_layout = def.capsule_layout;
                                app.cfg.vpn_badge_style = def.vpn_badge_style;
                                app.cfg.vpn_green_bg = def.vpn_green_bg;
                                app.cfg.vpn_split_mode = def.vpn_split_mode;
                                app.cfg.vpn_split_apps = def.vpn_split_apps;
                                sync_island = Some(app.hwnd_island);
                            }
                            5 => {
                                app.cfg.enable_hotkeys = def.enable_hotkeys;
                                app.cfg.hk_play_pause = def.hk_play_pause;
                                app.cfg.hk_next = def.hk_next;
                                app.cfg.hk_prev = def.hk_prev;
                                app.cfg.hk_fullscreen = def.hk_fullscreen;
                                apply_hotkeys(app.hwnd_island, &app.cfg);
                            }
                            _ => {
                                app.cfg.monitor_index = def.monitor_index;
                                app.cfg.position_mode = def.position_mode;
                                app.cfg.anchor = def.anchor;
                                app.cfg.offset_x = def.offset_x;
                                app.cfg.offset_y = def.offset_y;
                                app.cfg.force_topmost = def.force_topmost;
                                app.cfg.hide_in_fullscreen = def.hide_in_fullscreen;
                                sync_island = Some(app.hwnd_island);
                            }
                        }
                        let _ = app.cfg.save();
                    }
                    _ => {}
                }
            });

            if release {
                let _ = ReleaseCapture();
            }
            if do_close {
                execute_close_studio();
            }
            if do_open_json {
                open_json_in_editor();
            }
            if let Some(h_isl) = sync_island {
                post_sync_island(h_isl);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            let mut do_close = false;
            APP.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return;
                };
                let Some(app) = borrow.as_mut() else { return };

                if let Some(slot) = app.studio_recording_hk {
                    if vk == VK_ESCAPE.0 as u32 {
                        app.studio_recording_hk = None;
                        return;
                    }
                    let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                    let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                    let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                    let win = (GetKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0
                        || (GetKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0;

                    if let Some(combo) = format_vk_combo(ctrl, alt, shift, win, vk) {
                        match slot {
                            HotkeySlot::PlayPause => app.cfg.hk_play_pause = combo,
                            HotkeySlot::Next => app.cfg.hk_next = combo,
                            HotkeySlot::Prev => app.cfg.hk_prev = combo,
                            HotkeySlot::Fullscreen => app.cfg.hk_fullscreen = combo,
                            HotkeySlot::VolUp => app.cfg.hk_vol_up = combo,
                            HotkeySlot::VolDown => app.cfg.hk_vol_down = combo,
                            HotkeySlot::VolMute => app.cfg.hk_vol_mute = combo,
                            HotkeySlot::Like => app.cfg.hk_like = combo,
                            HotkeySlot::Shuffle => app.cfg.hk_shuffle = combo,
                            HotkeySlot::Repeat => app.cfg.hk_repeat = combo,
                        }
                        app.studio_recording_hk = None;
                        app.cfg.enable_hotkeys = true;
                        apply_hotkeys(app.hwnd_island, &app.cfg);
                        let _ = app.cfg.save();
                    }
                } else if vk == VK_ESCAPE.0 as u32 {
                    do_close = true;
                }
            });
            if do_close {
                execute_close_studio();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                execute_close_menu();
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_ptr = APP.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| {
                        let a = b.as_ref()?;
                        if hwnd == a.hwnd_island {
                            Some(a.island_hover != HitZone::None)
                        } else if hwnd == a.hwnd_player {
                            Some(!matches!(
                                a.player_hover,
                                PlayerHit::None | PlayerHit::OutsideCard
                            ))
                        } else if hwnd == a.hwnd_studio {
                            let (hx, hy) = a.studio_hover?;
                            Some(matches!(
                                a.studio_renderer.hit_test(hx, hy),
                                Some(c) if !matches!(c, StudioControl::DragHeader)
                            ))
                        } else if hwnd == a.hwnd_menu {
                            let (hx, hy) = a.menu_hover?;
                            Some(a.menu_renderer.hit_test(hx, hy).is_some())
                        } else {
                            Some(false)
                        }
                    })
                    .unwrap_or(false)
            });
            set_pointer_cursor(is_ptr);
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        app.menu_hover = Some((x, y));
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        if hwnd == app.hwnd_studio {
                            let step = -(delta as f32 / 120.0) * 68.0;
                            app.studio_renderer.target_scroll_y = (app.studio_renderer.target_scroll_y + step)
                                .clamp(0.0, app.studio_renderer.max_scroll.max(0.0));
                            app.studio_renderer.open_select = None;
                        } else if hwnd == app.hwnd_player
                            && matches!(
                                app.player_hover,
                                PlayerHit::VolumeIcon | PlayerHit::VolumeBar
                            )
                        {
                            let snap = app.media.snapshot();
                            let cur = current_volume_for(app, &snap.source_display_name, snap.app_volume);
                            let step = if delta > 0 { 0.02 } else { -0.02 };
                            let nv = (cur + step).clamp(0.0, 1.0);
                            apply_volume_cmd(app, &snap.source_display_name, nv);
                            if !snap.source_display_name.is_empty() {
                                app.cfg
                                    .saved_app_volumes
                                    .insert(snap.source_display_name, nv);
                                let _ = app.cfg.save();
                            }
                        } else if hwnd == app.hwnd_island
                            && app.cfg.wheel_switch_track
                            && app.last_wheel_time.elapsed().as_millis() >= 250
                        {
                            app.last_wheel_time = std::time::Instant::now();
                            if delta > 0 {
                                app.media.send(MediaCommand::Previous);
                            } else if delta < 0 {
                                app.media.send(MediaCommand::Next);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / scale;

            let hit_opt = APP.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else {
                    return None;
                };
                let app = b.as_mut()?;
                let act = app.menu_renderer.hit_test(x, y)?;
                let h_isl = app.hwnd_island;
                match act {
                    MenuAction::ToggleHoverControls => {
                        app.cfg.hover_controls = !app.cfg.hover_controls;
                        let _ = app.cfg.save();
                    }
                    MenuAction::ToggleVpn => {
                        let cfg_clone = app.cfg.clone();
                        std::thread::spawn(move || vpn::toggle_vpn_with_cfg(&cfg_clone));
                    }
                    _ => {}
                }
                Some((act, h_isl))
            });

            execute_close_menu();
            if let Some((act, h_isl)) = hit_opt {
                match act {
                    MenuAction::OpenStudio => post_open_studio(h_isl),
                    MenuAction::OpenPopup => post_player_mode(h_isl, PlayerMode::Popup),
                    MenuAction::OpenFullscreen => post_player_mode(h_isl, PlayerMode::Fullscreen),
                    MenuAction::OpenConfig => open_json_in_editor(),
                    MenuAction::Exit => PostQuitMessage(0),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u32 == VK_ESCAPE.0 as u32 {
                execute_close_menu();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let cli = look::parse_cli_args();
    if cli.uninstall {
        // RustyFiles Rule 5 ("Undoes itself"): runs before single-instance check,
        // removes Windows Run entry, reverts any desktop shortcut CDP flags, and closes running instance.
        apply_autostart_registry(false);
        bridge::unpatch_desktop_shortcuts();
        unsafe {
            if let Ok(hwnd) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
                w!("UsagiIslandBarV3"),
                None,
            ) {
                if !hwnd.is_invalid() {
                    let _ = PostMessageW(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
        return;
    }

    look::init(cli);

    unsafe {
        // Prevent launching multiple overlapping instances of Usagi Island.
        // If already running (e.g. user clicked "Open" in RustyFiles), open Settings Studio in the running instance!
        let _single_instance_mutex =
            windows::Win32::System::Threading::CreateMutexW(
                None,
                true,
                w!("Local\\UsagiIsland_SingleInstance_Mutex"),
            );
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            if let Ok(hwnd) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
                w!("UsagiIslandBarV3"),
                None,
            ) {
                if !hwnd.is_invalid() {
                    let _ = PostMessageW(hwnd, WM_OPEN_STUDIO_ASYNC, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let app_icon = LoadIconW(hinst, PCWSTR(1 as *const u16))
            .ok()
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();

        let island_cls = w!("UsagiIslandBarV3");
        let player_cls = w!("UsagiIslandPlayerV3");
        let studio_cls = w!("UsagiIslandStudioV3");
        let menu_cls = w!("UsagiIslandMenuV3");

        for (name, proc) in [
            (
                island_cls,
                island_wnd_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            ),
            (player_cls, player_wnd_proc),
            (studio_cls, studio_wnd_proc),
            (menu_cls, menu_wnd_proc),
        ] {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: hinst.into(),
                hIcon: app_icon,
                hIconSm: app_icon,
                hCursor: cursor,
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }

        let mut cfg = AppConfig::load();
        if cfg.autostart {
            apply_autostart_registry(true);
        }
        let lk_init = look::now();
        if lk_init.from_host {
            cfg.theme = match lk_init.theme {
                look::ThemeKind::Light => config::AppTheme::Light,
                look::ThemeKind::Black => config::AppTheme::Black,
                look::ThemeKind::Dark => config::AppTheme::Dark,
            };
            cfg.light_theme = lk_init.theme.is_light();
        } else {
            look::set_user_theme(cfg.theme);
        }
        if cfg.window_material != config::AppMaterial::Auto {
            look::set_user_material(cfg.window_material);
        }
        FORCE_TOPMOST_FLAG.store(cfg.force_topmost, Ordering::Relaxed);

        let Ok(renderer) = IslandRenderer::new(cfg.gpu_acceleration) else {
            return;
        };
        let Ok(player_renderer) = ExpandedPlayerRenderer::new(cfg.gpu_acceleration) else {
            return;
        };
        let island_comp_style = if renderer.surface.is_gpu() {
            windows::Win32::UI::WindowsAndMessaging::WS_EX_NOREDIRECTIONBITMAP
        } else {
            WS_EX_LAYERED
        };
        let player_comp_style = if player_renderer.surface.is_gpu() {
            windows::Win32::UI::WindowsAndMessaging::WS_EX_NOREDIRECTIONBITMAP
        } else {
            WS_EX_LAYERED
        };

        let Ok(hwnd_island) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | island_comp_style,
            island_cls,
            w!("Usagi Island"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            cfg.total_window_dip_width(),
            cfg.total_window_dip_height(),
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let Ok(hwnd_player) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | player_comp_style,
            player_cls,
            w!("Usagi Immersive Player"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            POPUP_WIN_DIP_W,
            POPUP_WIN_DIP_H,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let Ok(studio_renderer) = SettingsStudioRenderer::new(cfg.gpu_acceleration) else {
            return;
        };
        let studio_comp_style = if studio_renderer.surface.is_gpu() {
            windows::Win32::UI::WindowsAndMessaging::WS_EX_NOREDIRECTIONBITMAP
        } else {
            WS_EX_LAYERED
        };

        let Ok(hwnd_studio) = CreateWindowExW(
            WS_EX_TOPMOST | studio_comp_style,
            studio_cls,
            w!("Usagi Island Studio"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            STUDIO_DIP_W,
            STUDIO_DIP_H,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let Ok(hwnd_menu) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            menu_cls,
            w!("Usagi Island Menu"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            MENU_DIP_W,
            MENU_DIP_H,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let (ix, iy, ipw, iph) = compute_island_rect(hwnd_island, &cfg);
        let _ = SetWindowPos(hwnd_island, HWND_TOPMOST, ix, iy, ipw, iph, SWP_NOACTIVATE);
        apply_hotkeys(hwnd_island, &cfg);
        add_tray_icon(hwnd_island);

        let Ok(menu_renderer) = ContextMenuRenderer::new() else {
            return;
        };

        // Pre-apply saved per-app volumes immediately on startup so playback never blasts at 100%!
        for (app_name, &saved_v) in &cfg.saved_app_volumes {
            let _ = volume::query_or_set_app_volume(app_name, Some(saved_v));
        }

        let media = MediaController::start();
        let bridge = bridge::MediaBridge::start();
        let updater_state = updater::UpdaterState::new();
        if cfg.auto_check_updates && !look::is_managed_by_rustyfiles() {
            let repo_bg = cfg.update_repo.clone();
            let upd_bg = updater_state.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(6));
                updater::spawn_check_update(repo_bg, upd_bg);
            });
        }
        let vis = AudioVisualizer::start();
        let vpn_connected = if cfg.enable_vpn {
            vpn::refresh_vpn_status(&cfg.vpn_conf_path, &cfg.vpn_tunnel_name)
        } else {
            false
        };

        APP.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd_island,
                hwnd_player,
                hwnd_studio,
                hwnd_menu,
                clock: FrameClock::new(),
                cfg,
                media,
                bridge,
                updater: updater_state,
                vis,
                renderer,
                player_renderer,
                studio_renderer,
                menu_renderer,
                vpn_connected,
                island_hover: HitZone::None,
                island_mouse_inside: false,
                dragging_island: false,
                drag_moved: false,
                drag_start_cursor: POINT::default(),
                drag_start_win: POINT::default(),
                hidden_by_fs: false,
                player_mode: PlayerMode::Hidden,
                player_opens_from_bottom: true,
                player_hover: PlayerHit::None,
                player_scrubbing: false,
                player_scrub_ratio: None,
                player_vol_dragging: false,
                last_wheel_time: std::time::Instant::now(),
                suppress_popup_close_until: None,
                hidden_by_no_media: false,
                studio_visible: false,
                studio_hover: None,
                studio_dragging_win: false,
                studio_drag_start_cursor: POINT::default(),
                studio_drag_start_win: POINT::default(),
                studio_active_slider: None,
                studio_recording_hk: None,
                menu_visible: false,
                menu_hover: None,
                update_notified: false,
                restored_vol_apps: std::collections::HashSet::new(),
                idle_skip_counter: 0,
                cached_mon_count: 0,
                last_island_interact: Instant::now(),
                pre_mute_vol: 0.5,
            });
        });

        let _ = ShowWindow(hwnd_island, SW_SHOWNOACTIVATE);
        SetTimer(hwnd_island, TIMER_RENDER, 16, None);
        SetTimer(hwnd_island, TIMER_TOPMOST, 220, None);
        SetTimer(hwnd_island, TIMER_SLOW, 1500, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        CoUninitialize();
    }
}
