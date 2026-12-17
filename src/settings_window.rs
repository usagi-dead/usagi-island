use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{D2D1_ELLIPSE, D2D1_ROUNDED_RECT};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::config::{
    AnchorEdge, AnimationProfile, AppConfig, CapsuleLayout, FsVisPlacement, FullscreenLayout,
    PopupAnimDir, PopupLayout, PopupPlacement, PopupVisPlacement, PositionMode,
    TaskbarVisPlacement, VisDirection, VisualStyle, VisualizerMode, VpnBadgeStyle,
};
use crate::render::{color, rect_contains, LayeredSurface};

pub const STUDIO_DIP_W: i32 = 740;
pub const STUDIO_DIP_H: i32 = 570;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    PlayPause,
    Next,
    Prev,
    Fullscreen,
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
    PopupVisPadding,
    VisOpacity,
    VisSensitivity,
    VisSmoothing,
    VisHighFreq,
    FsCoverSize,
    FsBassPulse,
    AnimSpeed,
    AnimBounce,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StudioControl {
    Close,
    DragHeader,
    Tab(usize),
    Preset(VisualStyle),
    SetCapsuleLayout(CapsuleLayout),
    SetVpnBadge(VpnBadgeStyle),
    ToggleSwapOrder,
    SetPopupLayout(PopupLayout),
    TogglePopupFluentCard,
    ToggleShowBorder,
    Monitor(usize),
    Anchor(AnchorEdge),
    NudgeOffsetX(i32),
    NudgeOffsetY(i32),
    ToggleHoverControls,
    Visualizer(VisualizerMode),
    VisDir(VisDirection),
    TaskbarVis(TaskbarVisPlacement),
    PopupVis(PopupVisPlacement),
    FsLayout(FullscreenLayout),
    FsVisMode(VisualizerMode),
    FsVis(FsVisPlacement),
    AnimProfile(AnimationProfile),
    Slider(SliderId, D2D_RECT_F),
    ToggleMedia,
    ToggleProgress,
    ToggleProgressGlow,
    TogglePopupBlur,
    TogglePopupBorder,
    ToggleAutostart,
    TogglePopupVolume,
    SetPopupPlacement(PopupPlacement),
    SetPopupAnimDir(PopupAnimDir),
    ToggleCoverClickPause,
    ToggleWheelSwitch,
    ToggleHideNoMedia,
    ToggleLightTheme,
    ToggleFsBlur,
    ToggleCoverTint,
    ToggleMarquee,
    ToggleHoverExpand,
    ToggleForceTopmost,
    ToggleVpn,
    ToggleVpnGreenBg,
    ToggleFsHide,
    ToggleHotkeys,
    RecordHotkey(HotkeySlot),
    CheckOrInstallUpdate,
    OpenJson,
}

pub struct SettingsStudioRenderer {
    surface: LayeredSurface,
    brand_fmt: IDWriteTextFormat,
    sub_fmt: IDWriteTextFormat,
    nav_fmt: IDWriteTextFormat,
    h1_fmt: IDWriteTextFormat,
    sec_fmt: IDWriteTextFormat,
    lbl_fmt: IDWriteTextFormat,
    val_fmt: IDWriteTextFormat,
    chip_fmt: IDWriteTextFormat,
    pub active_tab: usize,
    pub controls: Vec<(D2D_RECT_F, StudioControl)>,
}

impl SettingsStudioRenderer {
    pub fn new() -> windows::core::Result<Self> {
        let surface = LayeredSurface::new()?;
        let brand_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            15.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let sub_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let nav_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let h1_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            18.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let sec_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            10.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let lbl_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let val_fmt = surface.make_text_format(
            w!("Consolas"),
            12.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            false,
        )?;
        let chip_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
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
            val_fmt,
            chip_fmt,
            active_tab: 0,
            controls: Vec::new(),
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
        win_rect: RECT,
        scale: f32,
        cfg: &AppConfig,
        monitor_count: usize,
        hover_pt: Option<(f32, f32)>,
        recording_hk: Option<HotkeySlot>,
        update_status: &crate::updater::UpdateStatus,
    ) {
        let phys_w = (win_rect.right - win_rect.left).max(1);
        let phys_h = (win_rect.bottom - win_rect.top).max(1);
        let dip_w = phys_w as f32 / scale;
        let dip_h = phys_h as f32 / scale;

        if !self.surface.begin(phys_w, phys_h, scale) {
            return;
        }
        self.controls.clear();
        // RustyFiles macOS-on-Windows palette: #1C1C1E surface + #F25C54 coral accent!
        let acc = [0.949f32, 0.361, 0.329];
        let is_hov = |r: D2D_RECT_F| -> bool {
            hover_pt
                .map(|(hx, hy)| rect_contains(r, hx, hy))
                .unwrap_or(false)
        };

        unsafe {
            let rt = &self.surface.rt;
            let icons = &self.surface.icons;

            let win_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: dip_w - 0.5,
                    bottom: dip_h - 0.5,
                },
                radiusX: 18.0,
                radiusY: 18.0,
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&color(0.110, 0.110, 0.118, 0.98), None) {
                rt.FillRoundedRectangle(&win_rr, &bg);
            }

