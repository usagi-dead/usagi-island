use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::config::{
    AnchorEdge, AnimationProfile, AppConfig, CapsuleLayout, FsCoverStyle, FsVisPlacement,
    FullscreenLayout, PopupAnimDir, PopupLayout, PopupPlacement, PopupVisPlacement,
    PopupVolumeStyle, PositionMode, ProgressBarStyle, TaskbarVisPlacement, VinylMode,
    VisDirection, VisFreqPreset, VisualStyle, VisualizerMode, VpnBadgeStyle, VpnSplitMode,
};
use crate::render::{color, rect_contains, LayeredSurface};
use crate::updater::UpdateStatus;

pub const STUDIO_DIP_W: i32 = 820;
pub const STUDIO_DIP_H: i32 = 620;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    PlayPause,
    Next,
    Prev,
    Fullscreen,
    VolUp,
    VolDown,
    VolMute,
    Like,
    Shuffle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderId {
    Width,
    Height,
    Radius,
    Opacity,
    BorderOpacity,
    CoverGlow,
    CapsuleGap,
    OffsetX,
    OffsetY,
    VisSensitivity,
    MiniVisGain,
    MiniVisBleedY,
    PopupVisGain,
    FsVisGain,
    VisLowFreq,
    VisHighFreq,
    VisSmoothing,
    PopupVisHeight,
    FsVisHeight,
    VisOpacity,
    AnimSpeed,
    AnimBounce,
    FsCoverSize,
    FsBassPulse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StudioControl {
    DragHeader,
    Close,
    Tab(usize),
    Preset(VisualStyle),
    SetCapsuleLayout(CapsuleLayout),
    SetVpnBadge(VpnBadgeStyle),
    ToggleSwapOrder,
    SetPopupLayout(PopupLayout),
    TogglePopupFluentCard,
    NudgeOffsetX(i32),
    NudgeOffsetY(i32),
    Monitor(usize),
    SetPosMode(PositionMode),
    Anchor(AnchorEdge),
    Visualizer(VisualizerMode),
    TaskbarVis(TaskbarVisPlacement),
    PopupVis(PopupVisPlacement),
    PopupVisMode(VisualizerMode),
    PopupVisDir(VisDirection),
    VisDir(VisDirection),
    SetVisFreqPreset(VisFreqPreset),
    ToggleVisCaptureActiveOnly,
    AnimProfile(AnimationProfile),
    FsLayout(FullscreenLayout),
    SetFsCoverStyle(FsCoverStyle),
    FsVisMode(VisualizerMode),
    FsVis(FsVisPlacement),
    Slider(SliderId, D2D_RECT_F),
    ToggleMedia,
    ToggleShowBorder,
    ToggleHoverControls,
    ToggleProgress,
    SetProgressBarStyle(ProgressBarStyle),
    SetVinylMode(VinylMode),
    ToggleMiniVinyl,
    TogglePopupVinyl,
    ToggleProgressGlow,
    TogglePopupProgressGlow,
    ToggleFsProgressGlow,
    TogglePopupBlur,
    TogglePopupBorder,
    ToggleAutostart,
    ToggleGpuAcceleration,
    PatchDesktopShortcuts,
    OpenExtensionFolder,
    SetMiniLikePos(crate::config::MiniLikePos),
    TogglePopupVolume,
    SetPopupVolumeStyle(PopupVolumeStyle),
    SetPopupPlacement(PopupPlacement),
    SetPopupAnimDir(PopupAnimDir),
    ToggleCoverClickPause,
    ToggleWheelSwitch,
    ToggleHideNoMedia,
    ToggleLightTheme,
    ToggleFsBlur,
    ToggleFsVinylRetractOnPause,
    ToggleMiniLikeAlwaysVisible,
    ToggleMiniVisClipCapsule,
    ToggleCoverTint,
    ToggleMarquee,
    ToggleHoverExpand,
    ToggleForceTopmost,
    ToggleLockFreePos,
    ToggleVpn,
    ToggleVpnGreenBg,
    SetVpnSplitMode(VpnSplitMode),
    PickVpnConf,
    AddVpnSplitApp,
    RemoveVpnSplitApp(usize),
    ToggleFsHide,
    ToggleHotkeys,
    RecordHotkey(HotkeySlot),
    CheckOrInstallUpdate,
    OpenJson,
    ExportConfig,
    ImportConfig,
    FocusSearch,
    ClearSearch,
    ToggleSelect(usize),
    ResetTab(usize),
    ResetSlider(SliderId),
    ResetHotkey(HotkeySlot),
}

pub struct SettingsStudioRenderer {
    pub surface: LayeredSurface,
    brand_fmt: IDWriteTextFormat,
    sub_fmt: IDWriteTextFormat,
    nav_fmt: IDWriteTextFormat,
    h1_fmt: IDWriteTextFormat,
    sec_fmt: IDWriteTextFormat,
    lbl_fmt: IDWriteTextFormat,
    desc_fmt: IDWriteTextFormat,
    val_fmt: IDWriteTextFormat,
    chip_fmt: IDWriteTextFormat,
    pub active_tab: usize,
    pub open_select: Option<usize>,
    pub scroll_y: f32,
    pub target_scroll_y: f32,
    pub max_scroll: f32,
    pub controls: Vec<(D2D_RECT_F, StudioControl)>,
    pub search_query: String,
    pub search_focused: bool,
    pub bridge_patch_label: Option<String>,
    pub bridge_ext_label: Option<String>,
    pub toggle_anims: std::collections::HashMap<String, f32>,
    pub dropdown_anim: f32,
    pub last_open_select: Option<usize>,
    pub tab_anim: f32,
    pub last_tab: usize,
}

impl SettingsStudioRenderer {
    pub fn new(use_gpu: bool) -> Result<Self> {
        let surface = if use_gpu {
            LayeredSurface::new_gpu()?
        } else {
            LayeredSurface::new()?
        };
        let brand_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            18.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let sub_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let nav_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            13.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let h1_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            22.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let sec_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            13.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let lbl_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            13.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let desc_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        unsafe {
            let _ = desc_fmt.SetWordWrapping(
                windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_WRAP,
            );
            let _ = desc_fmt.SetParagraphAlignment(
                windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            );
        }
        let val_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            true,
        )?;
        let chip_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
        )?;

        Ok(Self {
            surface,
            brand_fmt,
            sub_fmt,
            nav_fmt,
            h1_fmt,
            sec_fmt,
            lbl_fmt,
            desc_fmt,
            val_fmt,
            chip_fmt,
            active_tab: 0,
            open_select: None,
            scroll_y: 0.0,
            target_scroll_y: 0.0,
            max_scroll: 0.0,
            controls: Vec::new(),
            search_query: String::new(),
            search_focused: false,
            bridge_patch_label: None,
            bridge_ext_label: None,
            toggle_anims: std::collections::HashMap::new(),
            dropdown_anim: 0.0,
            last_open_select: None,
            tab_anim: 1.0,
            last_tab: 0,
        })
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<StudioControl> {
        for &(rc, ctrl) in self.controls.iter().rev() {
            if rect_contains(rc, x, y) {
                return Some(ctrl);
            }
        }
        None
    }

    pub fn render(
        &mut self,
        hwnd: HWND,
        wr: RECT,
        dpi_scale: f32,
        cfg: &AppConfig,
        monitor_count: usize,
        cursor: Option<(f32, f32)>,
        recording_hk: Option<HotkeySlot>,
        update_state: &UpdateStatus,
    ) {
        let phys_w = (wr.right - wr.left).max(1);
        let phys_h = (wr.bottom - wr.top).max(1);
        let dip_w = phys_w as f32 / dpi_scale;
        let dip_h = phys_h as f32 / dpi_scale;
        if !self.surface.begin(phys_w, phys_h, dpi_scale) {
            return;
        }
        self.controls.clear();

        // Smooth WinUI 3 animations for tab switching & Select dropdowns
        if self.active_tab != self.last_tab {
            self.last_tab = self.active_tab;
            self.tab_anim = 0.0;
        }
        self.tab_anim = (self.tab_anim + 0.14).min(1.0);
        let tab_ease = 1.0 - (1.0 - self.tab_anim).powi(3);

        if self.open_select != self.last_open_select {
            self.last_open_select = self.open_select;
            self.dropdown_anim = 0.0;
        }
        if self.open_select.is_some() {
            self.dropdown_anim = (self.dropdown_anim + 0.18).min(1.0);
        }
        let dd_ease = 1.0 - (1.0 - self.dropdown_anim).powi(3);

        let is_hov = |rc: D2D_RECT_F| -> bool {
            cursor
                .map(|(x, y)| rect_contains(rc, x, y))
                .unwrap_or(false)
        };
        let acc = [0.92f32, 0.36, 0.36];

        unsafe {
            let rt = &self.surface.rt;
            rt.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));

            let lt = cfg.light_theme;
            // Outer window background (WinUI 3 Light #F3F3F3 or RustyFiles Dark #282828)
            let win_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: dip_w - 0.5,
                    bottom: dip_h - 0.5,
                },
                radiusX: 10.0,
                radiusY: 10.0,
            };
            let win_bg_col = if lt {
                color(0.953, 0.953, 0.961, 1.0)
            } else {
                color(0.1569, 0.1569, 0.1569, 1.0)
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&win_bg_col, None) {
                rt.FillRoundedRectangle(&win_rr, &bg);
            }

            // WinUI 3 / RustyFiles NavigationView sidebar
            let side_w = 214.0f32;
            let side_bg_col = if lt {
                color(0.918, 0.918, 0.928, 1.0)
            } else {
                color(0.1255, 0.1255, 0.1255, 1.0)
            };
            if let Ok(sb) = rt.CreateSolidColorBrush(&side_bg_col, None) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 1.0,
                            top: 1.0,
                            right: side_w,
                            bottom: dip_h - 1.0,
                        },
                        radiusX: 9.0,
                        radiusY: 9.0,
                    },
                    &sb,
                );
            }
            if let Ok(div) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.06), None) {
                rt.DrawLine(
                    D2D_POINT_2F { x: side_w, y: 1.0 },
                    D2D_POINT_2F {
                        x: side_w,
                        y: dip_h - 1.0,
                    },
                    &div,
                    1.0,
                    None,
                );
            }

            self.controls.push((
                D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: dip_w - 50.0,
                    bottom: 54.0,
                },
                StudioControl::DragHeader,
            ));

            // Sidebar Header
            let h_fg = if lt {
                color(0.09, 0.09, 0.11, 0.96)
            } else {
                color(0.98, 0.99, 1.0, 0.98)
            };
            if let Ok(tb) = rt.CreateSolidColorBrush(&h_fg, None) {
                let w_str: Vec<u16> = "Настройки".encode_utf16().collect();
                rt.DrawText(
                    &w_str,
                    &self.brand_fmt,
                    &D2D_RECT_F {
                        left: 18.0,
                        top: 16.0,
                        right: side_w - 12.0,
                        bottom: 38.0,
                    },
                    &tb,
                    Default::default(),
                    Default::default(),
                );
            }
            if let Ok(ab) = rt.CreateSolidColorBrush(&color(0.62, 0.65, 0.72, 0.85), None) {
                let w_str: Vec<u16> = format!("Usagi Island v{}", crate::updater::CURRENT_VERSION)
                    .encode_utf16()
                    .collect();
                rt.DrawText(
                    &w_str,
                    &self.sub_fmt,
                    &D2D_RECT_F {
                        left: 18.0,
                        top: 39.0,
                        right: side_w - 12.0,
                        bottom: 55.0,
                    },
                    &ab,
                    Default::default(),
                    Default::default(),
                );
            }

            // Sidebar Search Box (WinUI 3 style)
            let search_rc = D2D_RECT_F {
                left: 12.0,
                top: 62.0,
                right: side_w - 12.0,
                bottom: 92.0,
            };
            let sh_hov = is_hov(search_rc);
            let s_bg_col = if lt {
                color(1.0, 1.0, 1.0, 1.0)
            } else if self.search_focused {
                color(0.15, 0.15, 0.15, 1.0)
            } else if sh_hov {
                color(1.0, 1.0, 1.0, 0.075)
            } else {
                color(1.0, 1.0, 1.0, 0.045)
            };
            if let Ok(sbg) = rt.CreateSolidColorBrush(&s_bg_col, None) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: search_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &sbg,
                );
            }
            if let Ok(sbr) = rt.CreateSolidColorBrush(
                &if self.search_focused {
                    color(acc[0], acc[1], acc[2], 0.85)
                } else if lt {
                    color(0.0, 0.0, 0.0, 0.14)
                } else {
                    color(1.0, 1.0, 1.0, 0.09)
                },
                None,
            ) {
                rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: search_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &sbr,
                    1.0,
                    None,
                );
            }
            // Vector magnifying glass icon
            if let Ok(icb) = rt.CreateSolidColorBrush(&color(0.65, 0.68, 0.74, 0.90), None) {
                let gx = search_rc.left + 13.0;
                let gy = (search_rc.top + search_rc.bottom) * 0.5 - 1.0;
                rt.DrawEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: gx, y: gy },
                        radiusX: 4.5,
                        radiusY: 4.5,
                    },
                    &icb,
                    1.2,
                    None,
                );
                rt.DrawLine(
                    D2D_POINT_2F { x: gx + 3.2, y: gy + 3.2 },
                    D2D_POINT_2F { x: gx + 6.5, y: gy + 6.5 },
                    &icb,
                    1.3,
                    None,
                );
            }
            let stext = if self.search_query.is_empty() {
                "Поиск настроек...".to_string()
            } else if self.search_focused {
                format!("{}|", self.search_query)
            } else {
                self.search_query.clone()
            };
            if let Ok(stb) = rt.CreateSolidColorBrush(
                &if self.search_query.is_empty() {
                    color(0.55, 0.58, 0.65, 0.80)
                } else {
                    color(0.95, 0.96, 0.98, 0.96)
                },
                None,
            ) {
                let sw: Vec<u16> = stext.encode_utf16().collect();
                rt.DrawText(
                    &sw,
                    &self.sub_fmt,
                    &D2D_RECT_F {
                        left: search_rc.left + 26.0,
                        top: search_rc.top + 6.5,
                        right: search_rc.right - 22.0,
                        bottom: search_rc.bottom - 4.0,
                    },
                    &stb,
                    Default::default(),
                    Default::default(),
                );
            }
            self.controls.push((search_rc, StudioControl::FocusSearch));
            if !self.search_query.is_empty() {
                let clr_rc = D2D_RECT_F {
                    left: search_rc.right - 22.0,
                    top: search_rc.top + 4.0,
                    right: search_rc.right - 4.0,
                    bottom: search_rc.bottom - 4.0,
                };
                if let Ok(cb) = rt.CreateSolidColorBrush(&color(0.75, 0.78, 0.84, 0.90), None) {
                    let cx = (clr_rc.left + clr_rc.right) * 0.5;
                    let cy = (clr_rc.top + clr_rc.bottom) * 0.5;
                    rt.DrawLine(
                        D2D_POINT_2F { x: cx - 3.5, y: cy - 3.5 },
                        D2D_POINT_2F { x: cx + 3.5, y: cy + 3.5 },
                        &cb,
                        1.2,
                        None,
                    );
                    rt.DrawLine(
                        D2D_POINT_2F { x: cx + 3.5, y: cy - 3.5 },
                        D2D_POINT_2F { x: cx - 3.5, y: cy + 3.5 },
                        &cb,
                        1.2,
                        None,
                    );
                }
                self.controls.push((clr_rc, StudioControl::ClearSearch));
            }

            // 7 clean RustyFiles tabs
            let tabs = [
                "Мини-плеер",
                "Большой плеер",
                "Полный экран",
                "Звук и Анимация",
                "VPN",
                "Сочетания клавиш",
                "Система и Экран",
            ];
            for (idx, t_name) in tabs.iter().enumerate() {
                let ty = 104.0 + idx as f32 * 38.0;
                let trc = D2D_RECT_F {
                    left: 10.0,
                    top: ty,
                    right: side_w - 10.0,
                    bottom: ty + 34.0,
                };
                let on = self.active_tab == idx;
                let hov = is_hov(trc);
                if on || hov {
                    if let Ok(nb) = rt.CreateSolidColorBrush(
                        &if lt {
                            if on {
                                color(1.0, 1.0, 1.0, 0.96)
                            } else {
                                color(0.0, 0.0, 0.0, 0.05)
                            }
                        } else if on {
                            color(1.0, 1.0, 1.0, 0.075)
                        } else {
                            color(1.0, 1.0, 1.0, 0.04)
                        },
                        None,
                    ) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: trc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            &nb,
                        );
                    }
                }
                if on {
                    if let Ok(ab) =
                        rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 1.0), None)
                    {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: trc.left + 2.0,
                                    top: trc.top + 8.0,
                                    right: trc.left + 5.0,
                                    bottom: trc.bottom - 8.0,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            },
                            &ab,
                        );
                    }
                }
                if let Ok(fg) = rt.CreateSolidColorBrush(
                    &if lt {
                        if on {
                            color(0.08, 0.08, 0.10, 0.98)
                        } else {
                            color(0.28, 0.30, 0.36, 0.92)
                        }
                    } else if on {
                        color(0.98, 0.99, 1.0, 0.98)
                    } else {
                        color(0.76, 0.79, 0.85, 0.88)
                    },
                    None,
                ) {
                    let w_str: Vec<u16> = t_name.encode_utf16().collect();
                    rt.DrawText(
                        &w_str,
                        &self.nav_fmt,
                        &D2D_RECT_F {
                            left: trc.left + 16.0,
                            top: trc.top,
                            right: trc.right - 8.0,
                            bottom: trc.bottom,
                        },
                        &fg,
                        Default::default(),
                        Default::default(),
                    );
                }
                self.controls.push((trc, StudioControl::Tab(idx)));
            }

            // Bottom sidebar buttons: Updates + Export/Import + Open config.json
            let upd_rc = D2D_RECT_F {
                left: 12.0,
                top: dip_h - 122.0,
                right: side_w - 12.0,
                bottom: dip_h - 90.0,
            };
            let (upd_label, upd_accent) = match update_state {
                UpdateStatus::Idle => ("Проверить обновления".to_string(), false),
                UpdateStatus::Checking => ("Проверка...".to_string(), false),
                UpdateStatus::UpToDate => (
                    format!("Актуальная v{}", crate::updater::CURRENT_VERSION),
                    false,
                ),
                UpdateStatus::Available { version, .. } => {
                    (format!("Обновить до v{}", version), true)
                }
                UpdateStatus::Downloading => ("Загрузка...".to_string(), true),
                UpdateStatus::Error(_) => ("Ошибка обновления".to_string(), false),
            };
            if let Ok(ub) = rt.CreateSolidColorBrush(
                &if upd_accent {
                    color(acc[0], acc[1], acc[2], if is_hov(upd_rc) { 0.34 } else { 0.24 })
                } else if is_hov(upd_rc) {
                    color(1.0, 1.0, 1.0, 0.09)
                } else {
                    color(1.0, 1.0, 1.0, 0.045)
                },
                None,
            ) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: upd_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &ub,
                );
            }
            if let Ok(ubr) = rt.CreateSolidColorBrush(
                &if upd_accent {
                    color(acc[0], acc[1], acc[2], 0.72)
                } else {
                    color(1.0, 1.0, 1.0, 0.08)
                },
                None,
            ) {
                rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: upd_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &ubr,
                    1.0,
                    None,
                );
            }
            if let Ok(ufg) = rt.CreateSolidColorBrush(
                &if lt {
                    color(0.10, 0.10, 0.12, 0.94)
                } else {
                    color(0.92, 0.94, 0.98, 0.94)
                },
                None,
            ) {
                let uw: Vec<u16> = upd_label.encode_utf16().collect();
                rt.DrawText(
                    &uw,
                    &self.chip_fmt,
                    &upd_rc,
                    &ufg,
                    Default::default(),
                    Default::default(),
                );
            }
            self.controls
                .push((upd_rc, StudioControl::CheckOrInstallUpdate));

            let sbtn_bg = if lt {
                color(1.0, 1.0, 1.0, 0.96)
            } else {
                color(1.0, 1.0, 1.0, 0.045)
            };
            let sbtn_hov = if lt {
                color(0.94, 0.94, 0.96, 1.0)
            } else {
                color(1.0, 1.0, 1.0, 0.09)
            };
            let sbtn_br = if lt {
                color(0.0, 0.0, 0.0, 0.12)
            } else {
                color(1.0, 1.0, 1.0, 0.08)
            };
            let sbtn_fg = if lt {
                color(0.10, 0.10, 0.12, 0.94)
            } else {
                color(0.84, 0.87, 0.93, 0.90)
            };

            let json_rc = D2D_RECT_F {
                left: 12.0,
                top: dip_h - 46.0,
                right: side_w - 12.0,
                bottom: dip_h - 14.0,
            };
            if let Ok(jb) = rt.CreateSolidColorBrush(
                &if is_hov(json_rc) { sbtn_hov } else { sbtn_bg },
                None,
            ) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: json_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &jb,
                );
            }
            if let Ok(jbr) = rt.CreateSolidColorBrush(&sbtn_br, None) {
                rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: json_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &jbr,
                    1.0,
                    None,
                );
            }
            if let Ok(jfg) = rt.CreateSolidColorBrush(&sbtn_fg, None) {
                let jw: Vec<u16> = "Открыть config.json".encode_utf16().collect();
                rt.DrawText(
                    &jw,
                    &self.chip_fmt,
                    &json_rc,
                    &jfg,
                    Default::default(),
                    Default::default(),
                );
            }
            self.controls.push((json_rc, StudioControl::OpenJson));

            // Compact Export / Import Settings buttons right above config.json
            let half_w = (side_w - 28.0) * 0.5;
            let exp_rc = D2D_RECT_F {
                left: 12.0,
                top: json_rc.top - 36.0,
                right: 12.0 + half_w - 3.0,
                bottom: json_rc.top - 6.0,
            };
            let imp_rc = D2D_RECT_F {
                left: 12.0 + half_w + 3.0,
                top: json_rc.top - 36.0,
                right: side_w - 12.0,
                bottom: json_rc.top - 6.0,
            };
            for (rc, lbl, ctrl) in [
                (exp_rc, "Экспорт", StudioControl::ExportConfig),
                (imp_rc, "Импорт", StudioControl::ImportConfig),
            ] {
                if let Ok(eb) = rt.CreateSolidColorBrush(
                    &if is_hov(rc) { sbtn_hov } else { sbtn_bg },
                    None,
                ) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: rc,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &eb,
                    );
                }
                if let Ok(ebr) = rt.CreateSolidColorBrush(&sbtn_br, None) {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: rc,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &ebr,
                        1.0,
                        None,
                    );
                }
                if let Ok(efg) = rt.CreateSolidColorBrush(&sbtn_fg, None) {
                    let ew: Vec<u16> = lbl.encode_utf16().collect();
                    rt.DrawText(
                        &ew,
                        &self.chip_fmt,
                        &rc,
                        &efg,
                        Default::default(),
                        Default::default(),
                    );
                }
                self.controls.push((rc, ctrl));
            }

            // Close button (top-right)
            let close_rc = D2D_RECT_F {
                left: dip_w - 44.0,
                top: 14.0,
                right: dip_w - 14.0,
                bottom: 44.0,
            };
            if let Ok(cb) = rt.CreateSolidColorBrush(
                &if is_hov(close_rc) {
                    color(0.90, 0.24, 0.30, 0.72)
                } else {
                    color(1.0, 1.0, 1.0, 0.05)
                },
                None,
            ) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: close_rc,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &cb,
                );
            }
            if let Ok(xb) = rt.CreateSolidColorBrush(
                &if lt && !is_hov(close_rc) {
                    color(0.12, 0.12, 0.14, 0.90)
                } else {
                    color(1.0, 1.0, 1.0, 0.92)
                },
                None,
            ) {
                let cx = (close_rc.left + close_rc.right) * 0.5;
                let cy = (close_rc.top + close_rc.bottom) * 0.5;
                rt.DrawLine(
                    D2D_POINT_2F { x: cx - 5.0, y: cy - 5.0 },
                    D2D_POINT_2F { x: cx + 5.0, y: cy + 5.0 },
                    &xb,
                    1.5,
                    None,
                );
                rt.DrawLine(
                    D2D_POINT_2F { x: cx + 5.0, y: cy - 5.0 },
                    D2D_POINT_2F { x: cx - 5.0, y: cy + 5.0 },
                    &xb,
                    1.5,
                    None,
                );
            }

            // Content Pane geometry
            let px = side_w + 28.0;
            let pw = dip_w - px - 28.0;
            let view_top = 60.0f32;
            let view_bottom = dip_h - 14.0;
            let view_h = (view_bottom - view_top).max(100.0);

            // Fixed page title above scroll area
            let page_title = tabs[self.active_tab.min(tabs.len() - 1)];
            if let Ok(tb) = rt.CreateSolidColorBrush(&h_fg, None) {
                let w_str: Vec<u16> = page_title.encode_utf16().collect();
                rt.DrawText(
                    &w_str,
                    &self.h1_fmt,
                    &D2D_RECT_F {
                        left: px,
                        top: 18.0,
                        right: px + pw - 36.0,
                        bottom: 48.0,
                    },
                    &tb,
                    Default::default(),
                    Default::default(),
                );
            }

            // Clip scrollable content area
            let clip_rc = D2D_RECT_F {
                left: side_w + 2.0,
                top: view_top,
                right: dip_w - 2.0,
                bottom: view_bottom,
            };
            rt.PushAxisAlignedClip(&clip_rc, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            // Silky exponential inertial scroll interpolation
            self.target_scroll_y = self.target_scroll_y.clamp(0.0, self.max_scroll.max(0.0));
            let diff = self.target_scroll_y - self.scroll_y;
            if diff.abs() < 0.15 {
                self.scroll_y = self.target_scroll_y;
            } else {
                self.scroll_y += diff * 0.18;
            }
            let scroll = self.scroll_y.clamp(0.0, self.max_scroll.max(0.0));
            let start_y = view_top + 4.0 - scroll + (1.0 - tab_ease) * 14.0;
            let mut y = start_y;

            let card_bg_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(1.0, 1.0, 1.0, 0.99 * tab_ease)
                    } else {
                        color(0.2000, 0.2000, 0.2000, 0.99 * tab_ease)
                    },
                    None,
                )
                .ok();
            let card_hov_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(0.93, 0.93, 0.95, 0.99 * tab_ease)
                    } else {
                        color(0.2275, 0.2275, 0.2275, 0.99 * tab_ease)
                    },
                    None,
                )
                .ok();
            let card_br_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(0.0, 0.0, 0.0, 0.08 * tab_ease)
                    } else {
                        color(1.0, 1.0, 1.0, 0.07 * tab_ease)
                    },
                    None,
                )
                .ok();
            let title_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(0.09, 0.09, 0.11, 0.96 * tab_ease)
                    } else {
                        color(0.95, 0.96, 0.98, 0.96 * tab_ease)
                    },
                    None,
                )
                .ok();
            let desc_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(0.36, 0.38, 0.44, 0.92 * tab_ease)
                    } else {
                        color(0.64, 0.67, 0.73, 0.88 * tab_ease)
                    },
                    None,
                )
                .ok();
            let val_b = rt
                .CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.96), None)
                .ok();
            let trk_b = rt
                .CreateSolidColorBrush(
                    &if lt {
                        color(0.0, 0.0, 0.0, 0.14)
                    } else {
                        color(1.0, 1.0, 1.0, 0.14)
                    },
                    None,
                )
                .ok();
            let fil_b = rt
                .CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.96), None)
                .ok();

            let draw_sec = |y_pos: &mut f32, txt: &str| {
                *y_pos += 8.0;
                if let Some(ref tb) = title_b {
                    let w_str: Vec<u16> = txt.encode_utf16().collect();
                    rt.DrawText(
                        &w_str,
                        &self.sec_fmt,
                        &D2D_RECT_F {
                            left: px + 2.0,
                            top: *y_pos,
                            right: px + pw,
                            bottom: *y_pos + 20.0,
                        },
                        tb,
                        Default::default(),
                        Default::default(),
                    );
                }
                *y_pos += 26.0;
            };

            let measure_desc_h = |desc: &str, max_w: f32| -> f32 {
                let w_str: Vec<u16> = desc.encode_utf16().collect();
                if let Ok(layout) = self.surface.dwrite_factory.CreateTextLayout(
                    &w_str,
                    &self.desc_fmt,
                    max_w.max(60.0),
                    200.0,
                ) {
                    let mut m = std::mem::zeroed();
                    if layout.GetMetrics(&mut m).is_ok() {
                        return m.height.max(15.0);
                    }
                }
                16.0
            };

            let q_low = self.search_query.trim().to_lowercase();
            let searching = !q_low.is_empty();
            let matches_search = |title: &str, desc: &str| -> bool {
                if !searching {
                    return true;
                }
                title.to_lowercase().contains(&q_low) || desc.to_lowercase().contains(&q_low)
            };

            let mut draw_toggle_card = |y_pos: &mut f32,
                                        title: &str,
                                        desc: &str,
                                        active: bool,
                                        ctrl: StudioControl,
                                        ctrls: &mut Vec<(D2D_RECT_F, StudioControl)>| {
                if !matches_search(title, desc) {
                    return;
                }
                let target_t = if active { 1.0f32 } else { 0.0f32 };
                let anim_t = {
                    let entry = self
                        .toggle_anims
                        .entry(title.to_string())
                        .or_insert(target_t);
                    *entry += (target_t - *entry) * 0.28;
                    if (*entry - target_t).abs() < 0.01 {
                        *entry = target_t;
                    }
                    *entry
                };
                let text_w = (pw - 16.0 - 16.0 - 40.0 - 52.0).max(80.0);
                let desc_h = measure_desc_h(desc, text_w);
                let h = (33.0 + desc_h + 13.0).max(60.0);
                let rc = D2D_RECT_F {
                    left: px,
                    top: *y_pos,
                    right: px + pw,
                    bottom: *y_pos + h,
                };
                let visible = rc.bottom > view_top && rc.top < view_bottom;
                if visible {
                    let hov = is_hov(rc);
                    if let Some(ref b) = if hov { &card_hov_b } else { &card_bg_b } {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            b,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            br,
                            1.0,
                            None,
                        );
                    }
                    let cy = rc.top + h * 0.5;
                    let sw_w = 40.0f32;
                    let sw_h = 20.0f32;
                    let sw_r = rc.right - 16.0;
                    let sw_l = sw_r - sw_w;
                    let sw_rc = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: sw_l,
                            top: cy - sw_h * 0.5,
                            right: sw_r,
                            bottom: cy + sw_h * 0.5,
                        },
                        radiusX: sw_h * 0.5,
                        radiusY: sw_h * 0.5,
                    };
                    if let Some(ref tb) = title_b {
                        let tw: Vec<u16> = title.encode_utf16().collect();
                        rt.DrawText(
                            &tw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 11.0,
                                right: sw_l - 52.0,
                                bottom: rc.top + 30.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref db) = desc_b {
                        let dw: Vec<u16> = desc.encode_utf16().collect();
                        rt.DrawText(
                            &dw,
                            &self.desc_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 31.0,
                                right: sw_l - 52.0,
                                bottom: rc.bottom - 8.0,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                        let st_w: Vec<u16> = (if active { "Вкл." } else { "Выкл." })
                            .encode_utf16()
                            .collect();
                        rt.DrawText(
                            &st_w,
                            &self.val_fmt,
                            &D2D_RECT_F {
                                left: sw_l - 48.0,
                                top: cy - 8.5,
                                right: sw_l - 10.0,
                                bottom: cy + 8.5,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    // Animated WinUI 3 ToggleSwitch (smooth track fill + sliding knob)
                    if anim_t > 0.01 {
                        if let Ok(on_b) = rt.CreateSolidColorBrush(
                            &color(acc[0], acc[1], acc[2], anim_t * 0.96),
                            None,
                        ) {
                            rt.FillRoundedRectangle(&sw_rc, &on_b);
                        }
                    }
                    if anim_t < 0.99 {
                        if let Ok(off_br) = rt.CreateSolidColorBrush(
                            &color(1.0, 1.0, 1.0, (1.0 - anim_t) * 0.48),
                            None,
                        ) {
                            rt.DrawRoundedRectangle(&sw_rc, &off_br, 1.2, None);
                        }
                    }
                    let kx = (sw_l + 10.0) + ((sw_r - 10.0) - (sw_l + 10.0)) * anim_t;
                    let kr = 5.5 + 0.5 * anim_t;
                    let kc = color(
                        0.78 + (0.08 - 0.78) * anim_t,
                        0.80 + (0.08 - 0.80) * anim_t,
                        0.86 + (0.10 - 0.86) * anim_t,
                        0.92 + 0.04 * anim_t,
                    );
                    if let Ok(kn) = rt.CreateSolidColorBrush(&kc, None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: kx, y: cy },
                                radiusX: kr,
                                radiusY: kr,
                            },
                            &kn,
                        );
                    }
                    ctrls.push((rc, ctrl));
                }
                *y_pos += h + 6.0;
            };

            let draw_slider_card = |y_pos: &mut f32,
                                    title: &str,
                                    desc: &str,
                                    val_txt: &str,
                                    ratio: f32,
                                    sid: SliderId,
                                    ctrls: &mut Vec<(D2D_RECT_F, StudioControl)>| {
                let extra_h = if desc.chars().count() > 88 { 16.0f32 } else { 0.0 };
                let h = 68.0f32 + extra_h;
                let rc = D2D_RECT_F {
                    left: px,
                    top: *y_pos,
                    right: px + pw,
                    bottom: *y_pos + h,
                };
                let visible = rc.bottom > view_top && rc.top < view_bottom;
                if visible {
                    if let Some(ref b) = card_bg_b {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            b,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            br,
                            1.0,
                            None,
                        );
                    }
                    if let Some(ref tb) = title_b {
                        let tw: Vec<u16> = title.encode_utf16().collect();
                        rt.DrawText(
                            &tw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 9.0,
                                right: rc.right - 84.0,
                                bottom: rc.top + 27.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref db) = desc_b {
                        let dw: Vec<u16> = desc.encode_utf16().collect();
                        rt.DrawText(
                            &dw,
                            &self.desc_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 27.0,
                                right: rc.right - 84.0,
                                bottom: rc.top + 43.0 + extra_h,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref vb) = val_b {
                        let vw: Vec<u16> = val_txt.encode_utf16().collect();
                        rt.DrawText(
                            &vw,
                            &self.val_fmt,
                            &D2D_RECT_F {
                                left: rc.right - 112.0,
                                top: rc.top + 10.0,
                                right: rc.right - 38.0,
                                bottom: rc.top + 28.0,
                            },
                            vb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    // Per-item reset button (↺)
                    let rst_rc = D2D_RECT_F {
                        left: rc.right - 32.0,
                        top: rc.top + 8.0,
                        right: rc.right - 12.0,
                        bottom: rc.top + 28.0,
                    };
                    let rhov = is_hov(rst_rc);
                    if rhov {
                        if let Ok(rb) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10), None) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT { rect: rst_rc, radiusX: 4.0, radiusY: 4.0 },
                                &rb,
                            );
                        }
                    }
                    if let Ok(rfg) = rt.CreateSolidColorBrush(
                        &if rhov { color(1.0, 1.0, 1.0, 0.95) } else { color(0.68, 0.70, 0.76, 0.65) },
                        None,
                    ) {
                        let rw: Vec<u16> = "↺".encode_utf16().collect();
                        rt.DrawText(&rw, &self.chip_fmt, &rst_rc, &rfg, Default::default(), Default::default());
                    }
                    ctrls.push((rst_rc, StudioControl::ResetSlider(sid)));
                    let ty = rc.top + 50.0 + extra_h;
                    let trc = D2D_RECT_F {
                        left: rc.left + 16.0,
                        top: ty,
                        right: rc.right - 16.0,
                        bottom: ty + 4.5,
                    };
                    let hit = D2D_RECT_F {
                        left: trc.left - 8.0,
                        top: ty - 10.0,
                        right: trc.right + 8.0,
                        bottom: ty + 14.0,
                    };
                    if let Some(ref trk) = trk_b {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: trc,
                                radiusX: 2.25,
                                radiusY: 2.25,
                            },
                            trk,
                        );
                    }
                    let r_cl = ratio.clamp(0.0, 1.0);
                    let kx = trc.left + (trc.right - trc.left) * r_cl;
                    if let Some(ref fl) = fil_b {
                        if kx > trc.left + 1.0 {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        left: trc.left,
                                        top: ty,
                                        right: kx,
                                        bottom: ty + 4.5,
                                    },
                                    radiusX: 2.25,
                                    radiusY: 2.25,
                                },
                                fl,
                            );
                        }
                    }
                    // Chunky white macOS Control Center pill thumb
                    if let Ok(wt) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.98), None) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: kx - 8.5,
                                    top: ty - 3.2,
                                    right: kx + 8.5,
                                    bottom: ty + 7.7,
                                },
                                radiusX: 5.4,
                                radiusY: 5.4,
                            },
                            &wt,
                        );
                    }
                    ctrls.push((hit, StudioControl::Slider(sid, trc)));
                }
                *y_pos += h + 6.0;
            };

            let mut pending_dropdown: Option<(
                D2D_RECT_F,
                Vec<(&'static str, bool, StudioControl)>,
            )> = None;
            let open_sel = self.open_select;

            let mut draw_select_card = |y_pos: &mut f32,
                                        id: usize,
                                        title: &str,
                                        desc: &str,
                                        current: &str,
                                        items: Vec<(&'static str, bool, StudioControl)>,
                                        ctrls: &mut Vec<(D2D_RECT_F, StudioControl)>| {
                if !matches_search(title, desc) {
                    return;
                }
                let text_w = (pw - 16.0 - 14.0 - 214.0 - 12.0).max(80.0);
                let desc_h = measure_desc_h(desc, text_w);
                let h = (33.0 + desc_h + 13.0).max(60.0);
                let rc = D2D_RECT_F {
                    left: px,
                    top: *y_pos,
                    right: px + pw,
                    bottom: *y_pos + h,
                };
                let visible = rc.bottom > view_top && rc.top < view_bottom;
                if visible {
                    if let Some(ref b) = card_bg_b {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            b,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            br,
                            1.0,
                            None,
                        );
                    }
                    let cy = rc.top + h * 0.5;
                    let combo_w = 214.0f32;
                    let combo_h = 30.0f32;
                    let combo_rc = D2D_RECT_F {
                        left: rc.right - combo_w - 14.0,
                        top: cy - combo_h * 0.5,
                        right: rc.right - 14.0,
                        bottom: cy + combo_h * 0.5,
                    };
                    if let Some(ref tb) = title_b {
                        let tw: Vec<u16> = title.encode_utf16().collect();
                        rt.DrawText(
                            &tw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 11.0,
                                right: combo_rc.left - 12.0,
                                bottom: rc.top + 30.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref db) = desc_b {
                        let dw: Vec<u16> = desc.encode_utf16().collect();
                        rt.DrawText(
                            &dw,
                            &self.desc_fmt,
                            &D2D_RECT_F {
                                left: rc.left + 16.0,
                                top: rc.top + 31.0,
                                right: combo_rc.left - 12.0,
                                bottom: rc.bottom - 8.0,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    let chov = is_hov(combo_rc) || open_sel == Some(id);
                    if let Ok(cb) = rt.CreateSolidColorBrush(
                        &if lt {
                            if chov {
                                color(0.91, 0.91, 0.94, 0.99)
                            } else {
                                color(0.96, 0.96, 0.98, 0.99)
                            }
                        } else if chov {
                            color(0.22, 0.22, 0.24, 0.99)
                        } else {
                            color(0.2275, 0.2275, 0.2275, 0.99)
                        },
                        None,
                    ) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: combo_rc,
                                radiusX: 5.0,
                                radiusY: 5.0,
                            },
                            &cb,
                        );
                    }
                    if let Ok(cbr) = rt.CreateSolidColorBrush(
                        &if open_sel == Some(id) {
                            color(acc[0], acc[1], acc[2], 0.85)
                        } else {
                            color(1.0, 1.0, 1.0, 0.11)
                        },
                        None,
                    ) {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: combo_rc,
                                radiusX: 5.0,
                                radiusY: 5.0,
                            },
                            &cbr,
                            1.0,
                            None,
                        );
                    }
                    if let Some(ref tb) = title_b {
                        let cw: Vec<u16> = current.encode_utf16().collect();
                        rt.DrawText(
                            &cw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: combo_rc.left + 10.0,
                                top: cy - 9.0,
                                right: combo_rc.right - 24.0,
                                bottom: cy + 9.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                        // Crisp WinUI 3 vector chevron (rotates up when open)
                        let cx = combo_rc.right - 14.0;
                        let is_open = open_sel == Some(id);
                        let dy = if is_open { -2.2 } else { 2.2 };
                        rt.DrawLine(
                            D2D_POINT_2F { x: cx - 4.0, y: cy - dy },
                            D2D_POINT_2F { x: cx, y: cy + dy },
                            tb,
                            1.35,
                            None,
                        );
                        rt.DrawLine(
                            D2D_POINT_2F { x: cx, y: cy + dy },
                            D2D_POINT_2F { x: cx + 4.0, y: cy - dy },
                            tb,
                            1.35,
                            None,
                        );
                    }
                    ctrls.push((combo_rc, StudioControl::ToggleSelect(id)));
                    if open_sel == Some(id) {
                        pending_dropdown = Some((combo_rc, items));
                    }
                }
                *y_pos += h + 6.0;
            };

            let tab_range = if searching {
                0..7
            } else {
                self.active_tab..(self.active_tab + 1)
            };
            for cur_tab in tab_range {
                match cur_tab {
                0 => {
                    // ==================== TAB 0: МИНИ-ПЛЕЕР ====================
                    draw_sec(&mut y, "Оформление и тема");
                    draw_toggle_card(
                        &mut y,
                        "Светлая тема интерфейса",
                        "Переключает палитру капсулы и поп-апа между тёмной (#1C1C1E) и светлой (#F5F5F7)",
                        cfg.light_theme,
                        StudioControl::ToggleLightTheme,
                        &mut self.controls,
                    );
                    let preset_items: Vec<(&'static str, bool, StudioControl)> = VisualStyle::ALL
                        .iter()
                        .copied()
                        .map(|st| (st.label(), cfg.style == st, StudioControl::Preset(st)))
                        .collect();
                    draw_select_card(
                        &mut y,
                        1,
                        "Визуальный пресет",
                        "Готовый стиль капсулы мини-плеера и материалов",
                        cfg.style.label(),
                        preset_items,
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Поведение мини-бара");
                    draw_toggle_card(
                        &mut y,
                        "Кнопки управления при наведении",
                        "Скрывает кнопки паузы и переключения, показывая их только при наведении мыши",
                        cfg.hover_controls,
                        StudioControl::ToggleHoverControls,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Пауза по клику на обложку",
                        "Клик по миниатюре обложки в мини-баре ставит трек на паузу вместо открытия поп-апа",
                        cfg.cover_click_play_pause,
                        StudioControl::ToggleCoverClickPause,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Переключение треков колёсиком",
                        "Прокрутка колёсика мыши над мини-баром переключает предыдущий / следующий трек",
                        cfg.wheel_switch_track,
                        StudioControl::ToggleWheelSwitch,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Скрывать плеер без медиа",
                        "Автоматически прячет мини-плеер, когда музыка не играет (кнопка VPN остаётся)",
                        cfg.hide_when_no_media,
                        StudioControl::ToggleHideNoMedia,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Динамический цвет под обложку",
                        "Подстраивает акцентный цвет и мягкую подсветку под обложку текущего трека",
                        cfg.dynamic_cover_tint,
                        StudioControl::ToggleCoverTint,
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        120,
                        "Стиль полосы прогресса",
                        "Вариант отображения прогресса трека в мини-плеере",
                        cfg.progress_bar_style.label(),
                        ProgressBarStyle::ALL
                            .iter()
                            .map(|&s| {
                                (
                                    s.label(),
                                    cfg.progress_bar_style == s,
                                    StudioControl::SetProgressBarStyle(s),
                                )
                            })
                            .collect(),
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Вращающийся винил",
                        "Отображает обложку в мини-плеере как круглую вращающуюся пластинку",
                        cfg.mini_vinyl,
                        StudioControl::ToggleMiniVinyl,
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        34,
                        "Кнопка «Лайк» в мини-плеере",
                        "Отображает сердечко в мини-плеере при подключённой интеграции (слева или справа)",
                        cfg.mini_like_pos.label(),
                        crate::config::MiniLikePos::ALL
                            .iter()
                            .map(|&p| {
                                (
                                    p.label(),
                                    cfg.mini_like_pos == p,
                                    StudioControl::SetMiniLikePos(p),
                                )
                            })
                            .collect(),
                        &mut self.controls,
                    );
                    if cfg.hover_controls && cfg.mini_like_pos != crate::config::MiniLikePos::Off {
                        draw_toggle_card(
                            &mut y,
                            "Всегда показывать кнопку лайка",
                            "Оставляет сердечко видимым без наведения; при наведении остальные кнопки плавно сдвигают его",
                            cfg.mini_like_always_visible,
                            StudioControl::ToggleMiniLikeAlwaysVisible,
                            &mut self.controls,
                        );
                    }
                    if cfg.progress_bar_style != ProgressBarStyle::Off {
                        draw_toggle_card(
                            &mut y,
                            "Свечение полосы прогресса",
                            "Добавляет мягкий неоновый ореол вдоль заполненной части прогресс-бара",
                            cfg.progress_glow,
                            StudioControl::ToggleProgressGlow,
                            &mut self.controls,
                        );
                    }
                    draw_toggle_card(
                        &mut y,
                        "Бегущая строка для длинных названий",
                        "Плавно прокручивает названия треков, которые не помещаются в ширину капсулы",
                        cfg.marquee_titles,
                        StudioControl::ToggleMarquee,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Рамка капсулы",
                        "Тонкая контурная обводка вокруг мини-плеера и кнопки VPN",
                        cfg.show_border,
                        StudioControl::ToggleShowBorder,
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Размеры и материалы");
                    draw_slider_card(
                        &mut y,
                        "Ширина капсулы",
                        "Горизонтальный размер мини-плеера на панели задач",
                        &format!("{} px", cfg.width),
                        (cfg.width as f32 - 210.0) / 310.0,
                        SliderId::Width,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Высота капсулы",
                        "Вертикальный размер мини-плеера (42 px совпадает с кнопкой Win в RustyFiles)",
                        &format!("{} px", cfg.height),
                        (cfg.height as f32 - 34.0) / 30.0,
                        SliderId::Height,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Скругление углов",
                        "Радиус скругления капсулы мини-плеера",
                        &format!("{:.0} px", cfg.corner_radius),
                        (cfg.corner_radius - 6.0) / 18.0,
                        SliderId::Radius,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Плотность фона",
                        "Непрозрачность подложки мини-плеера",
                        &format!("{:.0}%", cfg.opacity * 100.0),
                        (cfg.opacity - 0.50) / 0.50,
                        SliderId::Opacity,
                        &mut self.controls,
                    );
                    if cfg.show_border {
                        draw_slider_card(
                            &mut y,
                            "Яркость рамки",
                            "Прозрачность контурной линии вокруг капсулы",
                            &format!("{:.0}%", cfg.border_opacity * 100.0),
                            cfg.border_opacity / 0.40,
                            SliderId::BorderOpacity,
                            &mut self.controls,
                        );
                    }
                    draw_slider_card(
                        &mut y,
                        "Сила свечения обложки",
                        "Интенсивность акцентного ореола вокруг обложек треков",
                        &format!("{:.0}%", cfg.cover_glow_strength * 100.0),
                        cfg.cover_glow_strength,
                        SliderId::CoverGlow,
                        &mut self.controls,
                    );
                    if cfg.enable_vpn && cfg.capsule_layout == CapsuleLayout::Split {
                        draw_slider_card(
                            &mut y,
                            "Зазор между плеером и VPN",
                            "Расстояние между мини-плеером и отдельной кнопкой VPN",
                            &format!("{} px", cfg.capsule_gap),
                            (cfg.capsule_gap as f32 - 2.0) / 22.0,
                            SliderId::CapsuleGap,
                            &mut self.controls,
                        );
                    }

                    draw_sec(&mut y, "Визуализатор мини-плеера");
                    let tv_items: Vec<(&'static str, bool, StudioControl)> =
                        TaskbarVisPlacement::ALL
                            .iter()
                            .copied()
                            .map(|tv| {
                                (
                                    tv.label(),
                                    cfg.taskbar_vis_placement == tv,
                                    StudioControl::TaskbarVis(tv),
                                )
                            })
                            .collect();
                    draw_select_card(
                        &mut y,
                        30,
                        "Расположение визуализатора",
                        "Где отображать аудио-спектр внутри мини-плеера (или выключить его)",
                        cfg.taskbar_vis_placement.label(),
                        tv_items,
                        &mut self.controls,
                    );
                    if cfg.taskbar_vis_placement == TaskbarVisPlacement::AroundCover {
                        draw_toggle_card(
                            &mut y,
                            "Обрезать визуализатор по капсуле",
                            "Жёстко обрезает свечение «Вокруг фото» строго по границам капсулы мини-плеера",
                            cfg.mini_vis_clip_capsule,
                            StudioControl::ToggleMiniVisClipCapsule,
                            &mut self.controls,
                        );
                        if !cfg.mini_vis_clip_capsule {
                            let val_str = format!("{} px", cfg.mini_vis_bleed_y.round() as i32);
                            draw_slider_card(
                                &mut y,
                                "Вылет визуализатора по вертикали",
                                "Ограничивает вылет свечения сверху и снизу (0 px — по капсуле, 3 px — по краю панели задач), не трогая вылет по бокам",
                                &val_str,
                                (cfg.mini_vis_bleed_y / 12.0).clamp(0.0, 1.0),
                                SliderId::MiniVisBleedY,
                                &mut self.controls,
                            );
                        }
                    }
                    if cfg.taskbar_vis_placement != TaskbarVisPlacement::Off
                        && cfg.taskbar_vis_placement != TaskbarVisPlacement::AroundCover
                    {
                        let vm_items: Vec<(&'static str, bool, StudioControl)> = [
                            VisualizerMode::Bars,
                            VisualizerMode::Mirrored,
                            VisualizerMode::Wave,
                        ]
                        .iter()
                        .copied()
                        .map(|vm| {
                            (
                                vm.label(),
                                cfg.visualizer_mode == vm,
                                StudioControl::Visualizer(vm),
                            )
                        })
                        .collect();
                        draw_select_card(
                            &mut y,
                            31,
                            "Стиль визуализатора",
                            "Форма отображения спектра именно в мини-плеере",
                            cfg.visualizer_mode.label(),
                            vm_items,
                            &mut self.controls,
                        );
                        let vd_items: Vec<(&'static str, bool, StudioControl)> = VisDirection::ALL
                            .iter()
                            .copied()
                            .map(|vd| {
                                (
                                    vd.label(),
                                    cfg.vis_direction == vd,
                                    StudioControl::VisDir(vd),
                                )
                            })
                            .collect();
                        draw_select_card(
                            &mut y,
                            32,
                            "Направление частот",
                            "Откуда растут низкие и высокие частоты в мини-плеере",
                            cfg.vis_direction.label(),
                            vd_items,
                            &mut self.controls,
                        );
                    }
                    if cfg.taskbar_vis_placement != TaskbarVisPlacement::Off {
                        draw_slider_card(
                            &mut y,
                            "Сила визуализатора",
                            "Индивидуальное усиление визуализатора мини-плеера (помогает при тихой музыке)",
                            &format!("{:.0}%", cfg.mini_vis_gain * 100.0),
                            (cfg.mini_vis_gain - 0.3) / 2.7,
                            SliderId::MiniVisGain,
                            &mut self.controls,
                        );
                    }
                }
                1 => {
                    // ==================== TAB 1: БОЛЬШОЙ ПЛЕЕР ====================
                    draw_sec(&mut y, "Появление и анимация");
                    let pl_items: Vec<(&'static str, bool, StudioControl)> = PopupPlacement::ALL
                        .iter()
                        .copied()
                        .map(|pp| {
                            (
                                pp.label(),
                                cfg.popup_placement == pp,
                                StudioControl::SetPopupPlacement(pp),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        10,
                        "Место появления",
                        "Где открывается карточка большого плеера при клике по мини-бару",
                        cfg.popup_placement.label(),
                        pl_items,
                        &mut self.controls,
                    );
                    let dir_items: Vec<(&'static str, bool, StudioControl)> = PopupAnimDir::ALL
                        .iter()
                        .copied()
                        .map(|ad| {
                            (
                                ad.label(),
                                cfg.popup_anim_dir == ad,
                                StudioControl::SetPopupAnimDir(ad),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        11,
                        "Направление анимации",
                        "С какой стороны выезжает большой плеер при открытии",
                        cfg.popup_anim_dir.label(),
                        dir_items,
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Внешний вид карточки");
                    draw_toggle_card(
                        &mut y,
                        "Размытие фона (Acrylic)",
                        "Включает мягкое системное размытие под окном большого плеера",
                        cfg.popup_blur,
                        StudioControl::TogglePopupBlur,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Внутренняя Fluent-карточка",
                        "Объединяет название, прогресс и кнопки управления в отдельный стеклянный блок",
                        cfg.popup_fluent_card,
                        StudioControl::TogglePopupFluentCard,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Внешняя обводка окна",
                        "Тонкий контур по периметру карточки большого плеера",
                        cfg.popup_border,
                        StudioControl::TogglePopupBorder,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Вращающийся винил",
                        "Отображает обложку в большом плеере как круглую вращающуюся пластинку",
                        cfg.popup_vinyl,
                        StudioControl::TogglePopupVinyl,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Свечение полосы прогресса",
                        "Добавляет мягкий неоновый ореол вдоль полосы перемотки в большом плеере",
                        cfg.popup_progress_glow,
                        StudioControl::TogglePopupProgressGlow,
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        15,
                        "Регулировка громкости",
                        "Полоса снизу карточки, компактная кнопка справа (слайдер вверх) или выкл",
                        cfg.popup_volume_style.label(),
                        PopupVolumeStyle::ALL
                            .iter()
                            .map(|&s| {
                                (
                                    s.label(),
                                    cfg.popup_volume_style == s,
                                    StudioControl::SetPopupVolumeStyle(s),
                                )
                            })
                            .collect(),
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Визуализатор большого плеера");
                    let pv_items: Vec<(&'static str, bool, StudioControl)> = PopupVisPlacement::ALL
                        .iter()
                        .copied()
                        .map(|pv| {
                            (
                                pv.label(),
                                cfg.popup_vis_placement == pv,
                                StudioControl::PopupVis(pv),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        12,
                        "Расположение визуализатора",
                        "Где рисуется аудио-волна внутри карточки большого плеера (или выключить)",
                        cfg.popup_vis_placement.label(),
                        pv_items,
                        &mut self.controls,
                    );
                    if cfg.popup_vis_placement != PopupVisPlacement::Off
                        && cfg.popup_vis_placement != PopupVisPlacement::AroundCover
                    {
                        let pvm_items: Vec<(&'static str, bool, StudioControl)> = [
                            VisualizerMode::Bars,
                            VisualizerMode::Mirrored,
                            VisualizerMode::Wave,
                        ]
                        .iter()
                        .copied()
                        .map(|vm| {
                            (
                                vm.label(),
                                cfg.popup_vis_mode == vm,
                                StudioControl::PopupVisMode(vm),
                            )
                        })
                        .collect();
                        draw_select_card(
                            &mut y,
                            13,
                            "Стиль визуализатора",
                            "Форма отображения спектра именно в большом плеере",
                            cfg.popup_vis_mode.label(),
                            pvm_items,
                            &mut self.controls,
                        );
                        let pvd_items: Vec<(&'static str, bool, StudioControl)> = VisDirection::ALL
                            .iter()
                            .copied()
                            .map(|vd| {
                                (
                                    vd.label(),
                                    cfg.popup_vis_dir == vd,
                                    StudioControl::PopupVisDir(vd),
                                )
                            })
                            .collect();
                        draw_select_card(
                            &mut y,
                            14,
                            "Направление частот",
                            "Откуда растут низкие и высокие частоты в большом плеере",
                            cfg.popup_vis_dir.label(),
                            pvd_items,
                            &mut self.controls,
                        );
                    }
                    if cfg.popup_vis_placement == PopupVisPlacement::BelowCover {
                        draw_slider_card(
                            &mut y,
                            "Высота визуализатора в поп-апе",
                            "Вертикальный размах волны под обложкой",
                            &format!("{:.0} px", cfg.popup_vis_height),
                            (cfg.popup_vis_height - 16.0) / 104.0,
                            SliderId::PopupVisHeight,
                            &mut self.controls,
                        );
                    }
                    if cfg.popup_vis_placement != PopupVisPlacement::Off {
                        draw_slider_card(
                            &mut y,
                            "Сила визуализатора",
                            "Индивидуальное усиление визуализатора большого плеера",
                            &format!("{:.0}%", cfg.popup_vis_gain * 100.0),
                            (cfg.popup_vis_gain - 0.3) / 2.7,
                            SliderId::PopupVisGain,
                            &mut self.controls,
                        );
                    }
                }
                2 => {
                    // ==================== TAB 2: ПОЛНЫЙ ЭКРАН ====================
                    draw_sec(&mut y, "Компоновка и визуализатор");
                    let cur_fs_layout = if cfg.fs_layout == FullscreenLayout::SplitWide {
                        "Сплит (широкий)"
                    } else {
                        "По центру"
                    };
                    draw_select_card(
                        &mut y,
                        20,
                        "Макет полноэкранного режима",
                        "Расположение обложки и блока управления на весь экран",
                        cur_fs_layout,
                        vec![
                            (
                                "Сплит (широкий)",
                                cfg.fs_layout == FullscreenLayout::SplitWide,
                                StudioControl::FsLayout(FullscreenLayout::SplitWide),
                            ),
                            (
                                "По центру",
                                cfg.fs_layout != FullscreenLayout::SplitWide,
                                StudioControl::FsLayout(FullscreenLayout::Centered),
                            ),
                        ],
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        122,
                        "Стиль обложки",
                        "Квадратная обложка, круглая пластинка или конверт с торчащей вращающейся пластинкой (SoundCloud)",
                        cfg.fs_cover_style.label(),
                        FsCoverStyle::ALL
                            .iter()
                            .map(|&s| {
                                (
                                    s.label(),
                                    cfg.fs_cover_style == s,
                                    StudioControl::SetFsCoverStyle(s),
                                )
                            })
                            .collect(),
                        &mut self.controls,
                    );
                    if cfg.fs_cover_style == FsCoverStyle::VinylSleeve {
                        draw_toggle_card(
                            &mut y,
                            "Прятать пластинку на паузе",
                            "При паузе виниловая пластинка плавно заезжает обратно в конверт, а обложка центрируется",
                            cfg.fs_vinyl_retract_on_pause,
                            StudioControl::ToggleFsVinylRetractOnPause,
                            &mut self.controls,
                        );
                    }
                    draw_toggle_card(
                        &mut y,
                        "Свечение полосы прогресса",
                        "Добавляет мягкий неоновый ореол вдоль полосы перемотки в полноэкранном плеере",
                        cfg.fs_progress_glow,
                        StudioControl::ToggleFsProgressGlow,
                        &mut self.controls,
                    );
                    let cur_fs_vis = match cfg.fs_vis_mode {
                        VisualizerMode::Wave => "Горизонт (нить)",
                        VisualizerMode::SilkWaves => "Шёлковые волны",
                        VisualizerMode::Off => "Выкл",
                        _ => "Спектр (столбики)",
                    };
                    draw_select_card(
                        &mut y,
                        21,
                        "Стиль визуализатора",
                        "Симметричные столбики, переплетённые шёлковые волны или светящаяся нить",
                        cur_fs_vis,
                        vec![
                            (
                                "Спектр (столбики)",
                                matches!(
                                    cfg.fs_vis_mode,
                                    VisualizerMode::Mirrored | VisualizerMode::Bars
                                ),
                                StudioControl::FsVisMode(VisualizerMode::Mirrored),
                            ),
                            (
                                "Шёлковые волны",
                                cfg.fs_vis_mode == VisualizerMode::SilkWaves,
                                StudioControl::FsVisMode(VisualizerMode::SilkWaves),
                            ),
                            (
                                "Горизонт (нить)",
                                cfg.fs_vis_mode == VisualizerMode::Wave,
                                StudioControl::FsVisMode(VisualizerMode::Wave),
                            ),
                            (
                                "Выкл",
                                cfg.fs_vis_mode == VisualizerMode::Off,
                                StudioControl::FsVisMode(VisualizerMode::Off),
                            ),
                        ],
                        &mut self.controls,
                    );
                    if cfg.fs_vis_mode != VisualizerMode::Off {
                        draw_slider_card(
                            &mut y,
                            "Высота визуализатора",
                            "Максимальная амплитуда спектра или нити в полноэкранном режиме",
                            &format!("{:.0} px", cfg.fs_vis_height),
                            (cfg.fs_vis_height - 28.0) / 132.0,
                            SliderId::FsVisHeight,
                            &mut self.controls,
                        );
                        draw_slider_card(
                            &mut y,
                            "Сила визуализатора",
                            "Индивидуальное усиление визуализатора в полноэкранном режиме",
                            &format!("{:.0}%", cfg.fs_vis_gain * 100.0),
                            (cfg.fs_vis_gain - 0.3) / 2.7,
                            SliderId::FsVisGain,
                            &mut self.controls,
                        );
                    }

                    draw_sec(&mut y, "Обложка и фон");
                    draw_slider_card(
                        &mut y,
                        "Размер обложки",
                        "Размер квадратной обложки трека в полноэкранном плеере",
                        &format!("{} px", cfg.fs_cover_size),
                        (cfg.fs_cover_size as f32 - 220.0) / 280.0,
                        SliderId::FsCoverSize,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Пульсация фона от баса",
                        "Сила мягкого дыхания градиентного фона в такт низким частотам",
                        &format!("{:.0}%", cfg.fs_bass_pulse * 100.0),
                        cfg.fs_bass_pulse,
                        SliderId::FsBassPulse,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Размытие фона (Acrylic)",
                        "Включает полупрозрачное размытие рабочего стола за полноэкранным плеером",
                        cfg.fs_blur,
                        StudioControl::ToggleFsBlur,
                        &mut self.controls,
                    );
                }
                3 => {
                    // ==================== TAB 3: ЗВУК И АНИМАЦИЯ ====================
                    draw_sec(&mut y, "Общие параметры аудио-анализатора");
                    draw_toggle_card(
                        &mut y,
                        "Захватывать только активный плеер",
                        "Визуализатор слушает только музыку (без Discord, игр и системных звуков)",
                        cfg.vis_capture_active_only,
                        StudioControl::ToggleVisCaptureActiveOnly,
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        33,
                        "На что реагирует визуализатор",
                        "Готовые частотные пресеты: мощный удар на дропах и басах, ритм, вокал или весь спектр",
                        cfg.vis_freq_preset.label(),
                        VisFreqPreset::ALL
                            .iter()
                            .map(|&p| {
                                (
                                    p.label(),
                                    cfg.vis_freq_preset == p,
                                    StudioControl::SetVisFreqPreset(p),
                                )
                            })
                            .collect(),
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Чувствительность к звуку",
                        "Общее усиление реакции всех визуализаторов на громкость трека",
                        &format!("{:.0}%", cfg.vis_sensitivity * 100.0),
                        (cfg.vis_sensitivity - 0.4) / 2.6,
                        SliderId::VisSensitivity,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Плавность движения",
                        "Сглаживание переходов между кадрами (меньше — резче под бит)",
                        &format!("{:.0}%", cfg.vis_smoothing * 100.0),
                        cfg.vis_smoothing / 0.92,
                        SliderId::VisSmoothing,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Нижняя граница частот (Бас)",
                        "С какой части спектра начинается анализ (меньше — больше саб-баса)",
                        &format!("{:.0}%", cfg.vis_low_freq * 100.0),
                        cfg.vis_low_freq / 0.45,
                        SliderId::VisLowFreq,
                        &mut self.controls,
                    );
                    draw_slider_card(
                        &mut y,
                        "Верхняя граница частот (Верха)",
                        "До какой частоты анализируется спектр (меньше — фокус на басах и вокале)",
                        &format!("{:.0}%", cfg.vis_high_freq * 100.0),
                        (cfg.vis_high_freq - 0.20) / 0.80,
                        SliderId::VisHighFreq,
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Физика анимаций (macOS Spring)");
                    let ap_items: Vec<(&'static str, bool, StudioControl)> = AnimationProfile::ALL
                        .iter()
                        .copied()
                        .map(|ap| {
                            (
                                ap.label(),
                                cfg.anim_profile == ap,
                                StudioControl::AnimProfile(ap),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        34,
                        "Профиль анимации",
                        "Характер пружинных переходов при открытии окон и наведении",
                        cfg.anim_profile.label(),
                        ap_items,
                        &mut self.controls,
                    );
                    if cfg.anim_profile != AnimationProfile::Off {
                        draw_slider_card(
                            &mut y,
                            "Скорость отклика",
                            "Общая скорость всех анимаций интерфейса",
                            &format!("{:.0}%", cfg.anim_speed * 100.0),
                            (cfg.anim_speed - 0.5) / 1.5,
                            SliderId::AnimSpeed,
                            &mut self.controls,
                        );
                        draw_slider_card(
                            &mut y,
                            "Упругость (Bounce)",
                            "Сила пружинного отскока при появлении и нажатии кнопок",
                            &format!("{:.0}%", cfg.anim_bounce * 100.0),
                            (cfg.anim_bounce - 0.6) / 1.0,
                            SliderId::AnimBounce,
                            &mut self.controls,
                        );
                    }
                    draw_toggle_card(
                        &mut y,
                        "Живое расширение капсулы при наведении",
                        "Плавный эффект Dynamic Island при наведении курсора на мини-плеер",
                        cfg.hover_expand,
                        StudioControl::ToggleHoverExpand,
                        &mut self.controls,
                    );
                }
                4 => {
                    // ==================== TAB 4: VPN ====================
                    draw_sec(&mut y, "WireGuard / AmneziaWG");
                    draw_toggle_card(
                        &mut y,
                        "Показывать кнопку VPN",
                        "Быстрое включение и выключение туннеля WireGuard / AmneziaWG в один клик",
                        cfg.enable_vpn,
                        StudioControl::ToggleVpn,
                        &mut self.controls,
                    );
                    if cfg.enable_vpn {
                    draw_select_card(
                        &mut y,
                        40,
                        "Расположение кнопки VPN",
                        "Отдельная капсула рядом с плеером или встроенный значок внутри",
                        if cfg.capsule_layout == CapsuleLayout::Split {
                            "Отдельная кнопка"
                        } else {
                            "Внутри плеера"
                        },
                        vec![
                            (
                                "Отдельная кнопка",
                                cfg.capsule_layout == CapsuleLayout::Split,
                                StudioControl::SetCapsuleLayout(CapsuleLayout::Split),
                            ),
                            (
                                "Внутри плеера",
                                cfg.capsule_layout == CapsuleLayout::Unified,
                                StudioControl::SetCapsuleLayout(CapsuleLayout::Unified),
                            ),
                        ],
                        &mut self.controls,
                    );
                    let vb_items: Vec<(&'static str, bool, StudioControl)> = VpnBadgeStyle::ALL
                        .iter()
                        .copied()
                        .map(|vb| {
                            (
                                vb.label(),
                                cfg.vpn_badge_style == vb,
                                StudioControl::SetVpnBadge(vb),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        41,
                        "Вид кнопки VPN",
                        "Комбинация иконки щита, текста статуса и индикатора",
                        cfg.vpn_badge_style.label(),
                        vb_items,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Зелёный фон при включённом VPN",
                        "Подсвечивает капсулу VPN мягким изумрудным оттенком при активном подключении",
                        cfg.vpn_green_bg,
                        StudioControl::ToggleVpnGreenBg,
                        &mut self.controls,
                    );

                    draw_sec(&mut y, "Раздельное туннелирование (WireSock)");

                    // Pick .conf file card directly from Settings UI (no need to edit config.json!)
                    {
                        let conf_desc = if cfg.vpn_conf_path.trim().is_empty() {
                            "Не выбран (автопоиск WireGuard). Для WireSock выберите обычный .conf файл".to_string()
                        } else {
                            cfg.vpn_conf_path.clone()
                        };
                        let text_w = (pw - 16.0 - 14.0 - 130.0 - 12.0).max(80.0);
                        let desc_h = measure_desc_h(&conf_desc, text_w);
                        let ch = (33.0 + desc_h + 13.0).max(60.0);
                        let crc = D2D_RECT_F {
                            left: px,
                            top: y,
                            right: px + pw,
                            bottom: y + ch,
                        };
                        if let Some(ref b) = card_bg_b {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: crc,
                                    radiusX: 6.0,
                                    radiusY: 6.0,
                                },
                                b,
                            );
                        }
                        if let Some(ref br) = card_br_b {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: crc,
                                    radiusX: 6.0,
                                    radiusY: 6.0,
                                },
                                br,
                                1.0,
                                None,
                            );
                        }
                        let btn_cy = crc.top + ch * 0.5;
                        let btn_rc = D2D_RECT_F {
                            left: crc.right - 144.0,
                            top: btn_cy - 15.0,
                            right: crc.right - 14.0,
                            bottom: btn_cy + 15.0,
                        };
                        if let Some(ref tb) = title_b {
                            let tw: Vec<u16> = "Конфиг туннеля (.conf)".encode_utf16().collect();
                            rt.DrawText(
                                &tw,
                                &self.lbl_fmt,
                                &D2D_RECT_F {
                                    left: crc.left + 16.0,
                                    top: crc.top + 11.0,
                                    right: btn_rc.left - 12.0,
                                    bottom: crc.top + 30.0,
                                },
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        if let Some(ref db) = desc_b {
                            let conf_desc = if cfg.vpn_conf_path.trim().is_empty() {
                                "Не выбран (автопоиск WireGuard). Для WireSock выберите обычный .conf файл".to_string()
                            } else {
                                cfg.vpn_conf_path.clone()
                            };
                            let dw: Vec<u16> = conf_desc.encode_utf16().collect();
                            rt.DrawText(
                                &dw,
                                &self.desc_fmt,
                                &D2D_RECT_F {
                                    left: crc.left + 16.0,
                                    top: crc.top + 31.0,
                                    right: btn_rc.left - 12.0,
                                    bottom: crc.bottom - 6.0,
                                },
                                db,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        let bhov = is_hov(btn_rc);
                        if let Ok(bb) = rt.CreateSolidColorBrush(
                            &if bhov {
                                if lt { color(0.88, 0.88, 0.92, 0.99) } else { color(0.24, 0.24, 0.26, 0.99) }
                            } else {
                                if lt { color(0.93, 0.93, 0.96, 0.99) } else { color(0.2275, 0.2275, 0.2275, 0.99) }
                            },
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: btn_rc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &bb,
                            );
                        }
                        if let Some(ref br) = card_br_b {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: btn_rc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                br,
                                1.0,
                                None,
                            );
                        }
                        if let Some(ref tb) = title_b {
                            let bw: Vec<u16> = "Выбрать .conf".encode_utf16().collect();
                            rt.DrawText(
                                &bw,
                                &self.chip_fmt,
                                &btn_rc,
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        self.controls.push((btn_rc, StudioControl::PickVpnConf));
                        y += ch + 6.0;
                    }
                    let sm_items: Vec<(&'static str, bool, StudioControl)> = VpnSplitMode::ALL
                        .iter()
                        .copied()
                        .map(|sm| {
                            (
                                sm.label(),
                                cfg.vpn_split_mode == sm,
                                StudioControl::SetVpnSplitMode(sm),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        42,
                        "Режим раздельного туннелирования",
                        "Требуется установленный WireSock VPN Client и обычный .conf (DisallowedApps / AllowedApps)",
                        cfg.vpn_split_mode.label(),
                        sm_items,
                        &mut self.controls,
                    );

                    if cfg.vpn_split_mode != VpnSplitMode::Off {
                        let rows = ((cfg.vpn_split_apps.len() + 2) / 3).max(1);
                        let card_h = 56.0 + rows as f32 * 36.0 + 12.0;
                        let card_rc = D2D_RECT_F {
                            left: px,
                            top: y,
                            right: px + pw,
                            bottom: y + card_h,
                        };
                        if let Some(ref b) = card_bg_b {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: card_rc,
                                    radiusX: 6.0,
                                    radiusY: 6.0,
                                },
                                b,
                            );
                        }
                        if let Some(ref br) = card_br_b {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: card_rc,
                                    radiusX: 6.0,
                                    radiusY: 6.0,
                                },
                                br,
                                1.0,
                                None,
                            );
                        }
                        if let Some(ref tb) = title_b {
                            let tw: Vec<u16> = "Список приложений (.exe)".encode_utf16().collect();
                            rt.DrawText(
                                &tw,
                                &self.lbl_fmt,
                                &D2D_RECT_F {
                                    left: card_rc.left + 16.0,
                                    top: card_rc.top + 11.0,
                                    right: card_rc.right - 160.0,
                                    bottom: card_rc.top + 30.0,
                                },
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        if let Some(ref db) = desc_b {
                            let hint = if cfg.vpn_split_apps.is_empty() {
                                "Список пуст — нажмите «+ Добавить .exe» справа"
                            } else {
                                "Кликните по приложению ниже, чтобы удалить его из списка"
                            };
                            let dw: Vec<u16> = hint.encode_utf16().collect();
                            rt.DrawText(
                                &dw,
                                &self.desc_fmt,
                                &D2D_RECT_F {
                                    left: card_rc.left + 16.0,
                                    top: card_rc.top + 31.0,
                                    right: card_rc.right - 160.0,
                                    bottom: card_rc.top + 48.0,
                                },
                                db,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        let add_rc = D2D_RECT_F {
                            left: card_rc.right - 144.0,
                            top: card_rc.top + 13.0,
                            right: card_rc.right - 14.0,
                            bottom: card_rc.top + 41.0,
                        };
                        let ahov = is_hov(add_rc);
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &if ahov {
                                color(acc[0], acc[1], acc[2], 0.34)
                            } else {
                                color(acc[0], acc[1], acc[2], 0.22)
                            },
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: add_rc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &ab,
                            );
                        }
                        if let Ok(abr) =
                            rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.78), None)
                        {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: add_rc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &abr,
                                1.0,
                                None,
                            );
                        }
                        if let Some(ref tb) = title_b {
                            let aw: Vec<u16> = "+ Добавить .exe".encode_utf16().collect();
                            rt.DrawText(
                                &aw,
                                &self.chip_fmt,
                                &add_rc,
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        self.controls.push((add_rc, StudioControl::AddVpnSplitApp));

                        let chip_w = (pw - 32.0 - 16.0) / 3.0;
                        for (idx, app_name) in cfg.vpn_split_apps.iter().enumerate() {
                            let r = idx / 3;
                            let c = idx % 3;
                            let cx0 = card_rc.left + 16.0 + c as f32 * (chip_w + 8.0);
                            let cy0 = card_rc.top + 56.0 + r as f32 * 36.0;
                            let crc = D2D_RECT_F {
                                left: cx0,
                                top: cy0,
                                right: cx0 + chip_w,
                                bottom: cy0 + 28.0,
                            };
                            let chov = is_hov(crc);
                            if let Ok(cb) = rt.CreateSolidColorBrush(
                                &if chov {
                                    color(0.90, 0.28, 0.32, 0.25)
                                } else if lt {
                                    color(0.93, 0.93, 0.96, 0.99)
                                } else {
                                    color(0.2275, 0.2275, 0.2275, 0.99)
                                },
                                None,
                            ) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: crc,
                                        radiusX: 5.0,
                                        radiusY: 5.0,
                                    },
                                    &cb,
                                );
                            }
                            if let Some(ref br) = card_br_b {
                                rt.DrawRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: crc,
                                        radiusX: 5.0,
                                        radiusY: 5.0,
                                    },
                                    br,
                                    1.0,
                                    None,
                                );
                            }
                            if let Some(ref tb) = title_b {
                                let lw: Vec<u16> = format!("{}  ×", app_name).encode_utf16().collect();
                                rt.DrawText(
                                    &lw,
                                    &self.chip_fmt,
                                    &crc,
                                    tb,
                                    Default::default(),
                                    Default::default(),
                                );
                            }
                            self.controls
                                .push((crc, StudioControl::RemoveVpnSplitApp(idx)));
                        }
                        y += card_h + 8.0;
                    }
                    }
                }
                5 => {
                    // ==================== TAB 5: СОЧЕТАНИЯ КЛАВИШ ====================
                    draw_toggle_card(
                        &mut y,
                        "Глобальные горячие клавиши",
                        "Позволяют управлять воспроизведением из любых приложений и игр",
                        cfg.enable_hotkeys,
                        StudioControl::ToggleHotkeys,
                        &mut self.controls,
                    );
                    if cfg.enable_hotkeys {
                    y += 4.0;

                    // Unified RustyFiles Keybindings Card (matching user screenshot!)
                    let hks = [
                        ("Пауза / Воспроизведение", &cfg.hk_play_pause, HotkeySlot::PlayPause),
                        ("Следующий трек", &cfg.hk_next, HotkeySlot::Next),
                        ("Предыдущий трек", &cfg.hk_prev, HotkeySlot::Prev),
                        ("Полноэкранный плеер", &cfg.hk_fullscreen, HotkeySlot::Fullscreen),
                        ("Громкость плеера +", &cfg.hk_vol_up, HotkeySlot::VolUp),
                        ("Громкость плеера −", &cfg.hk_vol_down, HotkeySlot::VolDown),
                        ("Выкл / Вкл звук (Mute)", &cfg.hk_vol_mute, HotkeySlot::VolMute),
                        ("Добавить в избранное (Лайк)", &cfg.hk_like, HotkeySlot::Like),
                        ("Перемешивание (Shuffle)", &cfg.hk_shuffle, HotkeySlot::Shuffle),
                        ("Повтор (Repeat)", &cfg.hk_repeat, HotkeySlot::Repeat),
                    ];
                    let hk_desc = "Чтобы изменить сочетание, нажмите на клавишу справа и введите новую комбинацию (Esc — отмена).";
                    let hk_desc_h = measure_desc_h(hk_desc, (pw - 32.0).max(120.0));
                    let header_h = (38.0 + hk_desc_h + 14.0).max(74.0);
                    let row_h = 44.0f32;
                    let card_h = header_h + hks.len() as f32 * row_h + 10.0;
                    let card_rc = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + pw,
                        bottom: y + card_h,
                    };
                    if let Some(ref b) = card_bg_b {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: card_rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            b,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: card_rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            br,
                            1.0,
                            None,
                        );
                    }
                    if let Some(ref tb) = title_b {
                        let hw: Vec<u16> = "Сочетания клавиш".encode_utf16().collect();
                        rt.DrawText(
                            &hw,
                            &self.sec_fmt,
                            &D2D_RECT_F {
                                left: card_rc.left + 16.0,
                                top: card_rc.top + 14.0,
                                right: card_rc.right - 16.0,
                                bottom: card_rc.top + 34.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref db) = desc_b {
                        let dw: Vec<u16> = hk_desc.encode_utf16().collect();
                        rt.DrawText(
                            &dw,
                            &self.desc_fmt,
                            &D2D_RECT_F {
                                left: card_rc.left + 16.0,
                                top: card_rc.top + 36.0,
                                right: card_rc.right - 16.0,
                                bottom: card_rc.top + header_h - 10.0,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawLine(
                            D2D_POINT_2F {
                                x: card_rc.left + 1.0,
                                y: card_rc.top + header_h,
                            },
                            D2D_POINT_2F {
                                x: card_rc.right - 1.0,
                                y: card_rc.top + header_h,
                            },
                            br,
                            1.0,
                            None,
                        );
                    }
                    for (i, (name, val, slot)) in hks.into_iter().enumerate() {
                        let ry = card_rc.top + header_h + 6.0 + i as f32 * row_h;
                        let rcy = ry + row_h * 0.5;
                        if let Some(ref tb) = title_b {
                            let nw: Vec<u16> = name.encode_utf16().collect();
                            rt.DrawText(
                                &nw,
                                &self.lbl_fmt,
                                &D2D_RECT_F {
                                    left: card_rc.left + 18.0,
                                    top: rcy - 9.5,
                                    right: card_rc.right - 170.0,
                                    bottom: rcy + 9.5,
                                },
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        let rec = recording_hk == Some(slot);
                        let key_txt = if rec {
                            "Нажмите клавиши...".to_string()
                        } else {
                            val.clone()
                        };
                        let kw = (key_txt.chars().count() as f32 * 8.0 + 24.0).clamp(90.0, 180.0);
                        let hk_rst_rc = D2D_RECT_F {
                            left: card_rc.right - 38.0,
                            top: rcy - 12.0,
                            right: card_rc.right - 14.0,
                            bottom: rcy + 12.0,
                        };
                        let krc = D2D_RECT_F {
                            left: hk_rst_rc.left - kw - 8.0,
                            top: rcy - 14.0,
                            right: hk_rst_rc.left - 8.0,
                            bottom: rcy + 14.0,
                        };
                        let hrhov = is_hov(hk_rst_rc);
                        if hrhov {
                            if let Ok(rb) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10), None) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT { rect: hk_rst_rc, radiusX: 4.0, radiusY: 4.0 },
                                    &rb,
                                );
                            }
                        }
                        if let Ok(rfg) = rt.CreateSolidColorBrush(
                            &if hrhov { color(1.0, 1.0, 1.0, 0.95) } else { color(0.68, 0.70, 0.76, 0.65) },
                            None,
                        ) {
                            let rw: Vec<u16> = "↺".encode_utf16().collect();
                            rt.DrawText(&rw, &self.chip_fmt, &hk_rst_rc, &rfg, Default::default(), Default::default());
                        }
                        self.controls.push((hk_rst_rc, StudioControl::ResetHotkey(slot)));
                        let khov = is_hov(krc);
                        if let Ok(kb) = rt.CreateSolidColorBrush(
                            &if rec {
                                color(acc[0], acc[1], acc[2], 0.22)
                            } else if khov {
                                if lt { color(0.88, 0.88, 0.92, 0.99) } else { color(0.24, 0.24, 0.26, 0.99) }
                            } else {
                                if lt { color(0.93, 0.93, 0.96, 0.99) } else { color(0.2275, 0.2275, 0.2275, 0.99) }
                            },
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: krc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &kb,
                            );
                        }
                        if let Ok(kbr) = rt.CreateSolidColorBrush(
                            &if rec {
                                color(acc[0], acc[1], acc[2], 0.90)
                            } else {
                                color(1.0, 1.0, 1.0, 0.14)
                            },
                            None,
                        ) {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: krc,
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &kbr,
                                1.0,
                                None,
                            );
                        }
                        if let Some(ref tb) = title_b {
                            let kw_str: Vec<u16> = key_txt.encode_utf16().collect();
                            rt.DrawText(
                                &kw_str,
                                &self.chip_fmt,
                                &krc,
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        self.controls.push((krc, StudioControl::RecordHotkey(slot)));
                    }
                    y += card_h + 10.0;
                    }
                }
                _ => {
                    // ==================== TAB 6: СИСТЕМА И ЭКРАН ====================
                    draw_sec(&mut y, "Монитор и привязка");
                    let mon_cnt = monitor_count.clamp(1, 4);
                    let mon_labels = ["Монитор 1", "Монитор 2", "Монитор 3", "Монитор 4"];
                    let cur_mon_idx = cfg.monitor_index.saturating_sub(1).min(mon_cnt - 1);
                    let mon_items: Vec<(&'static str, bool, StudioControl)> = (0..mon_cnt)
                        .map(|i| {
                            (
                                mon_labels[i],
                                cfg.monitor_index == i + 1,
                                StudioControl::Monitor(i + 1),
                            )
                        })
                        .collect();
                    draw_select_card(
                        &mut y,
                        60,
                        "Целевой монитор",
                        "На каком экране отображается мини-плеер и полноэкранный режим",
                        mon_labels[cur_mon_idx],
                        mon_items,
                        &mut self.controls,
                    );
                    draw_select_card(
                        &mut y,
                        61,
                        "Режим позиционирования",
                        "Привязка к краю экрана или свободное перетаскивание мышью",
                        if cfg.position_mode == PositionMode::Anchor {
                            "Привязка к краю"
                        } else {
                            "Свободный (drag)"
                        },
                        vec![
                            (
                                "Привязка к краю",
                                cfg.position_mode == PositionMode::Anchor,
                                StudioControl::SetPosMode(PositionMode::Anchor),
                            ),
                            (
                                "Свободный (drag)",
                                cfg.position_mode == PositionMode::Free,
                                StudioControl::SetPosMode(PositionMode::Free),
                            ),
                        ],
                        &mut self.controls,
                    );
                    if cfg.position_mode == PositionMode::Free {
                        draw_toggle_card(
                            &mut y,
                            "Зафиксировать позицию",
                            "Блокирует случайное перетаскивание мини-плеера мышью в свободном режиме",
                            cfg.lock_free_position,
                            StudioControl::ToggleLockFreePos,
                            &mut self.controls,
                        );
                    } else {
                        let an_items: Vec<(&'static str, bool, StudioControl)> = AnchorEdge::ALL
                            .iter()
                            .copied()
                            .map(|a| (a.label(), cfg.anchor == a, StudioControl::Anchor(a)))
                            .collect();
                        draw_select_card(
                            &mut y,
                            62,
                            "Точка привязки",
                            "Угол или сторона экрана, от которой отсчитываются отступы",
                            cfg.anchor.label(),
                            an_items,
                            &mut self.controls,
                        );
                        draw_slider_card(
                            &mut y,
                            "Отступ по горизонтали (X)",
                            "Смещение мини-плеера от выбранного края по оси X (0–200 px)",
                            &format!("{} px", cfg.offset_x),
                            (cfg.offset_x as f32 / 200.0).clamp(0.0, 1.0),
                            SliderId::OffsetX,
                            &mut self.controls,
                        );
                        draw_slider_card(
                            &mut y,
                            "Отступ по вертикали (Y)",
                            "Смещение мини-плеера от выбранного края по оси Y (0–80 px)",
                            &format!("{} px", cfg.offset_y),
                            (cfg.offset_y as f32 / 80.0).clamp(0.0, 1.0),
                            SliderId::OffsetY,
                            &mut self.controls,
                        );
                        // Compact 1px Nudge Card (X -1 / X +1 / Y -1 / Y +1)
                        {
                            let nh = 54.0f32;
                            let nrc = D2D_RECT_F {
                                left: px,
                                top: y,
                                right: px + pw,
                                bottom: y + nh,
                            };
                            if nrc.bottom > view_top && nrc.top < view_bottom {
                                if let Some(ref b) = card_bg_b {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT { rect: nrc, radiusX: 6.0, radiusY: 6.0 },
                                        b,
                                    );
                                }
                                if let Some(ref br) = card_br_b {
                                    rt.DrawRoundedRectangle(
                                        &D2D1_ROUNDED_RECT { rect: nrc, radiusX: 6.0, radiusY: 6.0 },
                                        br,
                                        1.0,
                                        None,
                                    );
                                }
                                if let Some(ref tb) = title_b {
                                    let nw: Vec<u16> = "Точная подгонка (±1 px)".encode_utf16().collect();
                                    rt.DrawText(
                                        &nw,
                                        &self.lbl_fmt,
                                        &D2D_RECT_F {
                                            left: nrc.left + 16.0,
                                            top: nrc.top + 17.0,
                                            right: nrc.right - 250.0,
                                            bottom: nrc.bottom - 14.0,
                                        },
                                        tb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                                let btns = [
                                    ("X −1", StudioControl::NudgeOffsetX(-1)),
                                    ("X +1", StudioControl::NudgeOffsetX(1)),
                                    ("Y −1", StudioControl::NudgeOffsetY(-1)),
                                    ("Y +1", StudioControl::NudgeOffsetY(1)),
                                ];
                                let bw = 52.0f32;
                                let gap = 6.0f32;
                                let start_x = nrc.right - 14.0 - (bw * 4.0 + gap * 3.0);
                                let by = nrc.top + (nh - 28.0) * 0.5;
                                for (i, (lbl, ctrl)) in btns.into_iter().enumerate() {
                                    let bx = start_x + i as f32 * (bw + gap);
                                    let brc = D2D_RECT_F {
                                        left: bx,
                                        top: by,
                                        right: bx + bw,
                                        bottom: by + 28.0,
                                    };
                                    if let Ok(bb) = rt.CreateSolidColorBrush(
                                        &if is_hov(brc) {
                                            if lt { color(0.88, 0.88, 0.92, 0.99) } else { color(0.24, 0.24, 0.27, 0.99) }
                                        } else {
                                            if lt { color(0.93, 0.93, 0.96, 0.99) } else { color(0.2275, 0.2275, 0.2275, 0.99) }
                                        },
                                        None,
                                    ) {
                                        rt.FillRoundedRectangle(
                                            &D2D1_ROUNDED_RECT { rect: brc, radiusX: 5.0, radiusY: 5.0 },
                                            &bb,
                                        );
                                    }
                                    if let Some(ref br) = card_br_b {
                                        rt.DrawRoundedRectangle(
                                            &D2D1_ROUNDED_RECT { rect: brc, radiusX: 5.0, radiusY: 5.0 },
                                            br,
                                            1.0,
                                            None,
                                        );
                                    }
                                    if let Some(ref tb) = title_b {
                                        let lw: Vec<u16> = lbl.encode_utf16().collect();
                                        rt.DrawText(&lw, &self.chip_fmt, &brc, tb, Default::default(), Default::default());
                                    }
                                    self.controls.push((brc, ctrl));
                                }
                            }
                            y += nh + 6.0;
                        }
                    }

                    draw_sec(&mut y, "Поведение и автозапуск");
                    draw_toggle_card(
                        &mut y,
                        "Поверх панели задач",
                        "Удерживает мини-плеер поверх панели задач RustyFiles и обычных окон",
                        cfg.force_topmost,
                        StudioControl::ToggleForceTopmost,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Скрывать в полноэкранных играх",
                        "Автоматически прячет мини-плеер, если на том же мониторе открыта игра",
                        cfg.hide_in_fullscreen,
                        StudioControl::ToggleFsHide,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Запускать вместе с Windows",
                        "Добавляет Usagi Island в автозагрузку текущего пользователя",
                        cfg.autostart,
                        StudioControl::ToggleAutostart,
                        &mut self.controls,
                    );
                    draw_toggle_card(
                        &mut y,
                        "Аппаратное ускорение (GPU)",
                        "Рендеринг через Direct3D 11 + DirectComposition (снижает нагрузку на ЦП; нужен перезапуск)",
                        cfg.gpu_acceleration,
                        StudioControl::ToggleGpuAcceleration,
                        &mut self.controls,
                    );
                    {
                        let desc_txt = "Десктоп (Яндекс/Spotify): нажмите «Ярлыки» и перезапустите плеер. Браузер/PWA (SoundCloud): нажмите «Расширение» и загрузите папку в браузер.";
                        let text_w = (pw - 16.0 - 14.0 - 224.0 - 12.0).max(80.0);
                        let desc_h = measure_desc_h(desc_txt, text_w);
                        let ch = (33.0 + desc_h + 13.0).max(66.0);
                        let cr = D2D_RECT_F {
                            left: px,
                            top: y,
                            right: px + pw,
                            bottom: y + ch,
                        };
                        let c_rr = D2D1_ROUNDED_RECT {
                            rect: cr,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        };
                        if let Some(ref cb) = card_bg_b {
                            rt.FillRoundedRectangle(&c_rr, cb);
                        }
                        if let Some(ref cbr) = card_br_b {
                            rt.DrawRoundedRectangle(&c_rr, cbr, 1.0, None);
                        }
                        let btn_cy = cr.top + ch * 0.5;
                        let btn_w = 168.0f32;
                        let btn_h = 28.0f32;
                        let btn_gap = 6.0f32;
                        let btn_rc = D2D_RECT_F {
                            left: cr.right - 14.0 - btn_w,
                            top: btn_cy - btn_h - btn_gap * 0.5,
                            right: cr.right - 14.0,
                            bottom: btn_cy - btn_gap * 0.5,
                        };
                        let ext_rc = D2D_RECT_F {
                            left: cr.right - 14.0 - btn_w,
                            top: btn_cy + btn_gap * 0.5,
                            right: cr.right - 14.0,
                            bottom: btn_cy + btn_gap * 0.5 + btn_h,
                        };
                        for (rc, lbl, ctrl) in [
                            (
                                btn_rc,
                                self.bridge_patch_label.as_deref().unwrap_or("Ярлыки"),
                                StudioControl::PatchDesktopShortcuts,
                            ),
                            (
                                ext_rc,
                                self.bridge_ext_label.as_deref().unwrap_or("Расширение"),
                                StudioControl::OpenExtensionFolder,
                            ),
                        ] {
                            let bhov = is_hov(rc);
                            let bcol = if bhov {
                                color(acc[0], acc[1], acc[2], if lt { 0.16 } else { 0.30 })
                            } else if lt {
                                color(0.95, 0.95, 0.97, 1.0)
                            } else {
                                color(0.2275, 0.2275, 0.2275, 1.0)
                            };
                            let b_rr = D2D1_ROUNDED_RECT {
                                rect: rc,
                                radiusX: 6.0,
                                radiusY: 6.0,
                            };
                            if let Ok(bb) = rt.CreateSolidColorBrush(&bcol, None) {
                                rt.FillRoundedRectangle(&b_rr, &bb);
                            }
                            if let Ok(bbr) = rt.CreateSolidColorBrush(&sbtn_br, None) {
                                rt.DrawRoundedRectangle(&b_rr, &bbr, 1.0, None);
                            }
                            let bw: Vec<u16> = lbl.encode_utf16().collect();
                            if let Some(ref tb) = title_b {
                                rt.DrawText(&bw, &self.chip_fmt, &rc, tb, Default::default(), Default::default());
                            }
                            self.controls.push((rc, ctrl));
                        }
                        let t_w: Vec<u16> = "Интеграция (Лайк, Shuffle, Repeat)".encode_utf16().collect();
                        let d_w: Vec<u16> = desc_txt.encode_utf16().collect();
                        if let Some(ref tb) = title_b {
                            rt.DrawText(
                                &t_w,
                                &self.lbl_fmt,
                                &D2D_RECT_F { left: cr.left + 16.0, top: cr.top + 11.0, right: btn_rc.left - 12.0, bottom: cr.top + 31.0 },
                                tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        if let Some(ref db) = desc_b {
                            rt.DrawText(
                                &d_w,
                                &self.desc_fmt,
                                &D2D_RECT_F { left: cr.left + 16.0, top: cr.top + 33.0, right: btn_rc.left - 12.0, bottom: cr.bottom - 10.0 },
                                db,
                                Default::default(),
                                Default::default(),
                            );
                        }
                        y += ch + 8.0;
                    }
                }
            }
            }

            // Reset this page to defaults card at the bottom of every tab (RustyFiles style)
            if !searching {
            y += 10.0;
            {
                let desc_txt = "Параметры на этой вкладке вернутся к значениям по умолчанию; настройки других страниц не изменятся.";
                let text_w = (pw - 16.0 - 14.0 - 116.0 - 12.0).max(80.0);
                let desc_h = measure_desc_h(desc_txt, text_w);
                let ch = (33.0 + desc_h + 13.0).max(62.0);
                let crc = D2D_RECT_F {
                    left: px,
                    top: y,
                    right: px + pw,
                    bottom: y + ch,
                };
                if crc.bottom > view_top && crc.top < view_bottom {
                    if let Some(ref b) = card_bg_b {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT { rect: crc, radiusX: 6.0, radiusY: 6.0 },
                            b,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT { rect: crc, radiusX: 6.0, radiusY: 6.0 },
                            br,
                            1.0,
                            None,
                        );
                    }
                    let btn_cy = crc.top + ch * 0.5;
                    let btn_rc = D2D_RECT_F {
                        left: crc.right - 126.0,
                        top: btn_cy - 15.0,
                        right: crc.right - 14.0,
                        bottom: btn_cy + 15.0,
                    };
                    if let Some(ref tb) = title_b {
                        let tw: Vec<u16> = "Сбросить эту страницу к значениям по умолчанию"
                            .encode_utf16()
                            .collect();
                        rt.DrawText(
                            &tw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: crc.left + 16.0,
                                top: crc.top + 11.0,
                                right: btn_rc.left - 12.0,
                                bottom: crc.top + 30.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref db) = desc_b {
                        let dw: Vec<u16> = desc_txt.encode_utf16().collect();
                        rt.DrawText(
                            &dw,
                            &self.desc_fmt,
                            &D2D_RECT_F {
                                left: crc.left + 16.0,
                                top: crc.top + 31.0,
                                right: btn_rc.left - 12.0,
                                bottom: crc.bottom - 8.0,
                            },
                            db,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    let bhov = is_hov(btn_rc);
                    if let Ok(bb) = rt.CreateSolidColorBrush(
                        &if bhov {
                            color(0.90, 0.28, 0.32, 0.28)
                        } else if lt {
                            color(0.93, 0.93, 0.96, 1.0)
                        } else {
                            color(0.2275, 0.2275, 0.2275, 1.0)
                        },
                        None,
                    ) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT { rect: btn_rc, radiusX: 5.0, radiusY: 5.0 },
                            &bb,
                        );
                    }
                    if let Some(ref br) = card_br_b {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT { rect: btn_rc, radiusX: 5.0, radiusY: 5.0 },
                            br,
                            1.0,
                            None,
                        );
                    }
                    if let Some(ref tb) = title_b {
                        let bw: Vec<u16> = "Сбросить".encode_utf16().collect();
                        rt.DrawText(&bw, &self.chip_fmt, &btn_rc, tb, Default::default(), Default::default());
                    }
                    self.controls.push((btn_rc, StudioControl::ResetTab(self.active_tab)));
                }
                y += ch + 6.0;
            }
            }

            // Compute max scroll for this tab
            let content_h = (y - start_y) + 16.0;
            let raw_max = (content_h - view_h).max(0.0);
            // Eliminate 1-4px micro-scroll jitter on pages that fit on screen (like Hotkeys!)
            self.max_scroll = if raw_max <= 6.0 { 0.0 } else { raw_max };
            if self.target_scroll_y > self.max_scroll {
                self.target_scroll_y = self.max_scroll;
            }
            if self.scroll_y > self.max_scroll {
                self.scroll_y = self.max_scroll;
            }

            // Subtle WinUI 3 scrollbar thumb on right edge
            if self.max_scroll > 1.0 {
                let sb_h = (view_h * (view_h / content_h)).clamp(32.0, view_h - 16.0);
                let sb_y = view_top + (view_h - sb_h) * (self.scroll_y / self.max_scroll);
                if let Ok(sbb) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.22), None) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: dip_w - 8.0,
                                top: sb_y,
                                right: dip_w - 4.0,
                                bottom: sb_y + sb_h,
                            },
                            radiusX: 2.0,
                            radiusY: 2.0,
                        },
                        &sbb,
                    );
                }
            }

            rt.PopAxisAlignedClip();

            // Floating WinUI 3 Select Dropdown Menu (smooth clip-reveal + slide animation)
            if let Some((anchor, items)) = pending_dropdown {
                let item_h = 32.0f32;
                let full_menu_h = items.len() as f32 * item_h + 8.0;
                let menu_h = (full_menu_h * dd_ease).max(6.0);
                let open_up = anchor.bottom + 4.0 + full_menu_h > dip_h - 8.0;
                let menu_top = if open_up {
                    (anchor.top - 4.0 - menu_h).max(8.0)
                } else {
                    anchor.bottom + 4.0
                };
                let menu_rc = D2D_RECT_F {
                    left: anchor.left,
                    top: menu_top,
                    right: anchor.right,
                    bottom: menu_top + menu_h,
                };
                if let Ok(mbg) = rt.CreateSolidColorBrush(
                    &if lt {
                        color(1.0, 1.0, 1.0, 0.99 * dd_ease)
                    } else {
                        color(0.215, 0.215, 0.215, 0.99 * dd_ease)
                    },
                    None,
                ) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: menu_rc,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &mbg,
                    );
                }
                if let Ok(mbr) = rt.CreateSolidColorBrush(
                    &if lt {
                        color(0.0, 0.0, 0.0, 0.14 * dd_ease)
                    } else {
                        color(1.0, 1.0, 1.0, 0.14 * dd_ease)
                    },
                    None,
                ) {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: menu_rc,
                            radiusX: 6.0,
                            radiusY: 6.0,
                        },
                        &mbr,
                        1.0,
                        None,
                    );
                }
                rt.PushAxisAlignedClip(&menu_rc, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                let slide_y = if open_up {
                    (1.0 - dd_ease) * 10.0
                } else {
                    -(1.0 - dd_ease) * 10.0
                };
                for (idx, (label, is_sel, ctrl)) in items.into_iter().enumerate() {
                    let irc = D2D_RECT_F {
                        left: menu_rc.left + 4.0,
                        top: menu_rc.top + 4.0 + idx as f32 * item_h + slide_y,
                        right: menu_rc.right - 4.0,
                        bottom: menu_rc.top + 4.0 + (idx as f32 + 1.0) * item_h - 2.0 + slide_y,
                    };
                    if is_sel || is_hov(irc) {
                        if let Ok(hb) = rt.CreateSolidColorBrush(
                            &if lt {
                                if is_hov(irc) {
                                    color(0.0, 0.0, 0.0, 0.07)
                                } else {
                                    color(0.0, 0.0, 0.0, 0.04)
                                }
                            } else if is_hov(irc) {
                                color(1.0, 1.0, 1.0, 0.10)
                            } else {
                                color(1.0, 1.0, 1.0, 0.06)
                            },
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: irc,
                                    radiusX: 4.0,
                                    radiusY: 4.0,
                                },
                                &hb,
                            );
                        }
                    }
                    if let Some(ref tb) = title_b {
                        let tw: Vec<u16> = label.encode_utf16().collect();
                        rt.DrawText(
                            &tw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: irc.left + 10.0,
                                top: irc.top + 5.0,
                                right: irc.right - 26.0,
                                bottom: irc.bottom - 3.0,
                            },
                            tb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if is_sel {
                        if let Some(ref vb) = val_b {
                            let cw: Vec<u16> = "✓".encode_utf16().collect();
                            rt.DrawText(
                                &cw,
                                &self.val_fmt,
                                &D2D_RECT_F {
                                    left: irc.right - 24.0,
                                    top: irc.top + 5.0,
                                    right: irc.right - 8.0,
                                    bottom: irc.bottom - 3.0,
                                },
                                vb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                    self.controls.push((irc, ctrl));
                }
                rt.PopAxisAlignedClip();
            }

            if let Ok(rim) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10), None) {
                rt.DrawRoundedRectangle(&win_rr, &rim, 1.0, None);
            }
            self.controls.push((close_rc, StudioControl::Close));
        }

        self.surface.end_and_present(hwnd);
    }
}

pub fn apply_slider_ratio(cfg: &mut AppConfig, id: SliderId, ratio: f32) {
    let r = ratio.clamp(0.0, 1.0);
    match id {
        SliderId::Width => cfg.width = (210.0 + r * 310.0).round() as i32,
        SliderId::Height => cfg.height = (34.0 + r * 30.0).round() as i32,
        SliderId::Radius => cfg.corner_radius = (6.0 + r * 18.0).round(),
        SliderId::Opacity => cfg.opacity = 0.50 + r * 0.50,
        SliderId::BorderOpacity => cfg.border_opacity = r * 0.40,
        SliderId::CoverGlow => cfg.cover_glow_strength = r,
        SliderId::CapsuleGap => cfg.capsule_gap = (2.0 + r * 22.0).round() as i32,
        SliderId::OffsetX => cfg.offset_x = (r * 200.0).round() as i32,
        SliderId::OffsetY => cfg.offset_y = (r * 80.0).round() as i32,
        SliderId::VisSensitivity => cfg.vis_sensitivity = 0.4 + r * 2.6,
        SliderId::MiniVisGain => cfg.mini_vis_gain = 0.3 + r * 2.7,
        SliderId::MiniVisBleedY => cfg.mini_vis_bleed_y = (r * 12.0).round(),
        SliderId::PopupVisGain => cfg.popup_vis_gain = 0.3 + r * 2.7,
        SliderId::FsVisGain => cfg.fs_vis_gain = 0.3 + r * 2.7,
        SliderId::VisLowFreq => {
            cfg.vis_low_freq = (r * 0.45).min(cfg.vis_high_freq - 0.10).max(0.0);
            cfg.vis_freq_preset = VisFreqPreset::Custom;
        }
        SliderId::VisHighFreq => {
            cfg.vis_high_freq = (0.20 + r * 0.80).max(cfg.vis_low_freq + 0.10).min(1.0);
            cfg.vis_freq_preset = VisFreqPreset::Custom;
        }
        SliderId::VisSmoothing => cfg.vis_smoothing = r * 0.92,
        SliderId::PopupVisHeight => cfg.popup_vis_height = (16.0 + r * 104.0).round(),
        SliderId::FsVisHeight => cfg.fs_vis_height = (28.0 + r * 132.0).round(),
        SliderId::VisOpacity => cfg.vis_opacity = 0.25 + r * 0.75,
        SliderId::AnimSpeed => cfg.anim_speed = 0.5 + r * 1.5,
        SliderId::AnimBounce => cfg.anim_bounce = 0.6 + r * 1.0,
        SliderId::FsCoverSize => cfg.fs_cover_size = (220.0 + r * 280.0).round() as i32,
        SliderId::FsBassPulse => cfg.fs_bass_pulse = r,
    }
}
