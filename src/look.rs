//! Integration with RustyFiles Add-ons Store (`look.json` live sync, CLI `--theme` / `--lang` / `--uninstall`,
//! bilingual RU/EN localization with English fallback, and HyperGlass / Mica / Acrylic window material).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use rf_glass::{GlassOptions, GlassState, LookParams};
use serde::Deserialize;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMSBT_MAINWINDOW,
    DWMSBT_NONE, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWCP_ROUND,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Controls::MARGINS;

use crate::render::color;

static IS_EN: AtomicBool = AtomicBool::new(false);
static MANAGED_BY_RUSTYFILES: AtomicBool = AtomicBool::new(false);

/// Bilingual string helper: returns `ru` when Russian UI is active, or `en` (English fallback per RustyFiles Rule 6).
#[inline]
pub fn tr<'a>(ru: &'a str, en: &'a str) -> &'a str {
    if IS_EN.load(Ordering::Relaxed) {
        en
    } else {
        ru
    }
}

#[inline]
pub fn is_english() -> bool {
    IS_EN.load(Ordering::Relaxed)
}

#[inline]
pub fn is_managed_by_rustyfiles() -> bool {
    MANAGED_BY_RUSTYFILES.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub rgb: u32,
    pub alpha: f32,
}

impl Ink {
    pub const fn new(rgb: u32, alpha: f32) -> Self {
        Self { rgb, alpha }
    }

    pub fn d2d(self) -> D2D1_COLOR_F {
        color(
            ((self.rgb >> 16) & 0xFF) as f32 / 255.0,
            ((self.rgb >> 8) & 0xFF) as f32 / 255.0,
            (self.rgb & 0xFF) as f32 / 255.0,
            self.alpha,
        )
    }

    pub fn d2d_with_alpha(self, alpha_mul: f32) -> D2D1_COLOR_F {
        color(
            ((self.rgb >> 16) & 0xFF) as f32 / 255.0,
            ((self.rgb >> 8) & 0xFF) as f32 / 255.0,
            (self.rgb & 0xFF) as f32 / 255.0,
            (self.alpha * alpha_mul).clamp(0.0, 1.0),
        )
    }