            let side_w = 196.0f32;
            if let Ok(sb) = rt.CreateSolidColorBrush(&color(0.086, 0.086, 0.094, 0.96), None) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 1.0,
                            top: 1.0,
                            right: side_w,
                            bottom: dip_h - 1.0,
                        },
                        radiusX: 15.0,
                        radiusY: 15.0,
                    },
                    &sb,
                );
            }
            if let Ok(div) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.07), None) {
                rt.DrawLine(
                    D2D_POINT_2F { x: side_w, y: 12.0 },
                    D2D_POINT_2F {
                        x: side_w,
                        y: dip_h - 12.0,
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

            if let Ok(tb) = rt.CreateSolidColorBrush(&color(0.98, 0.99, 1.0, 0.98), None) {
                let w_str: Vec<u16> = "Usagi Studio".encode_utf16().collect();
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
            if let Ok(ab) = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.90), None) {
                let w_str: Vec<u16> = format!("Standalone v{}", crate::updater::CURRENT_VERSION)
                    .encode_utf16()
                    .collect();
                rt.DrawText(
                    &w_str,
                    &self.sub_fmt,
                    &D2D_RECT_F {
                        left: 18.0,
                        top: 36.0,
                        right: side_w - 12.0,
                        bottom: 54.0,
                    },
                    &ab,
                    Default::default(),
                    Default::default(),
                );
            }

            let tabs = [
                "Островок",
                "Позиция и Экран",
                "Большой плеер",
                "Полный экран",
                "Визуализатор",
                "Физика, VPN, Хоткеи",
            ];
            for (idx, t_name) in tabs.iter().enumerate() {
                let ty = 72.0 + idx as f32 * 38.0;
                let trc = D2D_RECT_F {
                    left: 10.0,
                    top: ty,
                    right: side_w - 10.0,
                    bottom: ty + 33.0,
                };
                let on = self.active_tab == idx;
                let hov = is_hov(trc);
                if on || hov {
                    if let Ok(nb) = rt.CreateSolidColorBrush(
                        &if on {
                            color(1.0, 1.0, 1.0, 0.10)
                        } else {
                            color(1.0, 1.0, 1.0, 0.05)
                        },
                        None,
                    ) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: trc,
                                radiusX: 8.0,
                                radiusY: 8.0,
                            },
                            &nb,
                        );
                    }
                }
                if on {
                    if let Ok(bar) =
                        rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 1.0), None)
                    {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: trc.left + 4.0,
                                    top: trc.top + 8.0,
                                    right: trc.left + 7.0,
                                    bottom: trc.bottom - 8.0,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            },
                            &bar,
                        );
                    }
                }
                if let Ok(fg) = rt.CreateSolidColorBrush(
                    &if on {
                        color(1.0, 1.0, 1.0, 0.98)
                    } else {
                        color(0.75, 0.78, 0.85, 0.85)
                    },
                    None,
                ) {
                    let nw: Vec<u16> = t_name.encode_utf16().collect();
                    rt.DrawText(
                        &nw,
                        &self.nav_fmt,
                        &D2D_RECT_F {
                            left: trc.left + 14.0,
                            top: trc.top,
                            right: trc.right - 6.0,
                            bottom: trc.bottom,
                        },
                        &fg,
                        Default::default(),
                        Default::default(),
                    );
                }
                self.controls.push((trc, StudioControl::Tab(idx)));
            }

            let upd_rc = D2D_RECT_F {
                left: 12.0,
                top: dip_h - 84.0,
                right: side_w - 12.0,
                bottom: dip_h - 54.0,
            };
            let (upd_lbl, upd_active) = match update_status {
                crate::updater::UpdateStatus::Idle => ("Проверить обновления".to_string(), false),
                crate::updater::UpdateStatus::Checking => ("Проверка...".to_string(), false),
                crate::updater::UpdateStatus::UpToDate => (
                    format!("Актуальная v{}", crate::updater::CURRENT_VERSION),
                    false,
                ),
                crate::updater::UpdateStatus::Available { version, .. } => {
                    (format!("Обновить до v{}", version), true)
                }
                crate::updater::UpdateStatus::Downloading => ("Загрузка...".to_string(), true),
                crate::updater::UpdateStatus::Error(_) => ("Повторить проверку".to_string(), false),
            };
            let upd_bg = if upd_active {
                color(acc[0], acc[1], acc[2], if is_hov(upd_rc) { 0.36 } else { 0.24 })
            } else {
                color(1.0, 1.0, 1.0, if is_hov(upd_rc) { 0.12 } else { 0.06 })
            };
            if let Ok(ub) = rt.CreateSolidColorBrush(&upd_bg, None) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: upd_rc,
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &ub,
                );
            }
            if let Ok(ufg) = rt.CreateSolidColorBrush(
                &if upd_active {
                    color(1.0, 1.0, 1.0, 0.98)
                } else {
                    color(0.82, 0.85, 0.92, 0.88)
                },
                None,
            ) {
                let uw: Vec<u16> = upd_lbl.encode_utf16().collect();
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

            let json_rc = D2D_RECT_F {
                left: 12.0,
                top: dip_h - 46.0,
                right: side_w - 12.0,
                bottom: dip_h - 16.0,
            };
            if let Ok(jb) = rt.CreateSolidColorBrush(
                &color(1.0, 1.0, 1.0, if is_hov(json_rc) { 0.12 } else { 0.06 }),
                None,
            ) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: json_rc,
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &jb,
                );
            }
            if let Ok(jfg) = rt.CreateSolidColorBrush(&color(0.82, 0.85, 0.92, 0.88), None) {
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

            let close_rc = D2D_RECT_F {
                left: dip_w - 44.0,
                top: 14.0,
                right: dip_w - 14.0,
                bottom: 44.0,
            };
            self.controls.push((close_rc, StudioControl::Close));
            if let Ok(cb) = rt.CreateSolidColorBrush(
                &if is_hov(close_rc) {
                    color(0.92, 0.25, 0.32, 0.65)
                } else {
                    color(1.0, 1.0, 1.0, 0.06)
                },
                None,
            ) {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: close_rc,
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &cb,
                );
            }
            icons.draw_close(rt, close_rc, 14.0, color(1.0, 1.0, 1.0, 0.92));

            let px = side_w + 22.0;
            let pw = dip_w - px - 22.0;
            let col_w = (pw - 16.0) * 0.5;
            let mut y = 18.0f32;

            let draw_page_title = |y_pos: &mut f32, txt: &str| {
                if let Ok(tb) = rt.CreateSolidColorBrush(&color(0.98, 0.99, 1.0, 0.98), None) {
                    let w_str: Vec<u16> = txt.encode_utf16().collect();
                    rt.DrawText(
                        &w_str,
                        &self.h1_fmt,
                        &D2D_RECT_F {
                            left: px,
                            top: *y_pos,
                            right: px + pw - 36.0,
                            bottom: *y_pos + 28.0,
                        },
                        &tb,
                        Default::default(),
                        Default::default(),
                    );
                }
                *y_pos += 36.0;
            };

            let draw_sec = |y_pos: &mut f32, txt: &str| {
                if let Ok(sb) =
                    rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.92), None)
                {
                    let w_str: Vec<u16> = txt.encode_utf16().collect();
                    rt.DrawText(
                        &w_str,
                        &self.sec_fmt,
                        &D2D_RECT_F {
                            left: px,
                            top: *y_pos,
                            right: px + pw,
                            bottom: *y_pos + 16.0,
                        },
                        &sb,
                        Default::default(),
                        Default::default(),
                    );
                }
                *y_pos += 20.0;
            };

            let draw_chip = |rc: D2D_RECT_F, text: &str, active: bool| {
                let hov = is_hov(rc);
                let bg_c = if active {
                    color(acc[0], acc[1], acc[2], 0.25)
                } else if hov {
                    color(1.0, 1.0, 1.0, 0.11)
                } else {
                    color(1.0, 1.0, 1.0, 0.05)
                };
                if let Ok(b) = rt.CreateSolidColorBrush(&bg_c, None) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: rc,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        },
                        &b,
                    );
                }
                let br_c = if active {
                    color(acc[0], acc[1], acc[2], 0.85)
                } else {
                    color(1.0, 1.0, 1.0, 0.09)
                };
                if let Ok(br) = rt.CreateSolidColorBrush(&br_c, None) {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: rc,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        },
                        &br,
                        1.0,
                        None,
                    );
                }
                if let Ok(fg) = rt.CreateSolidColorBrush(
                    &if active {
                        color(1.0, 1.0, 1.0, 0.98)
                    } else {
                        color(0.80, 0.84, 0.90, 0.86)
                    },
                    None,
                ) {
                    let w_str: Vec<u16> = text.encode_utf16().collect();
                    rt.DrawText(
                        &w_str,
                        &self.chip_fmt,
                        &rc,
                        &fg,
                        Default::default(),
                        Default::default(),
                    );
                }
            };

            let lbl_brush = rt.CreateSolidColorBrush(&color(0.90, 0.92, 0.96, 0.94), None).ok();
            let val_brush = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.96), None).ok();
            let trk_brush = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.13), None).ok();
            let fil_brush = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.96), None).ok();

            let draw_slider =
                |sx: f32, sy: f32, sw: f32, name: &str, val_txt: &str, ratio: f32, sid: SliderId| -> (D2D_RECT_F, StudioControl) {
                    if let Some(ref lb) = lbl_brush {
                        let nw: Vec<u16> = name.encode_utf16().collect();
                        rt.DrawText(
                            &nw,
                            &self.lbl_fmt,
                            &D2D_RECT_F {
                                left: sx,
                                top: sy,
                                right: sx + sw * 0.72,
                                bottom: sy + 18.0,
                            },
                            lb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    if let Some(ref vb) = val_brush {
                        let vw: Vec<u16> = val_txt.encode_utf16().collect();
                        rt.DrawText(
                            &vw,
                            &self.val_fmt,
                            &D2D_RECT_F {
                                left: sx + sw * 0.60,
                                top: sy,
                                right: sx + sw,
                                bottom: sy + 18.0,
                            },
                            vb,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    let ty = sy + 24.0;
                    let trc = D2D_RECT_F {
                        left: sx,
                        top: ty,
                        right: sx + sw,
                        bottom: ty + 4.5,
                    };
                    let hit = D2D_RECT_F {
                        left: sx - 4.0,
                        top: ty - 8.0,
                        right: sx + sw + 4.0,
                        bottom: ty + 12.0,
                    };
                    if let Some(ref tb) = trk_brush {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: trc,
                                radiusX: 2.2,
                                radiusY: 2.2,
                            },
                            tb,
                        );
                    }
                    let kx = sx + sw * ratio.clamp(0.0, 1.0);
                    if let Some(ref fb) = fil_brush {
                        if kx > sx + 1.0 {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        left: sx,
                                        top: ty,
                                        right: kx,
                                        bottom: ty + 4.5,
                                    },
                                    radiusX: 2.2,
                                    radiusY: 2.2,
                                },
                                fb,
                            );
                        }
                        // Chunky white macOS Control Center pill thumb (matching RustyFiles screenshot!)
                        if let Ok(white_thumb) =
                            rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.98), None)
                        {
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
                                &white_thumb,
                            );
                        }
                    }
                    (hit, StudioControl::Slider(sid, trc))
                };

            match self.active_tab {
                0 => {
                    // ==================== TAB 0: STYLE & CAPSULE ====================
                    draw_page_title(&mut y, "Стиль и Капсула");

                    draw_sec(&mut y, "ГОТОВЫЕ ВИЗУАЛЬНЫЕ ПРЕСЕТЫ");
                    let cell_w = (pw - 16.0) / 3.0;
                    for (idx, st) in VisualStyle::ALL.iter().copied().enumerate() {
                        let r = idx / 3;
                        let c = idx % 3;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cell_w + 8.0),
                            top: y + r as f32 * 35.0,
                            right: px + c as f32 * (cell_w + 8.0) + cell_w,
                            bottom: y + r as f32 * 35.0 + 29.0,
                        };
                        draw_chip(rc, st.label(), cfg.style == st);
                        self.controls.push((rc, StudioControl::Preset(st)));
                    }
                    y += 78.0;

                    draw_sec(&mut y, "ЭЛЕМЕНТЫ ОСТРОВКА");
                    let r_br = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 28.0,
                    };
                    let r_ct = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 28.0,
                    };
                    draw_chip(
                        r_br,
                        if cfg.show_border {
                            "✓  Рамка капсулы: ВКЛ"
                        } else {
                            "○  Рамка капсулы: ВЫКЛ"
                        },
                        cfg.show_border,
                    );
                    draw_chip(
                        r_ct,
                        if cfg.dynamic_cover_tint {
                            "✓  Цвет под обложку"
                        } else {
                            "○  Цвет под обложку"
                        },
                        cfg.dynamic_cover_tint,
                    );
                    self.controls.push((r_br, StudioControl::ToggleShowBorder));
                    self.controls.push((r_ct, StudioControl::ToggleCoverTint));
                    y += 34.0;

                    let r_pr = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 28.0,
                    };
                    let r_gl = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 28.0,
                    };
                    draw_chip(
                        r_pr,
                        if cfg.show_progress_bar {
                            "✓  Полоса прогресса"
                        } else {
                            "○  Полоса прогресса"
                        },
                        cfg.show_progress_bar,
                    );
                    draw_chip(
                        r_gl,
                        if cfg.progress_glow {
                            "✓  Свечение прогресса"
                        } else {
                            "○  Свечение прогресса"
                        },
                        cfg.progress_glow,
                    );
                    self.controls.push((r_pr, StudioControl::ToggleProgress));
                    self.controls
                        .push((r_gl, StudioControl::ToggleProgressGlow));
                    y += 34.0;

                    let r_mq = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 28.0,
                    };
                    let r_hc = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 28.0,
                    };
                    draw_chip(
                        r_mq,
                        if cfg.marquee_titles {
                            "✓  Бегущая строка"
                        } else {
                            "○  Бегущая строка"
                        },
                        cfg.marquee_titles,
                    );
                    draw_chip(
                        r_hc,
                        if cfg.hover_controls {
                            "✓  Кнопки по ховеру"
                        } else {
                            "○  Кнопки по ховеру"
                        },
                        cfg.hover_controls,
                    );
                    self.controls.push((r_mq, StudioControl::ToggleMarquee));
                    self.controls
                        .push((r_hc, StudioControl::ToggleHoverControls));
                    y += 40.0;

                    draw_sec(&mut y, "МАТЕРИАЛ И ГЕОМЕТРИЯ");
                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Скругление углов",
                        &format!("{:.0} px", cfg.corner_radius),
                        cfg.corner_radius / 26.0,
                        SliderId::Radius,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Плотность фона",
                        &format!("{:.0}%", cfg.opacity * 100.0),
                        (cfg.opacity - 0.35) / 0.65,
                        SliderId::Opacity,
                    ));
                    y += 45.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Яркость рамки",
                        &format!("{:.0}%", cfg.border_opacity * 100.0),
                        cfg.border_opacity / 0.45,
                        SliderId::BorderOpacity,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Отсвет от обложки",
                        &format!("{:.0}%", cfg.cover_glow_strength * 100.0),
                        cfg.cover_glow_strength,
                        SliderId::CoverGlow,
                    ));
                    y += 45.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        pw,
                        "Зазор между плеером и VPN",
                        &format!("{} px", cfg.capsule_gap),
                        cfg.capsule_gap as f32 / 28.0,
                        SliderId::CapsuleGap,
                    ));
                }
                1 => {
                    // ==================== TAB 1: SCREEN, POSITION & CONTROLS ====================
                    draw_page_title(&mut y, "Экран, Позиция и Кнопки");

                    draw_sec(&mut y, "МОНИТОР И ЯКОРЬ");
                    let m_cnt = monitor_count.clamp(1, 4);
                    let mw = (pw - (m_cnt as f32 - 1.0) * 8.0) / m_cnt as f32;
                    for m in 1..=m_cnt {
                        let rc = D2D_RECT_F {
                            left: px + (m - 1) as f32 * (mw + 8.0),
                            top: y,
                            right: px + (m - 1) as f32 * (mw + 8.0) + mw,
                            bottom: y + 29.0,
                        };
                        draw_chip(rc, &format!("Монитор {}", m), cfg.monitor_index == m);
                        self.controls.push((rc, StudioControl::Monitor(m)));
                    }
                    y += 37.0;

                    let cell_w = (pw - 16.0) / 3.0;
                    for (idx, edge) in AnchorEdge::ALL.iter().copied().enumerate() {
                        let r = idx / 3;
                        let c = idx % 3;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cell_w + 8.0),
                            top: y + r as f32 * 33.0,
                            right: px + c as f32 * (cell_w + 8.0) + cell_w,
                            bottom: y + r as f32 * 33.0 + 27.0,
                        };
                        let active =
                            cfg.position_mode == PositionMode::Anchor && cfg.anchor == edge;
                        draw_chip(rc, edge.label(), active);
                        self.controls.push((rc, StudioControl::Anchor(edge)));
                    }
                    y += 76.0;

                    draw_sec(&mut y, "ТОЧНАЯ ПОДГОНКА (СЛАЙДЕРЫ + ПОПИКСЕЛЬНЫЙ СДВИГ)");
                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Ширина плеера",
                        &format!("{} px", cfg.width),
                        (cfg.width - 210) as f32 / 310.0,
                        SliderId::Width,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Высота капсулы",
                        &format!("{} px", cfg.height),
                        (cfg.height - 34) as f32 / 30.0,
                        SliderId::Height,
                    ));
                    y += 46.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Отступ X",
                        &format!("{} px", cfg.offset_x),
                        cfg.offset_x as f32 / 400.0,
                        SliderId::OffsetX,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Отступ Y",
                        &format!("{} px", cfg.offset_y),
                        cfg.offset_y as f32 / 140.0,
                        SliderId::OffsetY,
                    ));
                    y += 40.0;

                    // Micro-nudge -1 / +1 px buttons for X and Y
                    let nw = (col_w - 6.0) * 0.5;
                    let nudges = [
                        (px, "X -1 px", StudioControl::NudgeOffsetX(-1)),
                        (px + nw + 6.0, "X +1 px", StudioControl::NudgeOffsetX(1)),
                        (px + col_w + 16.0, "Y -1 px", StudioControl::NudgeOffsetY(-1)),
                        (
                            px + col_w + 16.0 + nw + 6.0,
                            "Y +1 px",
                            StudioControl::NudgeOffsetY(1),
                        ),
                    ];
                    for (nx, nlbl, nctrl) in nudges {
                        let rc = D2D_RECT_F {
                            left: nx,
                            top: y,
                            right: nx + nw,
                            bottom: y + 24.0,
                        };
                        draw_chip(rc, nlbl, false);
                        self.controls.push((rc, nctrl));
                    }
                    y += 38.0;

                    draw_sec(&mut y, "КНОПКИ УПРАВЛЕНИЯ И ПОВЕДЕНИЕ");
                    let toggles = [
                        (
                            "Пауза по клику на обложку в мини-плеере",
                            cfg.cover_click_play_pause,
                            StudioControl::ToggleCoverClickPause,
                        ),
                        (
                            "Колёсико мыши переключает треки на мини-плеере",
                            cfg.wheel_switch_track,
                            StudioControl::ToggleWheelSwitch,
                        ),
                        (
                            "Скрывать мини-плеер при отсутствии медиа",
                            cfg.hide_when_no_media,
                            StudioControl::ToggleHideNoMedia,
                        ),
                        (
                            "Всегда поверх RustyFiles",
                            cfg.force_topmost,
                            StudioControl::ToggleForceTopmost,
                        ),
                        (
                            "Скрывать в полноэкранных играх",
                            cfg.hide_in_fullscreen,
                            StudioControl::ToggleFsHide,
                        ),
                        (
                            "Автозапуск вместе с Windows",
                            cfg.autostart,
                            StudioControl::ToggleAutostart,
                        ),
                    ];
                    for (lbl, on, ctrl) in toggles {
                        let rc = D2D_RECT_F {
                            left: px,
                            top: y,
                            right: px + pw,
                            bottom: y + 26.0,
                        };
                        draw_chip(
                            rc,
                            &format!("{}  {}", if on { "✓" } else { "○" }, lbl),
                            on,
                        );
                        self.controls.push((rc, ctrl));
                        y += 30.0;
                    }
                }
                2 => {
                    // ==================== TAB 2: POPUP PLAYER ====================
                    draw_page_title(&mut y, "Большой плеер (Popup)");

                    draw_sec(&mut y, "МАКЕТ ВСПЛЫВАЮЩЕГО ПЛЕЕРА");
                    let r_wh = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 32.0,
                    };
                    let r_ap = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 32.0,
                    };
                    draw_chip(
                        r_wh,
                        "Windhawk Card (слева)",
                        cfg.popup_layout == PopupLayout::WindhawkCard,
                    );
                    draw_chip(
                        r_ap,
                        "Apple Centered (по центру)",
                        cfg.popup_layout == PopupLayout::AppleCentered,
                    );
                    self.controls
                        .push((r_wh, StudioControl::SetPopupLayout(PopupLayout::WindhawkCard)));
                    self.controls.push((
                        r_ap,
                        StudioControl::SetPopupLayout(PopupLayout::AppleCentered),
                    ));
                    y += 46.0;

                    draw_sec(&mut y, "МЕСТО ПОЯВЛЕНИЯ ПОПАПА");
                    let cw4 = (pw - 18.0) / 4.0;
                    for (idx, pp) in PopupPlacement::ALL.iter().copied().enumerate() {
                        let r = idx / 4;
                        let c = idx % 4;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cw4 + 6.0),
                            top: y + r as f32 * 30.0,
                            right: px + c as f32 * (cw4 + 6.0) + cw4,
                            bottom: y + r as f32 * 30.0 + 25.0,
                        };
                        draw_chip(rc, pp.label(), cfg.popup_placement == pp);
                        self.controls.push((rc, StudioControl::SetPopupPlacement(pp)));
                    }
                    y += 66.0;

                    draw_sec(&mut y, "НАПРАВЛЕНИЕ АНИМАЦИИ ПОЯВЛЕНИЯ");
                    let cw3 = (pw - 16.0) / 3.0;
                    for (idx, pd) in PopupAnimDir::ALL.iter().copied().enumerate() {
                        let r = idx / 3;
                        let c = idx % 3;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cw3 + 8.0),
                            top: y + r as f32 * 29.0,
                            right: px + c as f32 * (cw3 + 8.0) + cw3,
                            bottom: y + r as f32 * 29.0 + 24.0,
                        };
                        draw_chip(rc, pd.label(), cfg.popup_anim_dir == pd);
                        self.controls.push((rc, StudioControl::SetPopupAnimDir(pd)));
                    }
                    y += 64.0;

                    draw_sec(&mut y, "ОФОРМЛЕНИЕ, РАЗМЫТИЕ И ГРОМКОСТЬ");
                    let pop_items = [
                        (
                            "Внутренняя Fluent-карточка",
                            cfg.popup_fluent_card,
                            StudioControl::TogglePopupFluentCard,
                        ),
                        (
                            "Размытие фона попапа (Acrylic Blur)",
                            cfg.popup_blur,
                            StudioControl::TogglePopupBlur,
                        ),
                        (
                            "Обводка большого плеера",
                            cfg.popup_border,
                            StudioControl::TogglePopupBorder,
                        ),
                        (
                            "Громкость приложения (SoundCloud / Яндекс)",
                            cfg.popup_show_volume,
                            StudioControl::TogglePopupVolume,
                        ),
                        (
                            "Свечение полосы прогресса",
                            cfg.progress_glow,
                            StudioControl::ToggleProgressGlow,
                        ),
                    ];
                    for (i, (lbl, on, ctrl)) in pop_items.into_iter().enumerate() {
                        let r = i / 2;
                        let c = i % 2;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (col_w + 16.0),
                            top: y + r as f32 * 31.0,
                            right: px + c as f32 * (col_w + 16.0) + col_w,
                            bottom: y + r as f32 * 31.0 + 26.0,
                        };
                        draw_chip(
                            rc,
                            &format!("{}  {}", if on { "✓" } else { "○" }, lbl),
                            on,
                        );
                        self.controls.push((rc, ctrl));
                    }
                }
                4 => {
                    // ==================== TAB 4: VISUALIZER ====================
                    draw_page_title(&mut y, "Аудио-Визуализатор (WASAPI)");

                    draw_sec(&mut y, "СТИЛЬ И НАПРАВЛЕНИЕ СПЕКТРА");
                    let vw = (pw - 24.0) / 4.0;
                    for (i, vm) in VisualizerMode::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (vw + 8.0),
                            top: y,
                            right: px + i as f32 * (vw + 8.0) + vw,
                            bottom: y + 27.0,
                        };
                        draw_chip(rc, vm.label(), cfg.visualizer_mode == vm);
                        self.controls.push((rc, StudioControl::Visualizer(vm)));
                    }
                    y += 33.0;

                    let cw3 = (pw - 16.0) / 3.0;
                    for (i, vd) in VisDirection::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (cw3 + 8.0),
                            top: y,
                            right: px + i as f32 * (cw3 + 8.0) + cw3,
                            bottom: y + 26.0,
                        };
                        draw_chip(rc, vd.label(), cfg.vis_direction == vd);
                        self.controls.push((rc, StudioControl::VisDir(vd)));
                    }
                    y += 36.0;

                    draw_sec(&mut y, "РАСПОЛОЖЕНИЕ НА ПАНЕЛИ ЗАДАЧ");
                    for (idx, tp) in TaskbarVisPlacement::ALL.iter().copied().enumerate() {
                        let r = idx / 3;
                        let c = idx % 3;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cw3 + 8.0),
                            top: y + r as f32 * 31.0,
                            right: px + c as f32 * (cw3 + 8.0) + cw3,
                            bottom: y + r as f32 * 31.0 + 26.0,
                        };
                        draw_chip(rc, tp.label(), cfg.taskbar_vis_placement == tp);
                        self.controls.push((rc, StudioControl::TaskbarVis(tp)));
                    }
                    y += 70.0;

                    draw_sec(&mut y, "РАСПОЛОЖЕНИЕ В БОЛЬШОМ ПЛЕЕРЕ (POPUP)");
                    for (idx, pp) in PopupVisPlacement::ALL.iter().copied().enumerate() {
                        let r = idx / 3;
                        let c = idx % 3;
                        let rc = D2D_RECT_F {
                            left: px + c as f32 * (cw3 + 8.0),
                            top: y + r as f32 * 31.0,
                            right: px + c as f32 * (cw3 + 8.0) + cw3,
                            bottom: y + r as f32 * 31.0 + 26.0,
                        };
                        draw_chip(rc, pp.label(), cfg.popup_vis_placement == pp);
                        self.controls.push((rc, StudioControl::PopupVis(pp)));
                    }
                    y += 72.0;

                    draw_sec(&mut y, "ТОНКАЯ НАСТРОЙКА (ПЛАВНОСТЬ, ЧАСТОТЫ, ОТСТУП)");
                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Плавность (Smoothing)",
                        &format!("{:.0}%", cfg.vis_smoothing * 100.0),
                        (cfg.vis_smoothing - 0.15) / 0.79,
                        SliderId::VisSmoothing,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Охват частот (Бас..ВЧ)",
                        &format!("{:.0}%", cfg.vis_high_freq * 100.0),
                        (cfg.vis_high_freq - 0.20) / 0.80,
                        SliderId::VisHighFreq,
                    ));
                    y += 42.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Чувствительность",
                        &format!("{:.0}%", cfg.vis_sensitivity * 100.0),
                        (cfg.vis_sensitivity - 0.5) / 1.7,
                        SliderId::VisSensitivity,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Отступ внутри фото",
                        &format!("{:.0} px", cfg.popup_vis_padding),
                        cfg.popup_vis_padding / 24.0,
                        SliderId::PopupVisPadding,
                    ));
                }
                3 => {
                    // ==================== TAB 3: FULLSCREEN PLAYER ====================
                    draw_page_title(&mut y, "Полноэкранный плеер");

                    draw_sec(&mut y, "МАКЕТ ПОЛНОЭКРАННОГО РЕЖИМА");
                    let cw3 = (pw - 16.0) / 3.0;
                    for (i, fl) in FullscreenLayout::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (cw3 + 8.0),
                            top: y,
                            right: px + i as f32 * (cw3 + 8.0) + cw3,
                            bottom: y + 32.0,
                        };
                        draw_chip(rc, fl.label(), cfg.fs_layout == fl);
                        self.controls.push((rc, StudioControl::FsLayout(fl)));
                    }
                    y += 46.0;

                    draw_sec(&mut y, "СТИЛЬ И РАСПОЛОЖЕНИЕ СПЕКТРА В ПОЛНОМ ЭКРАНЕ");
                    let fw = (pw - 24.0) / 4.0;
                    for (i, vm) in VisualizerMode::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (fw + 8.0),
                            top: y,
                            right: px + i as f32 * (fw + 8.0) + fw,
                            bottom: y + 28.0,
                        };
                        draw_chip(rc, vm.label(), cfg.fs_vis_mode == vm);
                        self.controls.push((rc, StudioControl::FsVisMode(vm)));
                    }
                    y += 35.0;

                    for (i, fv) in FsVisPlacement::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (fw + 8.0),
                            top: y,
                            right: px + i as f32 * (fw + 8.0) + fw,
                            bottom: y + 28.0,
                        };
                        draw_chip(rc, fv.label(), cfg.fs_vis_placement == fv);
                        self.controls.push((rc, StudioControl::FsVis(fv)));
                    }
                    y += 40.0;

                    draw_sec(&mut y, "РАЗМЕР ОБЛОЖКИ И РЕАКЦИЯ ФОНА НА БАС");
                    self.controls.push(draw_slider(
                        px,
                        y,
                        pw,
                        "Размер обложки в полном экране",
                        &format!("{} px", cfg.fs_cover_size),
                        (cfg.fs_cover_size - 180) as f32 / 280.0,
                        SliderId::FsCoverSize,
                    ));
                    y += 50.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        pw,
                        "Сила пульсации фона от баса",
                        &format!("{:.0}%", cfg.fs_bass_pulse * 100.0),
                        cfg.fs_bass_pulse / 1.5,
                        SliderId::FsBassPulse,
                    ));
                    y += 50.0;

                    let r_fsb = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 29.0,
                    };
                    let r_lt = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 29.0,
                    };
                    draw_chip(
                        r_fsb,
                        if cfg.fs_blur {
                            "✓  Размытие фона (Acrylic)"
                        } else {
                            "○  Размытие фона (Acrylic)"
                        },
                        cfg.fs_blur,
                    );
                    draw_chip(
                        r_lt,
                        if cfg.light_theme {
                            "Тема RustyFiles: Светлая (#F5F5F7)"
                        } else {
                            "Тема RustyFiles: Тёмная (#1C1C1E)"
                        },
                        cfg.light_theme,
                    );
                    self.controls.push((r_fsb, StudioControl::ToggleFsBlur));
                    self.controls.push((r_lt, StudioControl::ToggleLightTheme));
                }
                _ => {
                    // ==================== TAB 5: MACOS PHYSICS, VPN & HOTKEYS ====================
                    draw_page_title(&mut y, "Физика macOS, VPN и Хоткеи");

                    draw_sec(&mut y, "ФИЗИКА АНИМАЦИЙ (MACOS SPRING)");
                    let aw = (pw - 24.0) / 4.0;
                    for (i, ap) in AnimationProfile::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (aw + 8.0),
                            top: y,
                            right: px + i as f32 * (aw + 8.0) + aw,
                            bottom: y + 29.0,
                        };
                        draw_chip(rc, ap.label(), cfg.anim_profile == ap);
                        self.controls.push((rc, StudioControl::AnimProfile(ap)));
                    }
                    y += 38.0;

                    self.controls.push(draw_slider(
                        px,
                        y,
                        col_w,
                        "Скорость отклика",
                        &format!("{:.0}%", cfg.anim_speed * 100.0),
                        (cfg.anim_speed - 0.5) / 1.5,
                        SliderId::AnimSpeed,
                    ));
                    self.controls.push(draw_slider(
                        px + col_w + 16.0,
                        y,
                        col_w,
                        "Упругость (Bounce)",
                        &format!("{:.0}%", cfg.anim_bounce * 100.0),
                        (cfg.anim_bounce - 0.6) / 1.0,
                        SliderId::AnimBounce,
                    ));
                    y += 46.0;

                    let r_he = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + pw,
                        bottom: y + 28.0,
                    };
                    draw_chip(
                        r_he,
                        if cfg.hover_expand {
                            "✓  Живое расширение капсулы при наведении (Dynamic Island)"
                        } else {
                            "○  Живое расширение капсулы при наведении (Dynamic Island)"
                        },
                        cfg.hover_expand,
                    );
                    self.controls.push((r_he, StudioControl::ToggleHoverExpand));
                    y += 38.0;

                    draw_sec(&mut y, "КНОПКА WIREGUARD / AMNEZIAWG VPN");
                    let r_vpn = D2D_RECT_F {
                        left: px,
                        top: y,
                        right: px + col_w,
                        bottom: y + 27.0,
                    };
                    let r_split = D2D_RECT_F {
                        left: px + col_w + 16.0,
                        top: y,
                        right: px + pw,
                        bottom: y + 27.0,
                    };
                    draw_chip(
                        r_vpn,
                        if cfg.enable_vpn {
                            "✓  Кнопка VPN: ВКЛ"
                        } else {
                            "○  Кнопка VPN: ВЫКЛ"
                        },
                        cfg.enable_vpn,
                    );
                    draw_chip(
                        r_split,
                        if cfg.capsule_layout == CapsuleLayout::Split {
                            "Режим: Отдельная кнопка"
                        } else {
                            "Режим: Внутри плеера"
                        },
                        cfg.capsule_layout == CapsuleLayout::Split,
                    );
                    self.controls.push((r_vpn, StudioControl::ToggleVpn));
                    self.controls.push((
                        r_split,
                        StudioControl::SetCapsuleLayout(
                            if cfg.capsule_layout == CapsuleLayout::Split {
                                CapsuleLayout::Unified
                            } else {
                                CapsuleLayout::Split
                            },
                        ),
                    ));
                    y += 40.0;
                    let r_vbg = D2D_RECT_F {
                        left: r_vpn.left,
                        top: y,
                        right: r_split.right,
                        bottom: y + 32.0,
                    };
                    draw_chip(
                        r_vbg,
                        if cfg.vpn_green_bg {
                            "✓  Зелёный фон при включённом VPN"
                        } else {
                            "○  Зелёный фон при включённом VPN: ВЫКЛ"
                        },
                        cfg.vpn_green_bg,
                    );
                    self.controls.push((r_vbg, StudioControl::ToggleVpnGreenBg));
                    y += 40.0;
                    y += 33.0;

                    let vw4 = (pw - 18.0) / 4.0;
                    for (i, vb) in VpnBadgeStyle::ALL.iter().copied().enumerate() {
                        let rc = D2D_RECT_F {
                            left: px + i as f32 * (vw4 + 6.0),
                            top: y,
                            right: px + i as f32 * (vw4 + 6.0) + vw4,
                            bottom: y + 26.0,
                        };
                        draw_chip(rc, vb.label(), cfg.vpn_badge_style == vb);
                        self.controls.push((rc, StudioControl::SetVpnBadge(vb)));
                    }
                    y += 36.0;

                    draw_sec(&mut y, "ГЛОБАЛЬНЫЕ ГОРЯЧИЕ КЛАВИШИ (КЛИКНИ ДЛЯ ЗАПИСИ)");
                    let hk_on_rc = D2D_RECT_F {
                        left: px + pw - 104.0,
                        top: y - 22.0,
                        right: px + pw,
                        bottom: y - 2.0,
                    };
                    draw_chip(
                        hk_on_rc,
                        if cfg.enable_hotkeys {
                            "Хоткеи: ВКЛ"
                        } else {
                            "Хоткеи: ВЫКЛ"
                        },
                        cfg.enable_hotkeys,
                    );
                    self.controls.push((hk_on_rc, StudioControl::ToggleHotkeys));

                    let hks = [
                        ("Пауза / Плей", &cfg.hk_play_pause, HotkeySlot::PlayPause),
                        ("След. трек", &cfg.hk_next, HotkeySlot::Next),
                        ("Пред. трек", &cfg.hk_prev, HotkeySlot::Prev),
                        ("Полный экран", &cfg.hk_fullscreen, HotkeySlot::Fullscreen),
                    ];
                    for (i, (name, val, slot)) in hks.into_iter().enumerate() {
                        let r = i / 2;
                        let c = i % 2;
                        let hx = px + c as f32 * (col_w + 16.0);
                        let hy = y + r as f32 * 33.0;
                        let rc = D2D_RECT_F {
                            left: hx,
                            top: hy,
                            right: hx + col_w,
                            bottom: hy + 28.0,
                        };
                        let rec = recording_hk == Some(slot);
                        let label = if rec {
                            format!("{}: [ Нажми... ]", name)
                        } else {
                            format!("{}: {}", name, val)
                        };
                        draw_chip(rc, &label, rec);
                        self.controls.push((rc, StudioControl::RecordHotkey(slot)));
                    }
                }
            }

            if let Ok(rim) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.12), None) {
                rt.DrawRoundedRectangle(&win_rr, &rim, 1.0, None);
            }
        }

        self.surface.end_and_present(hwnd);
    }
}

