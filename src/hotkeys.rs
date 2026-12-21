use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN,
};

use crate::config::AppConfig;

pub const HK_ID_PLAY_PAUSE: i32 = 1;
pub const HK_ID_NEXT: i32 = 2;
pub const HK_ID_PREV: i32 = 3;
pub const HK_ID_FULLSCREEN: i32 = 4;
pub const HK_ID_VOL_UP: i32 = 5;
pub const HK_ID_VOL_DOWN: i32 = 6;
pub const HK_ID_VOL_MUTE: i32 = 7;
pub const HK_ID_LIKE: i32 = 8;
pub const HK_ID_SHUFFLE: i32 = 9;
pub const HK_ID_REPEAT: i32 = 10;

pub fn parse_hotkey(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return None;
    }

    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;

    for raw_part in trimmed.split('+') {
        let p = raw_part.trim().to_ascii_uppercase();
        if p.is_empty() {
            continue;
        }
        match p.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "SUPER" | "META" => mods |= MOD_WIN,
            "SPACE" => vk = Some(0x20),
            "LEFT" => vk = Some(0x25),
            "UP" => vk = Some(0x26),
            "RIGHT" => vk = Some(0x27),
            "DOWN" => vk = Some(0x28),
            "PGUP" | "PAGEUP" => vk = Some(0x21),
            "PGDN" | "PAGEDOWN" => vk = Some(0x22),
            "HOME" => vk = Some(0x24),
            "END" => vk = Some(0x23),
            "INS" | "INSERT" => vk = Some(0x2D),
            "DEL" | "DELETE" => vk = Some(0x2E),
            "ENTER" | "RETURN" => vk = Some(0x0D),
            "TAB" => vk = Some(0x09),
            "MEDIAPLAY" | "PLAYPAUSE" => vk = Some(0xB3),
            "MEDIANEXT" => vk = Some(0xB0),
            "MEDIAPREV" => vk = Some(0xB1),
            "[" | "OEM4" => vk = Some(0xDB),
            "]" | "OEM6" => vk = Some(0xDD),
            ";" => vk = Some(0xBA),
            "'" => vk = Some(0xDE),
            "," => vk = Some(0xBC),
            "." => vk = Some(0xBE),
            "/" => vk = Some(0xBF),
            "-" => vk = Some(0xBD),
            "=" => vk = Some(0xBB),
            s if s.starts_with('F') && s.len() >= 2 && s.len() <= 3 => {
                if let Ok(n) = s[1..].parse::<u32>() {
                    if (1..=24).contains(&n) {
                        vk = Some(0x70 + n - 1);
                    }
                }
            }
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    vk = Some(b as u32);
                }
            }
            _ => {}
        }
    }

    vk.map(|code| (mods, code))
}

pub fn format_vk_combo(ctrl: bool, alt: bool, shift: bool, win: bool, vk: u32) -> Option<String> {
    // Ignore pure modifier presses
    if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return None;
    }

    let key_name = match vk {
        0x20 => "Space".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x0D => "Enter".to_string(),
        0xB3 => "MediaPlay".to_string(),
        0xB0 => "MediaNext".to_string(),
        0xB1 => "MediaPrev".to_string(),
        0xDB => "[".to_string(),
        0xDD => "]".to_string(),
        0xBC => ",".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xBD => "-".to_string(),
        0xBB => "=".to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        _ => return None,
    };

    let mut parts: Vec<String> = Vec::new();
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if win {
        parts.push("Win".to_string());
    }
    parts.push(key_name);
    Some(parts.join("+"))
}

pub fn apply_hotkeys(hwnd: HWND, cfg: &AppConfig) {
    unsafe {
        for id in [
            HK_ID_PLAY_PAUSE,
            HK_ID_NEXT,
            HK_ID_PREV,
            HK_ID_FULLSCREEN,
            HK_ID_VOL_UP,
            HK_ID_VOL_DOWN,
            HK_ID_VOL_MUTE,
            HK_ID_LIKE,
            HK_ID_SHUFFLE,
            HK_ID_REPEAT,
        ] {
            let _ = UnregisterHotKey(hwnd, id);
        }
        if !cfg.enable_hotkeys {
            return;
        }
        let bindings = [
            (HK_ID_PLAY_PAUSE, &cfg.hk_play_pause),
            (HK_ID_NEXT, &cfg.hk_next),
            (HK_ID_PREV, &cfg.hk_prev),
            (HK_ID_FULLSCREEN, &cfg.hk_fullscreen),
            (HK_ID_VOL_UP, &cfg.hk_vol_up),
            (HK_ID_VOL_DOWN, &cfg.hk_vol_down),
            (HK_ID_VOL_MUTE, &cfg.hk_vol_mute),
            (HK_ID_LIKE, &cfg.hk_like),
            (HK_ID_SHUFFLE, &cfg.hk_shuffle),
            (HK_ID_REPEAT, &cfg.hk_repeat),
        ];
        for (id, spec) in bindings {
            if let Some((mods, vk)) = parse_hotkey(spec) {
                let _ = RegisterHotKey(hwnd, id, mods, vk);
            }
        }
    }
}

pub fn unregister_all(hwnd: HWND) {
    unsafe {
        for id in [
            HK_ID_PLAY_PAUSE,
            HK_ID_NEXT,
            HK_ID_PREV,
            HK_ID_FULLSCREEN,
            HK_ID_VOL_UP,
            HK_ID_VOL_DOWN,
            HK_ID_VOL_MUTE,
            HK_ID_LIKE,
            HK_ID_SHUFFLE,
            HK_ID_REPEAT,
        ] {
            let _ = UnregisterHotKey(hwnd, id);
        }
    }
}
