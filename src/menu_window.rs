use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};

use crate::config::AppConfig;
use crate::look::{self, tr};
use crate::render::{color, rect_contains, LayeredSurface};

pub const MENU_DIP_W: i32 = 248;
pub const MENU_DIP_H: i32 = 274;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    OpenStudio,
    OpenPopup,
    OpenFullscreen,
    ToggleHoverControls,
    ToggleVpn,
    OpenConfig,
    Exit,
}

pub struct ContextMenuRenderer {
    surface: LayeredSurface,
    item_fmt: IDWriteTextFormat,
    item_bold_fmt: IDWriteTextFormat,
    applied_font: String,
    applied_pct: i32,
    pub items: Vec<(D2D_RECT_F, MenuAction)>,
}

impl ContextMenuRenderer {
    pub fn new() -> windows::core::Result<Self> {
        let surface = LayeredSurface::new()?;
        let item_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let item_bold_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;

        Ok(Self {
            surface,
            item_fmt,
            item_bold_fmt,
            applied_font: "Segoe UI Variable Display".into(),
            applied_pct: 100,
            items: Vec::new(),
        })
    }

    fn sync_typography(&mut self, font: &str, pct: i32) {
        if self.applied_font == font && self.applied_pct == pct {
            return;
        }
        let k = (pct as f32 / 100.0).clamp(0.82, 1.25);
        let wide: Vec<u16> = font.encode_utf16().chain(std::iter::once(0)).collect();
        let fam = PCWSTR(wide.as_ptr());
        if let (Ok(f1), Ok(f2)) = (
            self.surface.make_text_format(
                fam,
                12.5 * k,
                DWRITE_FONT_WEIGHT_MEDIUM,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                true,
            ),
            self.surface.make_text_format(
                fam,
                12.5 * k,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                true,
            ),
        ) {
            self.item_fmt = f1;
            self.item_bold_fmt = f2;
            self.applied_font = font.to_string();
            self.applied_pct = pct;
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<MenuAction> {
        for &(rc, act) in &self.items {
            if rect_contains(rc, x, y) {
                return Some(act);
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
        vpn_connected: bool,
        hover_pt: Option<(f32, f32)>,
    ) {
        let lk = look::now();
        self.sync_typography(&lk.font, lk.text_percent);
        let lt = if lk.from_host {
            lk.theme.is_light()
        } else {
            cfg.light_theme
        };

        let phys_w = (win_rect.right - win_rect.left).max(1);
        let phys_h = (win_rect.bottom - win_rect.top).max(1);
        let dip_w = phys_w as f32 / scale;
        let dip_h = phys_h as f32 / scale;

        if !self.surface.begin(phys_w, phys_h, scale) {
            return;
        }
        self.items.clear();

        let is_hov = |r: D2D_RECT_F| -> bool {
            hover_pt
                .map(|(hx, hy)| rect_contains(r, hx, hy))
                .unwrap_or(false)
        };

        unsafe {
            let rt = &self.surface.rt;
            let factory = &self.surface.d2d_factory;
            let icons = &self.surface.icons;

            let card = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: dip_w - 0.5,
                    bottom: dip_h - 0.5,
                },
                radiusX: 8.0,
                radiusY: 8.0,
            };
            let bg_c = if lk.from_host {
                if lk.theme.is_black() {
                    color(0.0, 0.0, 0.0, 0.98)
                } else {
                    let mut c = lk.card.d2d();
                    c.a = c.a.max(0.86);
                    c
                }
            } else if lt {
                color(0.961, 0.961, 0.969, 0.92)
            } else {
                color(0.110, 0.110, 0.118, 0.88)
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&bg_c, None) {
                rt.FillRoundedRectangle(&card, &bg);
            }
            let border_c = if lk.from_host {
                lk.border.d2d()
            } else if lt {
                color(0.0, 0.0, 0.0, 0.12)
            } else {
                color(1.0, 1.0, 1.0, 0.10)
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&border_c, None) {
                rt.DrawRoundedRectangle(&card, &br, 1.0, None);
            }

            let pad = 6.0f32;
            let row_h = 32.0f32;
            let mut y = 8.0f32;

            enum Entry<'a> {
                Item(&'a str, MenuAction, bool, bool),
                Sep,
            }

            let entries = [
                Entry::Item(
                    tr("Настройки (Usagi Studio)", "Settings (Usagi Studio)"),
                    MenuAction::OpenStudio,
                    false,
                    false,
                ),
                Entry::Item(
                    tr("Всплывающий плеер", "Expanded Player"),
                    MenuAction::OpenPopup,
                    false,
                    false,
                ),
                Entry::Item(
                    tr("Полноэкранный плеер", "Fullscreen Player"),
                    MenuAction::OpenFullscreen,
                    false,
                    false,
                ),
                Entry::Sep,
                Entry::Item(
                    if cfg.hover_controls {
                        tr("✓  Кнопки по ховеру", "✓  Hover controls")
                    } else {
                        tr("Кнопки по ховеру", "Hover controls")
                    },
                    MenuAction::ToggleHoverControls,
                    cfg.hover_controls,
                    false,
                ),
                Entry::Item(
                    if vpn_connected {
                        tr("Отключить VPN", "Disconnect VPN")
                    } else {
                        tr("Подключить VPN", "Connect VPN")
                    },
                    MenuAction::ToggleVpn,
                    vpn_connected,
                    false,
                ),
                Entry::Sep,
                Entry::Item(
                    tr("Открыть config.json", "Open config.json"),
                    MenuAction::OpenConfig,
                    false,
                    false,
                ),
                Entry::Item(tr("Выход", "Exit"), MenuAction::Exit, false, true),
            ];

            let div_c = if lk.from_host {
                lk.divider.d2d()
            } else if lt {
                color(0.0, 0.0, 0.0, 0.09)
            } else {
                color(1.0, 1.0, 1.0, 0.08)
            };

            for entry in entries {
                match entry {
                    Entry::Sep => {
                        y += 4.0;
                        if let Ok(div) = rt.CreateSolidColorBrush(&div_c, None) {
                            rt.DrawLine(
                                D2D_POINT_2F { x: 14.0, y },
                                D2D_POINT_2F {
                                    x: dip_w - 14.0,
                                    y,
                                },
                                &div,
                                1.0,
                                None,
                            );
                        }
                        y += 5.0;
                    }
                    Entry::Item(label, action, active, danger) => {
                        let rc = D2D_RECT_F {
                            left: pad,
                            top: y,
                            right: dip_w - pad,
                            bottom: y + row_h,
                        };
                        let hov = is_hov(rc);
                        if hov {
                            let h_bg = if danger {
                                color(0.92, 0.24, 0.30, if lt { 0.18 } else { 0.28 })
                            } else if lk.from_host {
                                lk.hover.d2d()
                            } else if lt {
                                color(0.0, 0.0, 0.0, 0.06)
                            } else {
                                color(1.0, 1.0, 1.0, 0.10)
                            };
                            if let Ok(hb) = rt.CreateSolidColorBrush(&h_bg, None) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: rc,
                                        radiusX: 8.0,
                                        radiusY: 8.0,
                                    },
                                    &hb,
                                );
                            }
                        }

                        let ico_rc = D2D_RECT_F {
                            left: rc.left + 8.0,
                            top: rc.top,
                            right: rc.left + 28.0,
                            bottom: rc.bottom,
                        };
                        let acc_rgb = lk.accent.rgb_f32();
                        let ico_col = if danger {
                            if lk.from_host {
                                lk.danger.d2d()
                            } else {
                                color(0.96, 0.42, 0.46, 0.95)
                            }
                        } else if active {
                            color(acc_rgb[0], acc_rgb[1], acc_rgb[2], 0.98)
                        } else if lk.from_host {
                            lk.text_secondary.d2d()
                        } else if lt {
                            color(0.20, 0.22, 0.26, 0.88)
                        } else {
                            color(0.84, 0.87, 0.92, 0.86)
                        };
                        match action {
                            MenuAction::OpenStudio => icons.draw_sliders(rt, ico_rc, 14.5, ico_col),
                            MenuAction::OpenPopup => {
                                icons.draw_music_note(rt, ico_rc, 14.5, ico_col)
                            }
                            MenuAction::OpenFullscreen => {
                                icons.draw_fullscreen_toggle(rt, ico_rc, 14.0, false, ico_col)
                            }
                            MenuAction::ToggleVpn => {
                                icons.draw_shield(factory, rt, ico_rc, 15.0, vpn_connected, ico_col)
                            }
                            MenuAction::Exit => icons.draw_close(rt, ico_rc, 13.0, ico_col),
                            _ => {}
                        }

                        let txt_left = match action {
                            MenuAction::ToggleHoverControls | MenuAction::OpenConfig => {
                                rc.left + 12.0
                            }
                            _ => rc.left + 34.0,
                        };
                        let txt_col = if danger {
                            if lk.from_host {
                                lk.danger.d2d()
                            } else {
                                color(0.92, 0.28, 0.34, 0.96)
                            }
                        } else if lk.from_host {
                            lk.text.d2d()
                        } else if lt {
                            if active || hov {
                                color(0.06, 0.06, 0.08, 0.98)
                            } else {
                                color(0.16, 0.17, 0.20, 0.92)
                            }
                        } else if active || hov {
                            color(1.0, 1.0, 1.0, 0.98)
                        } else {
                            color(0.86, 0.89, 0.94, 0.90)
                        };
                        if let Ok(tb) = rt.CreateSolidColorBrush(&txt_col, None) {
                            let w_str: Vec<u16> = label.encode_utf16().collect();
                            rt.DrawText(
                                &w_str,
                                if action == MenuAction::OpenStudio {
                                    &self.item_bold_fmt
                                } else {
                                    &self.item_fmt
                                },
                                &D2D_RECT_F {
                                    left: txt_left,
                                    top: rc.top,
                                    right: rc.right - 8.0,
                                    bottom: rc.bottom,
                                },
                                &tb,
                                Default::default(),
                                Default::default(),
                            );
                        }

                        self.items.push((rc, action));
                        y += row_h + 2.0;
                    }
                }
            }
        }

        self.surface.end_and_present(hwnd);
    }
}