pub fn apply_slider_ratio(cfg: &mut AppConfig, id: SliderId, ratio: f32) {
    let r = ratio.clamp(0.0, 1.0);
    match id {
        SliderId::Width => cfg.width = (210.0 + r * 310.0).round() as i32,
        SliderId::Height => cfg.height = (34.0 + r * 30.0).round() as i32,
        SliderId::Radius => cfg.corner_radius = (r * 26.0).round(),
        SliderId::Opacity => cfg.opacity = ((0.35 + r * 0.65) * 100.0).round() / 100.0,
        SliderId::BorderOpacity => cfg.border_opacity = ((r * 0.45) * 100.0).round() / 100.0,
        SliderId::CoverGlow => cfg.cover_glow_strength = (r * 100.0).round() / 100.0,
        SliderId::CapsuleGap => cfg.capsule_gap = (r * 28.0).round() as i32,
        SliderId::OffsetX => cfg.offset_x = (r * 400.0).round() as i32,
        SliderId::OffsetY => cfg.offset_y = (r * 140.0).round() as i32,
        SliderId::PopupVisPadding => cfg.popup_vis_padding = (r * 24.0).round(),
        SliderId::VisOpacity => cfg.vis_opacity = ((0.15 + r * 0.85) * 100.0).round() / 100.0,
        SliderId::VisSensitivity => {
            cfg.vis_sensitivity = ((0.5 + r * 1.7) * 100.0).round() / 100.0
        }
        SliderId::VisSmoothing => {
            cfg.vis_smoothing = ((0.15 + r * 0.79) * 100.0).round() / 100.0
        }
        SliderId::VisHighFreq => {
            cfg.vis_high_freq = ((0.20 + r * 0.80) * 100.0).round() / 100.0
        }
        SliderId::FsCoverSize => cfg.fs_cover_size = (180.0 + r * 280.0).round() as i32,
        SliderId::FsBassPulse => cfg.fs_bass_pulse = ((r * 1.5) * 100.0).round() / 100.0,
        SliderId::AnimSpeed => cfg.anim_speed = ((0.5 + r * 1.5) * 100.0).round() / 100.0,
        SliderId::AnimBounce => cfg.anim_bounce = ((0.6 + r * 1.0) * 100.0).round() / 100.0,
    }
}
