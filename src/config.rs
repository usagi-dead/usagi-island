use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::look::tr;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
    Black,
}

impl AppTheme {
    pub const ALL: [AppTheme; 3] = [AppTheme::Dark, AppTheme::Light, AppTheme::Black];

    pub fn label(self) -> &'static str {
        match self {
            AppTheme::Dark => tr("Тёмная", "Dark"),
            AppTheme::Light => tr("Светлая", "Light"),
            AppTheme::Black => tr("Чёрная (OLED)", "Black (OLED)"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppMaterial {
    #[default]
    Auto,
    Mica,
    MicaAlt,
    Acrylic,
    Solid,
    Glass,
}

impl AppMaterial {
    pub const ALL: [AppMaterial; 6] = [
        AppMaterial::Auto,
        AppMaterial::Mica,
        AppMaterial::MicaAlt,
        AppMaterial::Acrylic,
        AppMaterial::Solid,
        AppMaterial::Glass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AppMaterial::Auto => tr("Авто (RustyFiles)", "Auto (RustyFiles)"),
            AppMaterial::Mica => "Mica",
            AppMaterial::MicaAlt => "Mica Alt",
            AppMaterial::Acrylic => "Acrylic",
            AppMaterial::Solid => tr("Сплошной", "Solid"),
            AppMaterial::Glass => "HyperGlass (GPU only)",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PositionMode {
    Anchor,
    Free,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnchorEdge {
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    TopCenter,
    TopRight,
}

impl AnchorEdge {
    pub const ALL: [AnchorEdge; 6] = [
        AnchorEdge::BottomLeft,
        AnchorEdge::BottomCenter,
        AnchorEdge::BottomRight,
        AnchorEdge::TopLeft,
        AnchorEdge::TopCenter,
        AnchorEdge::TopRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AnchorEdge::BottomLeft => tr("Снизу слева", "Bottom left"),
            AnchorEdge::BottomCenter => tr("Снизу центр", "Bottom center"),
            AnchorEdge::BottomRight => tr("Снизу справа", "Bottom right"),
            AnchorEdge::TopLeft => tr("Сверху слева", "Top left"),
            AnchorEdge::TopCenter => tr("Сверху центр", "Top center"),
            AnchorEdge::TopRight => tr("Сверху справа", "Top right"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualStyle {
    UsagiSignature,
    WindhawkClassic,
    #[serde(alias = "hover_minimal", alias = "transparent_borderless")]
    MacOsDynamic,
    #[serde(alias = "fluent_acrylic", alias = "minimal_dark")]
    RustyDock,
    ImmersiveGlow,
    #[serde(alias = "liquid_glass")]
    LiquidPill,
    #[serde(alias = "cyber_neon")]
    VinylCard,
}

impl VisualStyle {
    pub const ALL: [VisualStyle; 7] = [
        VisualStyle::UsagiSignature,
        VisualStyle::WindhawkClassic,
        VisualStyle::MacOsDynamic,
        VisualStyle::RustyDock,
        VisualStyle::ImmersiveGlow,
        VisualStyle::LiquidPill,
        VisualStyle::VinylCard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisualStyle::UsagiSignature => "Usagi Signature",
            VisualStyle::WindhawkClassic => "Windhawk Classic",
            VisualStyle::MacOsDynamic => "macOS Dynamic",
            VisualStyle::RustyDock => "RustyFiles Dock",
            VisualStyle::ImmersiveGlow => "Immersive Glow",
            VisualStyle::LiquidPill => "Liquid Glass",
            VisualStyle::VinylCard => "Spinning Vinyl",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapsuleLayout {
    Split,
    Unified,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VpnSplitMode {
    Off,
    ExcludeApps,
    IncludeApps,
}

impl VpnSplitMode {
    pub const ALL: [VpnSplitMode; 3] = [
        VpnSplitMode::Off,
        VpnSplitMode::ExcludeApps,
        VpnSplitMode::IncludeApps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VpnSplitMode::Off => tr("Выкл (весь трафик)", "Off (all traffic)"),
            VpnSplitMode::ExcludeApps => tr("Исключить приложения", "Exclude selected apps"),
            VpnSplitMode::IncludeApps => tr("Только выбранные", "Only selected apps"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VpnBadgeStyle {
    FullBadge,
    IconText,
    TextOnly,
    IconOnly,
}

impl VpnBadgeStyle {
    pub const ALL: [VpnBadgeStyle; 4] = [
        VpnBadgeStyle::FullBadge,
        VpnBadgeStyle::IconText,
        VpnBadgeStyle::TextOnly,
        VpnBadgeStyle::IconOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VpnBadgeStyle::FullBadge => tr("Щит + Текст + ●", "Shield + Text + ●"),
            VpnBadgeStyle::IconText => tr("Щит + Текст", "Shield + Text"),
            VpnBadgeStyle::TextOnly => tr("Только текст", "Text only"),
            VpnBadgeStyle::IconOnly => tr("Только щит", "Shield only"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PopupPlacement {
    NearIsland,
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    TopCenter,
    TopRight,
}

impl PopupPlacement {
    pub const ALL: [PopupPlacement; 7] = [
        PopupPlacement::NearIsland,
        PopupPlacement::BottomLeft,
        PopupPlacement::BottomCenter,
        PopupPlacement::BottomRight,
        PopupPlacement::TopLeft,
        PopupPlacement::TopCenter,
        PopupPlacement::TopRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PopupPlacement::NearIsland => tr("Над плеером", "Near mini-player"),
            PopupPlacement::BottomLeft => tr("Снизу слева", "Bottom left"),
            PopupPlacement::BottomCenter => tr("Снизу центр", "Bottom center"),
            PopupPlacement::BottomRight => tr("Снизу справа", "Bottom right"),
            PopupPlacement::TopLeft => tr("Сверху слева", "Top left"),
            PopupPlacement::TopCenter => tr("Сверху центр", "Top center"),
            PopupPlacement::TopRight => tr("Сверху справа", "Top right"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PopupAnimDir {
    Auto,
    FromBottom,
    FromTop,
    FromLeft,
    FromRight,
    ScaleOnly,
}

impl PopupAnimDir {
    pub const ALL: [PopupAnimDir; 6] = [
        PopupAnimDir::Auto,
        PopupAnimDir::FromBottom,
        PopupAnimDir::FromTop,
        PopupAnimDir::FromLeft,
        PopupAnimDir::FromRight,
        PopupAnimDir::ScaleOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PopupAnimDir::Auto => tr("Авто", "Auto"),
            PopupAnimDir::FromBottom => tr("Снизу", "From bottom"),
            PopupAnimDir::FromTop => tr("Сверху", "From top"),
            PopupAnimDir::FromLeft => tr("Слева", "From left"),
            PopupAnimDir::FromRight => tr("Справа", "From right"),
            PopupAnimDir::ScaleOnly => tr("Только зум", "Zoom only"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PopupLayout {
    WindhawkCard,
    AppleCentered,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnimationProfile {
    MacOsSpring,
    FluidSmooth,
    Snappy,
    Off,
}

impl AnimationProfile {
    pub const ALL: [AnimationProfile; 4] = [
        AnimationProfile::MacOsSpring,
        AnimationProfile::FluidSmooth,
        AnimationProfile::Snappy,
        AnimationProfile::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AnimationProfile::MacOsSpring => "macOS Spring",
            AnimationProfile::FluidSmooth => "Fluid Smooth",
            AnimationProfile::Snappy => "Snappy",
            AnimationProfile::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualizerMode {
    Bars,
    Mirrored,
    Wave,
    SilkWaves,
    Off,
}

impl VisualizerMode {
    pub const ALL: [VisualizerMode; 5] = [
        VisualizerMode::Bars,
        VisualizerMode::Mirrored,
        VisualizerMode::Wave,
        VisualizerMode::SilkWaves,
        VisualizerMode::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisualizerMode::Bars => tr("Столбики", "Bars"),
            VisualizerMode::Mirrored => tr("Зеркальный", "Mirrored"),
            VisualizerMode::Wave => tr("Гладкая волна", "Smooth wave"),
            VisualizerMode::SilkWaves => tr("Шёлковые волны", "Silk waves"),
            VisualizerMode::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarVisPlacement {
    InlineRight,
    BehindText,
    FullCapsule,
    InsideCover,
    AroundCover,
    Off,
}

impl TaskbarVisPlacement {
    pub const ALL: [TaskbarVisPlacement; 6] = [
        TaskbarVisPlacement::InlineRight,
        TaskbarVisPlacement::BehindText,
        TaskbarVisPlacement::FullCapsule,
        TaskbarVisPlacement::InsideCover,
        TaskbarVisPlacement::AroundCover,
        TaskbarVisPlacement::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TaskbarVisPlacement::InlineRight => tr("Справа", "Inline right"),
            TaskbarVisPlacement::BehindText => tr("За текстом", "Behind text"),
            TaskbarVisPlacement::FullCapsule => tr("За карточкой", "Full capsule"),
            TaskbarVisPlacement::InsideCover => tr("Внутри фото", "Inside cover"),
            TaskbarVisPlacement::AroundCover => tr("Вокруг фото", "Around cover"),
            TaskbarVisPlacement::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisDirection {
    LeftToRight,
    CenterOut,
    RightToLeft,
}

impl VisDirection {
    pub const ALL: [VisDirection; 3] = [
        VisDirection::LeftToRight,
        VisDirection::CenterOut,
        VisDirection::RightToLeft,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisDirection::LeftToRight => tr("Слева → направо", "Left → right"),
            VisDirection::CenterOut => tr("От центра", "Center out"),
            VisDirection::RightToLeft => tr("Справа → налево", "Right → left"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PopupVisPlacement {
    InsideCover,
    AroundCover,
    InsideFluentCard,
    BelowCover,
    FullCard,
    Off,
}

impl PopupVisPlacement {
    pub const ALL: [PopupVisPlacement; 6] = [
        PopupVisPlacement::InsideCover,
        PopupVisPlacement::AroundCover,
        PopupVisPlacement::InsideFluentCard,
        PopupVisPlacement::BelowCover,
        PopupVisPlacement::FullCard,
        PopupVisPlacement::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PopupVisPlacement::InsideCover => tr("Внутри фото", "Inside cover"),
            PopupVisPlacement::AroundCover => tr("За фото (Аура)", "Around cover (Aura)"),
            PopupVisPlacement::InsideFluentCard => tr("В Fluent-карточке", "Inside Fluent card"),
            PopupVisPlacement::BelowCover => tr("Под фото", "Below cover"),
            PopupVisPlacement::FullCard => tr("За всей карточкой", "Full card"),
            PopupVisPlacement::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenLayout {
    Centered,
    SplitWide,
    Minimal,
}

impl FullscreenLayout {
    pub const ALL: [FullscreenLayout; 3] = [
        FullscreenLayout::Centered,
        FullscreenLayout::SplitWide,
        FullscreenLayout::Minimal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FullscreenLayout::Centered => "По центру",
            FullscreenLayout::SplitWide => "Широкий (Split)",
            FullscreenLayout::Minimal => "Минимализм",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FsVisPlacement {
    BelowInfo,
    AroundCover,
    ScreenBottom,
    Off,
}

impl FsVisPlacement {
    pub const ALL: [FsVisPlacement; 4] = [
        FsVisPlacement::BelowInfo,
        FsVisPlacement::AroundCover,
        FsVisPlacement::ScreenBottom,
        FsVisPlacement::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FsVisPlacement::BelowInfo => "Под текстом",
            FsVisPlacement::AroundCover => "Вокруг фото",
            FsVisPlacement::ScreenBottom => "По низу экрана",
            FsVisPlacement::Off => "Выкл",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProgressBarStyle {
    BottomLine,
    TopLine,
    BackgroundFill,
    Off,
}

impl ProgressBarStyle {
    pub const ALL: [ProgressBarStyle; 4] = [
        ProgressBarStyle::BottomLine,
        ProgressBarStyle::TopLine,
        ProgressBarStyle::BackgroundFill,
        ProgressBarStyle::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProgressBarStyle::BottomLine => tr("Полоса снизу", "Bottom line"),
            ProgressBarStyle::TopLine => tr("Полоса сверху", "Top line"),
            ProgressBarStyle::BackgroundFill => tr("Заливка фона", "Background fill"),
            ProgressBarStyle::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VinylMode {
    Off,
    MiniBar,
    Popup,
    Fullscreen,
    All,
}

impl VinylMode {
    pub const ALL: [VinylMode; 5] = [
        VinylMode::Off,
        VinylMode::MiniBar,
        VinylMode::Popup,
        VinylMode::Fullscreen,
        VinylMode::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VinylMode::Off => "Выкл",
            VinylMode::MiniBar => "Только мини-плеер",
            VinylMode::Popup => "Только большой",
            VinylMode::Fullscreen => "Только полный экран",
            VinylMode::All => "Везде",
        }
    }

    pub fn in_mini(self) -> bool {
        matches!(self, VinylMode::MiniBar | VinylMode::All)
    }

    pub fn in_popup(self) -> bool {
        matches!(self, VinylMode::Popup | VinylMode::All)
    }

    pub fn in_fullscreen(self) -> bool {
        matches!(self, VinylMode::Fullscreen | VinylMode::All)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FsCoverStyle {
    Square,
    VinylDisc,
    VinylSleeve,
}

impl FsCoverStyle {
    pub const ALL: [FsCoverStyle; 3] = [
        FsCoverStyle::Square,
        FsCoverStyle::VinylDisc,
        FsCoverStyle::VinylSleeve,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FsCoverStyle::Square => tr("Квадратная", "Square"),
            FsCoverStyle::VinylDisc => tr("Виниловая пластинка", "Vinyl disc"),
            FsCoverStyle::VinylSleeve => tr("Конверт с пластинкой (SoundCloud)", "Vinyl sleeve (SoundCloud)"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisFreqPreset {
    BassDrops,
    BeatPunch,
    VocalMid,
    Balanced,
    Custom,
}

impl VisFreqPreset {
    pub const ALL: [VisFreqPreset; 5] = [
        VisFreqPreset::BassDrops,
        VisFreqPreset::BeatPunch,
        VisFreqPreset::VocalMid,
        VisFreqPreset::Balanced,
        VisFreqPreset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisFreqPreset::BassDrops => tr("Бас и дропы (Bass / Drops)", "Bass & Drops"),
            VisFreqPreset::BeatPunch => tr("Ритм и бит (Beat Punch)", "Beat Punch"),
            VisFreqPreset::VocalMid => tr("Вокал и мелодия (Vocal)", "Vocals & Melody"),
            VisFreqPreset::Balanced => tr("Весь спектр (Balanced)", "Full Spectrum (Balanced)"),
            VisFreqPreset::Custom => tr("Свой (вручную)", "Custom (manual)"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MiniLikePos {
    #[default]
    Off,
    Left,
    Right,
}

impl MiniLikePos {
    pub const ALL: [MiniLikePos; 3] = [MiniLikePos::Off, MiniLikePos::Left, MiniLikePos::Right];
    pub fn label(self) -> &'static str {
        match self {
            MiniLikePos::Off => tr("Выкл", "Off"),
            MiniLikePos::Left => tr("Слева от управления", "Left of controls"),
            MiniLikePos::Right => tr("Справа от управления", "Right of controls"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PopupVolumeStyle {
    BarBottom,
    HoverButton,
    Off,
}

impl PopupVolumeStyle {
    pub const ALL: [PopupVolumeStyle; 3] = [
        PopupVolumeStyle::BarBottom,
        PopupVolumeStyle::HoverButton,
        PopupVolumeStyle::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PopupVolumeStyle::BarBottom => tr("Полоса снизу", "Bottom bar"),
            PopupVolumeStyle::HoverButton => tr("Кнопка (слайдер вверх)", "Hover button (vertical slider)"),
            PopupVolumeStyle::Off => tr("Выкл", "Off"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Monitor & Positioning
    pub monitor_index: usize,
    pub position_mode: PositionMode,
    pub anchor: AnchorEdge,
    pub offset_x: i32,
    pub offset_y: i32,
    pub free_x: i32,
    pub free_y: i32,
    pub lock_free_position: bool,
    pub force_topmost: bool,
    pub hide_in_fullscreen: bool,

    /// Capsule Style & Geometry
    pub style: VisualStyle,
    pub popup_layout: PopupLayout,
    pub capsule_layout: CapsuleLayout,
    pub vpn_badge_style: VpnBadgeStyle,
    pub capsule_gap: i32,
    pub swap_order: bool,
    pub width: i32,
    pub height: i32,
    pub corner_radius: f32,
    pub opacity: f32,
    pub show_border: bool,
    pub border_opacity: f32,
    pub cover_glow_strength: f32,
    pub show_progress_bar: bool,
    pub progress_bar_style: ProgressBarStyle,
    pub vinyl_mode: VinylMode,
    pub mini_vinyl: bool,
    pub mini_like_pos: MiniLikePos,
    pub mini_like_always_visible: bool,
    pub mini_vis_clip_capsule: bool,
    pub mini_vis_bleed_y: f32,
    pub popup_vinyl: bool,
    pub progress_glow: bool,
    pub popup_progress_glow: bool,
    pub fs_progress_glow: bool,
    pub dynamic_cover_tint: bool,
    pub marquee_titles: bool,
    pub light_theme: bool,
    pub theme: AppTheme,
    pub window_material: AppMaterial,
    pub popup_blur: bool,
    pub popup_border: bool,
    pub autostart: bool,
    pub gpu_acceleration: bool,
    pub auto_check_updates: bool,
    pub update_repo: String,
    pub popup_placement: PopupPlacement,
    pub popup_anim_dir: PopupAnimDir,
    pub popup_show_volume: bool,
    pub popup_volume_style: PopupVolumeStyle,
    pub cover_click_play_pause: bool,
    pub wheel_switch_track: bool,
    pub hide_when_no_media: bool,
    pub fs_blur: bool,

    /// Controls & Animations (macOS Physics)
    pub hover_controls: bool,
    pub anim_profile: AnimationProfile,
    pub anim_speed: f32,
    pub anim_bounce: f32,
    pub hover_expand: bool,

    /// Modules & Visualizer
    pub enable_media: bool,
    pub popup_fluent_card: bool,
    pub visualizer_mode: VisualizerMode,
    pub vis_direction: VisDirection,
    pub taskbar_vis_placement: TaskbarVisPlacement,
    pub popup_vis_placement: PopupVisPlacement,
    pub popup_vis_mode: VisualizerMode,
    pub popup_vis_dir: VisDirection,
    pub popup_vis_padding: f32,
    pub popup_vis_height: f32,
    pub fs_vis_height: f32,
    pub vis_opacity: f32,
    pub vis_sensitivity: f32,
    pub mini_vis_gain: f32,
    pub popup_vis_gain: f32,
    pub fs_vis_gain: f32,
    pub vis_smoothing: f32,
    pub vis_low_freq: f32,
    pub vis_high_freq: f32,
    pub vis_freq_preset: VisFreqPreset,
    pub vis_capture_active_only: bool,
    pub enable_vpn: bool,
    pub vpn_green_bg: bool,

    /// Fullscreen Player Customization
    pub fs_layout: FullscreenLayout,
    pub fs_cover_style: FsCoverStyle,
    pub fs_vinyl_retract_on_pause: bool,
    pub fs_cover_size: i32,
    pub fs_vis_mode: VisualizerMode,
    pub fs_vis_placement: FsVisPlacement,
    pub fs_bass_pulse: f32,

    /// Global Hotkeys
    pub enable_hotkeys: bool,
    pub hk_play_pause: String,
    pub hk_next: String,
    pub hk_prev: String,
    pub hk_fullscreen: String,
    pub hk_vol_up: String,
    pub hk_vol_down: String,
    pub hk_vol_mute: String,
    pub hk_like: String,
    pub hk_shuffle: String,
    pub hk_repeat: String,

    /// VPN
    pub vpn_exe_path: String,
    pub vpn_conf_path: String,
    pub vpn_tunnel_name: String,
    pub vpn_split_mode: VpnSplitMode,
    pub vpn_split_apps: Vec<String>,
    pub wiresock_exe_path: String,

    /// Persisted per-app volumes (survives reboot)
    pub saved_app_volumes: HashMap<String, f32>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut cfg = Self {
            monitor_index: 1,
            position_mode: PositionMode::Anchor,
            anchor: AnchorEdge::BottomLeft,
            offset_x: 3,
            offset_y: 3,
            free_x: 64,
            free_y: 1020,
            lock_free_position: false,
            force_topmost: true,
            hide_in_fullscreen: false,

            style: VisualStyle::UsagiSignature,
            popup_layout: PopupLayout::WindhawkCard,
            capsule_layout: CapsuleLayout::Split,
            vpn_badge_style: VpnBadgeStyle::FullBadge,
            capsule_gap: 8,
            swap_order: false,
            width: 312,
            height: 43,
            corner_radius: 12.0,
            opacity: 0.93,
            show_border: true,
            border_opacity: 0.10,
            cover_glow_strength: 0.28,
            show_progress_bar: true,
            progress_bar_style: ProgressBarStyle::BottomLine,
            vinyl_mode: VinylMode::Off,
            mini_vinyl: false,
            mini_like_pos: MiniLikePos::Off,
            mini_like_always_visible: false,
            mini_vis_clip_capsule: true,
            mini_vis_bleed_y: 3.0,
            popup_vinyl: false,
            progress_glow: true,
            popup_progress_glow: true,
            fs_progress_glow: true,
            dynamic_cover_tint: true,
            marquee_titles: true,
            light_theme: false,
            theme: AppTheme::Dark,
            window_material: AppMaterial::Auto,
            popup_blur: true,
            popup_border: true,
            autostart: false,
            gpu_acceleration: true,
            auto_check_updates: true,
            update_repo: "usagi-dead/usagi-island".to_string(),
            popup_placement: PopupPlacement::NearIsland,
            popup_anim_dir: PopupAnimDir::Auto,
            popup_show_volume: true,
            popup_volume_style: PopupVolumeStyle::BarBottom,
            cover_click_play_pause: false,
            wheel_switch_track: true,
            hide_when_no_media: false,
            fs_blur: true,

            hover_controls: false,
            anim_profile: AnimationProfile::MacOsSpring,
            anim_speed: 1.0,
            anim_bounce: 1.05,
            hover_expand: true,

            enable_media: true,
            popup_fluent_card: true,
            visualizer_mode: VisualizerMode::Wave,
            vis_direction: VisDirection::LeftToRight,
            taskbar_vis_placement: TaskbarVisPlacement::InlineRight,
            popup_vis_placement: PopupVisPlacement::InsideFluentCard,
            popup_vis_mode: VisualizerMode::Wave,
            popup_vis_dir: VisDirection::LeftToRight,
            popup_vis_padding: 0.0,
            popup_vis_height: 26.0,
            fs_vis_height: 64.0,
            vis_opacity: 0.85,
            vis_sensitivity: 1.15,
            mini_vis_gain: 1.0,
            popup_vis_gain: 1.0,
            fs_vis_gain: 1.0,
            vis_smoothing: 0.75,
            vis_low_freq: 0.02,
            vis_high_freq: 0.65,
            vis_freq_preset: VisFreqPreset::Balanced,
            vis_capture_active_only: true,
            enable_vpn: true,
            vpn_green_bg: true,

            fs_layout: FullscreenLayout::Centered,
            fs_cover_style: FsCoverStyle::Square,
            fs_vinyl_retract_on_pause: true,
            fs_cover_size: 310,
            fs_vis_mode: VisualizerMode::Wave,
            fs_vis_placement: FsVisPlacement::BelowInfo,
            fs_bass_pulse: 0.85,

            enable_hotkeys: true,
            hk_play_pause: "Ctrl+Alt+Space".to_string(),
            hk_next: "Ctrl+Alt+Right".to_string(),
            hk_prev: "Ctrl+Alt+Left".to_string(),
            hk_fullscreen: "Ctrl+Alt+F".to_string(),
            hk_vol_up: "Ctrl+Alt+Up".to_string(),
            hk_vol_down: "Ctrl+Alt+Down".to_string(),
            hk_vol_mute: "Ctrl+Alt+M".to_string(),
            hk_like: "Ctrl+Alt+L".to_string(),
            hk_shuffle: "Ctrl+Alt+S".to_string(),
            hk_repeat: "Ctrl+Alt+R".to_string(),

            vpn_exe_path: r"C:\Program Files\WireGuard\wireguard.exe".to_string(),
            vpn_conf_path: String::new(),
            vpn_tunnel_name: String::new(),
            vpn_split_mode: VpnSplitMode::Off,
            vpn_split_apps: Vec::new(),
            wiresock_exe_path: r"C:\Program Files\WireSock VPN Client\bin\wiresock-client.exe"
                .to_string(),
            saved_app_volumes: HashMap::new(),
        };
        cfg.apply_preset(VisualStyle::UsagiSignature);
        cfg
    }
}

impl AppConfig {
    pub fn split_vpn_width(&self) -> i32 {
        if !self.enable_vpn || self.capsule_layout != CapsuleLayout::Split {
            return 0;
        }
        match self.vpn_badge_style {
            VpnBadgeStyle::FullBadge => 100,
            VpnBadgeStyle::IconText => 88,
            VpnBadgeStyle::TextOnly => 70,
            VpnBadgeStyle::IconOnly => self.height.max(38),
        }
    }

    pub fn total_window_dip_width(&self) -> i32 {
        let media_w = if self.enable_media { self.width } else { 0 };
        let vpn_w = self.split_vpn_width();
        let gap = if media_w > 0 && vpn_w > 0 {
            self.capsule_gap
        } else {
            0
        };
        (media_w + gap + vpn_w).max(48) + 24
    }

    pub fn total_window_dip_height(&self) -> i32 {
        self.height + 8
    }

    pub fn apply_vis_freq_preset(&mut self, p: VisFreqPreset) {
        self.vis_freq_preset = p;
        match p {
            VisFreqPreset::BassDrops => {
                self.vis_low_freq = 0.01;
                self.vis_high_freq = 0.28;
                self.vis_smoothing = 0.52;
                self.vis_sensitivity = 1.95;
            }
            VisFreqPreset::BeatPunch => {
                self.vis_low_freq = 0.02;
                self.vis_high_freq = 0.45;
                self.vis_smoothing = 0.64;
                self.vis_sensitivity = 1.68;
            }
            VisFreqPreset::VocalMid => {
                self.vis_low_freq = 0.14;
                self.vis_high_freq = 0.68;
                self.vis_smoothing = 0.72;
                self.vis_sensitivity = 1.55;
            }
            VisFreqPreset::Balanced => {
                self.vis_low_freq = 0.02;
                self.vis_high_freq = 0.88;
                self.vis_smoothing = 0.78;
                self.vis_sensitivity = 1.45;
            }
            VisFreqPreset::Custom => {}
        }
    }

    pub fn apply_preset(&mut self, style: VisualStyle) {
        self.style = style;
        match style {
            VisualStyle::UsagiSignature => {
                self.popup_layout = PopupLayout::AppleCentered;
                self.capsule_layout = CapsuleLayout::Split;
                self.vpn_badge_style = VpnBadgeStyle::FullBadge;
                self.capsule_gap = 8;
                self.width = 239;
                self.height = 42;
                self.corner_radius = 12.0;
                self.opacity = 1.0;
                self.show_border = false;
                self.border_opacity = 0.10;
                self.cover_glow_strength = 0.30;
                self.show_progress_bar = true;
                self.progress_bar_style = ProgressBarStyle::BackgroundFill;
                self.mini_vinyl = true;
                self.mini_like_pos = MiniLikePos::Right;
                self.mini_like_always_visible = true;
                self.mini_vis_clip_capsule = false;
                self.mini_vis_bleed_y = 3.0;
                self.popup_vinyl = false;
                self.progress_glow = true;
                self.popup_progress_glow = true;
                self.fs_progress_glow = true;
                self.dynamic_cover_tint = true;
                self.marquee_titles = true;
                self.light_theme = false;
                self.popup_blur = true;
                self.popup_border = true;
                self.popup_fluent_card = true;
                self.popup_anim_dir = PopupAnimDir::FromBottom;
                self.popup_volume_style = PopupVolumeStyle::HoverButton;
                self.cover_click_play_pause = true;
                self.hide_when_no_media = true;
                self.hover_controls = true;
                self.hover_expand = true;
                self.anim_profile = AnimationProfile::MacOsSpring;
                self.anim_speed = 1.0;
                self.anim_bounce = 1.05;
                self.taskbar_vis_placement = TaskbarVisPlacement::AroundCover;
                self.popup_vis_placement = PopupVisPlacement::InsideFluentCard;
                self.popup_vis_mode = VisualizerMode::Wave;
                self.popup_vis_height = 120.0;
                self.vis_sensitivity = 1.25;
                self.mini_vis_gain = 2.50;
                self.popup_vis_gain = 1.50;
                self.fs_vis_gain = 0.90;
                self.vis_smoothing = 0.875;
                self.vis_low_freq = 0.02;
                self.vis_high_freq = 0.45;
                self.vis_freq_preset = VisFreqPreset::BeatPunch;
                self.vis_capture_active_only = true;
                self.gpu_acceleration = true;
                self.fs_layout = FullscreenLayout::SplitWide;
                self.fs_cover_style = FsCoverStyle::VinylSleeve;
                self.fs_vinyl_retract_on_pause = true;
                self.fs_cover_size = 500;
                self.fs_vis_mode = VisualizerMode::SilkWaves;
                self.fs_vis_height = 64.0;
                self.fs_bass_pulse = 1.5;
            }
            VisualStyle::WindhawkClassic => {
                self.popup_layout = PopupLayout::WindhawkCard;
                self.capsule_layout = CapsuleLayout::Split;
                self.vpn_badge_style = VpnBadgeStyle::FullBadge;
                self.height = 42;
                self.width = 316;
                self.corner_radius = 12.0;
                self.opacity = 0.95;
                self.show_border = true;
                self.border_opacity = 0.12;
                self.cover_glow_strength = 0.20;
                self.show_progress_bar = false;
                self.progress_bar_style = ProgressBarStyle::Off;
                self.vinyl_mode = VinylMode::Off;
                self.hover_controls = false;
            }
            VisualStyle::MacOsDynamic => {
                self.popup_layout = PopupLayout::AppleCentered;
                self.height = 40;
                self.width = 276;
                self.corner_radius = 20.0;
                self.opacity = 0.96;
                self.show_border = true;
                self.border_opacity = 0.14;
                self.cover_glow_strength = 0.28;
                self.show_progress_bar = false;
                self.progress_bar_style = ProgressBarStyle::Off;
                self.vinyl_mode = VinylMode::Off;
                self.hover_controls = true;
                self.hover_expand = true;
                self.anim_profile = AnimationProfile::MacOsSpring;
            }
            VisualStyle::RustyDock => {
                self.popup_layout = PopupLayout::WindhawkCard;
                self.capsule_layout = CapsuleLayout::Split;
                self.vpn_badge_style = VpnBadgeStyle::FullBadge;
                self.height = 43;
                self.width = 312;
                self.corner_radius = 12.0;
                self.opacity = 0.93;
                self.show_border = true;
                self.border_opacity = 0.10;
                self.cover_glow_strength = 0.28;
                self.show_progress_bar = true;
                self.progress_bar_style = ProgressBarStyle::BottomLine;
                self.vinyl_mode = VinylMode::Off;
                self.hover_controls = false;
                self.popup_border = true;
                self.popup_fluent_card = true;
            }
            VisualStyle::ImmersiveGlow => {
                self.popup_layout = PopupLayout::AppleCentered;
                self.height = 44;
                self.width = 328;
                self.corner_radius = 14.0;
                self.opacity = 0.95;
                self.show_border = true;
                self.border_opacity = 0.18;
                self.cover_glow_strength = 0.78;
                self.show_progress_bar = true;
                self.progress_bar_style = ProgressBarStyle::BackgroundFill;
                self.vinyl_mode = VinylMode::Off;
            }
            VisualStyle::LiquidPill => {
                self.height = 44;
                self.width = 324;
                self.corner_radius = 22.0;
                self.opacity = 0.88;
                self.show_border = true;
                self.border_opacity = 0.24;
                self.cover_glow_strength = 0.42;
                self.show_progress_bar = false;
                self.progress_bar_style = ProgressBarStyle::Off;
                self.vinyl_mode = VinylMode::Off;
            }
            VisualStyle::VinylCard => {
                self.height = 44;
                self.width = 320;
                self.corner_radius = 22.0;
                self.opacity = 0.94;
                self.show_border = true;
                self.border_opacity = 0.14;
                self.cover_glow_strength = 0.36;
                self.show_progress_bar = true;
                self.progress_bar_style = ProgressBarStyle::BottomLine;
                self.vinyl_mode = VinylMode::All;
            }
        }
    }

    pub fn config_path() -> PathBuf {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join("UsagiIsland").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
                if cfg.light_theme && cfg.theme == AppTheme::Dark && !text.contains("\"theme\"") {
                    cfg.theme = AppTheme::Light;
                }
                cfg.light_theme = cfg.theme == AppTheme::Light;
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, json)
    }
}