    pub fn rgb_f32(self) -> [f32; 3] {
        [
            ((self.rgb >> 16) & 0xFF) as f32 / 255.0,
            ((self.rgb >> 8) & 0xFF) as f32 / 255.0,
            (self.rgb & 0xFF) as f32 / 255.0,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Solid,
    Mica,
    MicaAlt,
    Acrylic,
    Glass,
}

impl Material {
    pub fn named(s: &str) -> Self {
        match s {
            "mica" => Material::Mica,
            "mica_alt" => Material::MicaAlt,
            "acrylic" => Material::Acrylic,
            "glass" => Material::Glass,
            _ => Material::Solid,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Light,
    Dark,
    Black,
}

impl ThemeKind {
    pub fn named(s: &str) -> Self {
        match s {
            "light" => ThemeKind::Light,
            "black" => ThemeKind::Black,
            _ => ThemeKind::Dark,
        }
    }

    pub fn is_light(self) -> bool {
        self == ThemeKind::Light
    }

    pub fn is_black(self) -> bool {
        self == ThemeKind::Black
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// True when loaded from RustyFiles' `look.json` or CLI `--theme`/`--lang`.
    pub from_host: bool,
    pub theme: ThemeKind,
    pub material: Material,
    pub glass: LookParams,
    pub surface_wash: f32,
    pub window: Ink,
    pub sidebar: Ink,
    pub content: Ink,
    pub card: Ink,
    pub text: Ink,
    pub text_secondary: Ink,
    pub text_tertiary: Ink,
    pub border: Ink,
    pub divider: Ink,
    pub hover: Ink,
    pub pressed: Ink,
    pub selection: Ink,
    pub danger: Ink,
    pub accent: Ink,
    pub font: String,
    pub text_percent: i32,
    pub language: Option<String>,
}

impl Look {
    pub fn defaults_for(theme: ThemeKind, accent_rgb: u32) -> Self {
        let ink = |rgb: u32, a_u8: u8| Ink::new(rgb, a_u8 as f32 / 255.0);
        match theme {
            ThemeKind::Light => Self {
                from_host: false,
                theme,
                material: Material::Solid,
                glass: LookParams::DEFAULT,
                surface_wash: 0.24,
                window: ink(0xF3F3F5, 0xFF),
                sidebar: ink(0xEAEAEF, 0xFF),
                content: ink(0xF7F7F9, 0xE8),
                card: ink(0xFFFFFF, 0xFD),
                text: ink(0x17171C, 0xF5),
                text_secondary: ink(0x5C6170, 0xEB),
                text_tertiary: ink(0x7A8090, 0xC8),
                border: ink(0x000000, 0x16),
                divider: ink(0x000000, 0x12),
                hover: ink(0x000000, 0x0C),
                pressed: ink(0x000000, 0x16),
                selection: ink(0xFFFFFF, 0xF5),
                danger: ink(0xE63D4D, 0xF5),
                accent: Ink::new(accent_rgb, 1.0),
                font: "Segoe UI Variable Display".into(),
                text_percent: 100,
                language: None,
            },
            ThemeKind::Black => Self {
                from_host: false,
                theme,
                material: Material::Solid,
                glass: LookParams::DEFAULT,
                surface_wash: 1.0,
                window: ink(0x000000, 0xFF),
                sidebar: ink(0x050505, 0xFF),
                content: ink(0x000000, 0xFF),
                card: ink(0x121212, 0xFF),
                text: ink(0xFFFFFF, 0xF5),
                text_secondary: ink(0xA4ABB8, 0xE0),
                text_tertiary: ink(0x7E8594, 0xB8),
                border: ink(0xFFFFFF, 0x16),
                divider: ink(0xFFFFFF, 0x12),
                hover: ink(0xFFFFFF, 0x10),
                pressed: ink(0xFFFFFF, 0x1A),
                selection: ink(0xFFFFFF, 0x16),
                danger: ink(0xFF7A88, 0xF5),
                accent: Ink::new(accent_rgb, 1.0),
                font: "Segoe UI Variable Display".into(),
                text_percent: 100,
                language: None,
            },
            ThemeKind::Dark => Self {
                from_host: false,
                theme,
                material: Material::Solid,
                glass: LookParams::DEFAULT,
                surface_wash: 0.22,
                window: ink(0x282828, 0xFF),
                sidebar: ink(0x202020, 0xFF),
                content: ink(0x282828, 0xE6),
                card: ink(0x333333, 0xFC),
                text: ink(0xFAFCFF, 0xF8),
                text_secondary: ink(0xA3ABB8, 0xE0),
                text_tertiary: ink(0x828996, 0xB8),
                border: ink(0xFFFFFF, 0x14),
                divider: ink(0xFFFFFF, 0x10),
                hover: ink(0xFFFFFF, 0x0F),
                pressed: ink(0xFFFFFF, 0x19),
                selection: ink(0xFFFFFF, 0x14),
                danger: ink(0xFF7A88, 0xF5),
                accent: Ink::new(accent_rgb, 1.0),
                font: "Segoe UI Variable Display".into(),
                text_percent: 100,
                language: None,
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CliArgs {
    pub uninstall: bool,
    pub theme: Option<String>,
    pub lang: Option<String>,
}

/// Parses `--uninstall`, `--theme <system|light|dark|black>`, `--lang <code>` and quietly ignores unknown flags.
pub fn parse_cli_args() -> CliArgs {
    let mut out = CliArgs::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--uninstall" {
            out.uninstall = true;
        } else if a == "--theme" {
            if let Some(v) = args.next() {
                out.theme = Some(v.to_lowercase());
            }
        } else if let Some(v) = a.strip_prefix("--theme=") {
            out.theme = Some(v.to_lowercase());
        } else if a == "--lang" {
            if let Some(v) = args.next() {
                out.lang = Some(v.to_lowercase());
            }
        } else if let Some(v) = a.strip_prefix("--lang=") {
            out.lang = Some(v.to_lowercase());
        }
    }
    out
}

thread_local! {
    static CLI: RefCell<CliArgs> = RefCell::new(CliArgs::default());
    static NOW: RefCell<Rc<Look>> = RefCell::new(Rc::new(Look::defaults_for(ThemeKind::Dark, 0xEB5C5C)));
    static SEEN: RefCell<Option<(SystemTime, u64)>> = const { RefCell::new(None) };
}

pub fn look_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RUSTYFILES_LOOK") {
        let pb = PathBuf::from(p);
        if !pb.as_os_str().is_empty() {
            return Some(pb);
        }
    }
    let exe = std::env::current_exe().ok()?;
    // `<addons_dir>\<id>\<version>\<id>.exe` -> `<addons_dir>\look.json` is 2 levels above `<exe_dir>`
    let addon_root = exe.parent()?.parent()?.parent()?;
    let candidate = addon_root.join("look.json");
    Some(candidate)
}

pub fn detect_managed_by_rustyfiles() -> bool {
    if std::env::var_os("RUSTYFILES_LOOK").is_some() {
        return true;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(ver_dir) = exe.parent() {
            if let Some(id_dir) = ver_dir.parent() {
                if id_dir.join("installed.json").exists() {
                    return true;
                }
                if let Some(addons_dir) = id_dir.parent() {
                    if addons_dir.join("look.json").exists() {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn init(cli: CliArgs) {
    MANAGED_BY_RUSTYFILES.store(detect_managed_by_rustyfiles(), Ordering::Relaxed);
    CLI.with(|c| *c.borrow_mut() = cli);
    let initial = read_current_look();
    apply_language(&initial);
    NOW.with(|n| *n.borrow_mut() = Rc::new(initial));
}

pub fn now() -> Rc<Look> {
    NOW.with(|n| n.borrow().clone())
}

/// Applies a user-selected theme from Usagi Studio Settings, overriding any CLI `--theme` flag.
pub fn set_user_theme(theme: crate::config::AppTheme) {
    let tk = match theme {
        crate::config::AppTheme::Light => ThemeKind::Light,
        crate::config::AppTheme::Black => ThemeKind::Black,
        crate::config::AppTheme::Dark => ThemeKind::Dark,
    };
    NOW.with(|n| {
        let cur = n.borrow().clone();
        let mut next = Look::defaults_for(tk, cur.accent.rgb);
        next.from_host = cur.from_host && cur.material != Material::Solid;
        next.font = cur.font.clone();
        next.text_percent = cur.text_percent;
        next.language = cur.language.clone();
        if tk != ThemeKind::Black {
            next.material = cur.material;
            next.glass = cur.glass;
            next.surface_wash = cur.surface_wash;
        }
        *n.borrow_mut() = Rc::new(next);
    });
}

/// Applies a user-selected material override from Usagi Studio Settings (`Auto` restores host `look.json`).
pub fn set_user_material(mat: crate::config::AppMaterial) {
    if mat == crate::config::AppMaterial::Auto {
        let next = read_current_look();
        NOW.with(|n| *n.borrow_mut() = Rc::new(next));
        return;
    }
    let m = match mat {
        crate::config::AppMaterial::Mica => Material::Mica,
        crate::config::AppMaterial::MicaAlt => Material::MicaAlt,
        crate::config::AppMaterial::Acrylic => Material::Acrylic,
        crate::config::AppMaterial::Solid => Material::Solid,
        crate::config::AppMaterial::Glass => Material::Glass,
        crate::config::AppMaterial::Auto => Material::Solid,
    };
    NOW.with(|n| {
        let mut next: Look = (**n.borrow()).clone();
        next.from_host = m != Material::Solid || next.from_host;
        next.material = if next.theme == ThemeKind::Black {
            Material::Solid
        } else {
            m
        };
        if next.material == Material::Glass {
            next.surface_wash = glass_wash(!next.theme.is_light(), 50.0);
            rf_glass::set_look(next.glass);
        }
        *n.borrow_mut() = Rc::new(next);
    });
}

/// Polls `look.json` metadata every 1–1.5s; returns `Some(new_look)` if anything changed.
pub fn poll_changed() -> Option<Rc<Look>> {
    let p = look_path();
    let stamp = p
        .as_ref()
        .and_then(|path| std::fs::metadata(path).ok())
        .and_then(|m| Some((m.modified().ok()?, m.len())));
    let prev = SEEN.with(|s| *s.borrow());
    if stamp == prev && stamp.is_some() {
        return None;
    }
    SEEN.with(|s| *s.borrow_mut() = stamp);
    let next = read_current_look();
    let cur = now();
    if next != *cur {
        apply_language(&next);
        let rc = Rc::new(next);
        NOW.with(|n| *n.borrow_mut() = rc.clone());
        Some(rc)
    } else {
        None
    }
}

fn system_is_russian() -> bool {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    // Primary language ID 0x19 == LANG_RUSSIAN; 0x23 == Belarusian; 0x22 == Ukrainian (keep Russian for 0x19)
    (lang_id & 0x3FF) == 0x19
}

fn apply_language(look: &Look) {
    let cli_lang = CLI.with(|c| c.borrow().lang.clone());
    let code = look.language.as_deref().or(cli_lang.as_deref());
    let use_en = match code {
        Some(l) => !l.trim().to_lowercase().starts_with("ru"),
        None => !system_is_russian(),
    };
    IS_EN.store(use_en, Ordering::Relaxed);
}

#[derive(Deserialize)]
struct LookFile {
    version: u32,
    #[serde(default)]
    theme: String,
    language: Option<String>,
    accent: Option<String>,
    font: Option<String>,
    text_percent: Option<i32>,
    #[serde(default)]
    material: String,
    glass: Option<GlassJson>,
    #[serde(default)]
    colors: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct GlassJson {
    frost: Option<f32>,
    tint: Option<f32>,
    refraction: Option<f32>,
    saturation: Option<f32>,
    surface: Option<f32>,
}

impl GlassJson {
    fn to_params(&self) -> LookParams {
        let d = LookParams::DEFAULT;
        LookParams {
            frost: self.frost.unwrap_or(d.frost),
            tint: self.tint.unwrap_or(d.tint),
            refraction: self.refraction.unwrap_or(d.refraction),
            saturation: self.saturation.unwrap_or(d.saturation),
        }
        .clamped()
    }
}

fn glass_wash(dark: bool, surface: f32) -> f32 {
    let (half, full) = if dark { (0.18, 0.42) } else { (0.20, 0.34) };
    let v = surface.clamp(0.0, 100.0) / 50.0;
    if v <= 1.0 {
        half * v
    } else {
        half + (full - half) * (v - 1.0)
    }
}

pub fn parse_hex_color(s: &str) -> Option<Ink> {
    let h = s
        .trim()
        .strip_prefix('#')
        .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(Ink::new(v, 1.0)),
        8 => Some(Ink::new(v >> 8, (v & 0xFF) as f32 / 255.0)),
        _ => None,
    }
}

fn parse_look_bytes(b: &[u8]) -> Option<Look> {
    // Strip UTF-8 BOM if present (e.g. PowerShell 5.1 Set-Content -Encoding UTF8)
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    let f: LookFile = serde_json::from_slice(b)
        .ok()
        .filter(|f: &LookFile| f.version == 1)?;
    let theme = ThemeKind::named(&f.theme);
    let accent_rgb = f
        .accent
        .as_deref()
        .and_then(parse_hex_color)
        .map_or_else(windows_accent_rgb, |i| i.rgb);
    let mut l = Look::defaults_for(theme, accent_rgb);
    l.from_host = true;

    let get = |name: &str| {
        f.colors
            .get(name)
            .and_then(|v| v.as_str())
            .and_then(parse_hex_color)
    };
    if let Some(c) = get("window") {
        l.window = c;
    }
    if let Some(c) = get("sidebar") {
        l.sidebar = c;
    }
    if let Some(c) = get("content") {
        l.content = c;
    }
    if let Some(c) = get("card") {
        l.card = c;
    }
    if let Some(c) = get("text") {
        l.text = c;
    }
    if let Some(c) = get("text_secondary") {
        l.text_secondary = c;
    }
    if let Some(c) = get("text_tertiary") {
        l.text_tertiary = c;
    }
    if let Some(c) = get("border") {
        l.border = c;
    }
    if let Some(c) = get("divider") {
        l.divider = c;
    }
    if let Some(c) = get("hover") {
        l.hover = c;
    }
    if let Some(c) = get("pressed") {
        l.pressed = c;
    }
    if let Some(c) = get("selection") {
        l.selection = c;
    }
    if let Some(c) = get("danger") {
        l.danger = c;
    }
    if let Some(c) = get("accent") {
        l.accent = c;
    }

    l.material = if theme == ThemeKind::Black {
        Material::Solid
    } else {
        Material::named(&f.material)
    };
    if l.material == Material::Glass {
        if let Some(g) = f.glass {
            l.glass = g.to_params();
            l.surface_wash = glass_wash(!theme.is_light(), g.surface.unwrap_or(50.0));
        } else {
            l.surface_wash = glass_wash(!theme.is_light(), 50.0);
        }
        rf_glass::set_look(l.glass);
    }
    if let Some(font) = f.font.filter(|s| !s.trim().is_empty()) {
        l.font = font;
    }
    l.text_percent = f.text_percent.unwrap_or(100).clamp(80, 135);
    l.language = f.language.filter(|s| !s.trim().is_empty());
    Some(l)
}

fn read_current_look() -> Look {
    if let Some(p) = look_path() {
        if let Ok(bytes) = std::fs::read(&p) {
            if let Ok(meta) = std::fs::metadata(&p) {
                if let Ok(m) = meta.modified() {
                    SEEN.with(|s| *s.borrow_mut() = Some((m, meta.len())));
                }
            }
            if let Some(parsed) = parse_look_bytes(&bytes) {
                return parsed;
            }
        }
    }

    let cli = CLI.with(|c| c.borrow().clone());
    let theme = match cli.theme.as_deref() {
        Some("light") => ThemeKind::Light,
        Some("black") => ThemeKind::Black,
        Some("dark") => ThemeKind::Dark,
        Some("system") => {
            if windows_uses_light_theme() {
                ThemeKind::Light
            } else {
                ThemeKind::Dark
            }
        }
        _ => ThemeKind::Dark,
    };
    let has_cli = cli.theme.is_some() || cli.lang.is_some();
    let accent = if has_cli {
        windows_accent_rgb()
    } else {
        0xEB5C5C
    };
    let mut l = Look::defaults_for(theme, accent);
    l.from_host = cli.theme.is_some();
    l.language = cli.lang;
    l
}

fn windows_uses_light_theme() -> bool {
    reg_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
    ) == Some(1)
}

fn windows_accent_rgb() -> u32 {
    reg_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map_or(0xEB5C5C, |v| {
        ((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF)
    })
}

fn reg_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut len) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut _ as *mut _),
            Some(&mut len),
        )
    };
    r.is_ok().then_some(v)
}

/// Applies RustyFiles' window material (`glass` via `rf-glass` HyperGlass, or `mica`, `mica_alt`, `acrylic`, `solid`)
/// to a DirectComposition-backed popup window (`WS_EX_NOREDIRECTIONBITMAP`), returning whether a translucent
/// backdrop is active behind the window (so our D2D background wash uses translucent alpha instead of opaque fill!).
pub fn apply_window_material(hwnd: HWND, look: &Look, is_gpu_window: bool) -> bool {
    let id = hwnd.0 as isize;
    if !look.from_host || look.theme == ThemeKind::Black {
        detach_window_material(hwnd);
        return false;
    }

    let dark = !look.theme.is_light();
    let dark_val: u32 = if dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            4,
        );
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const _ as *const _,
            4,
        );
    }

    let mut mat = look.material;
    if mat == Material::Glass && is_gpu_window {
        rf_glass::set_look(look.glass);
        let opts = GlassOptions {
            dark,
            radius_px: None,
            cut_corners: false,
            shape: None,
            shadow: None,
            notch_ear: None,
        };
        if rf_glass::attach_with(id, opts)
            && !matches!(rf_glass::state(id), GlassState::Failed(_))
        {
            clear_dwm_backdrop(hwnd);
            rf_glass::shown(id);
            return true;
        }
        // Per RustyFiles docs/addons.md: "When the glass cannot start, fall back to Acrylic, as rustyfiles does."
        mat = Material::Acrylic;
    } else {
        rf_glass::detach(id);
        rf_glass::lift_leftover_exclusion(id);
    }

    let sbt = match mat {
        Material::Mica => Some(DWMSBT_MAINWINDOW),
        Material::MicaAlt => Some(DWMSBT_TABBEDWINDOW),
        Material::Acrylic | Material::Glass => Some(DWMSBT_TRANSIENTWINDOW),
        Material::Solid => None,
    };

    if let Some(backdrop_type) = sbt {
        unsafe {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            if DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop_type as *const _ as *const _,
                4,
            )
            .is_ok()
            {
                return true;
            }
        }
    }

    clear_dwm_backdrop(hwnd);
    false
}

fn clear_dwm_backdrop(hwnd: HWND) {
    unsafe {
        let none = DWMSBT_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &none as *const _ as *const _,
            4,
        );
    }
}

pub fn detach_window_material(hwnd: HWND) {
    let id = hwnd.0 as isize;
    rf_glass::detach(id);
    rf_glass::lift_leftover_exclusion(id);
    clear_dwm_backdrop(hwnd);
}
