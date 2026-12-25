use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F,
    D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HRGN,
    SRCCOPY,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::anim::{MarqueeState, Spring};
use crate::config::{
    AppConfig, FsVisPlacement, FullscreenLayout, PopupAnimDir, PopupVisPlacement, VisualizerMode,
};
use crate::look::{self, tr};
use crate::media::MediaState;
use crate::render::{
    color, draw_rounded_bitmap, draw_visualizer, draw_visualizer_around_rect, lerp, rect_contains,
    scale_rect_about_center, with_rounded_clip, LayeredSurface,
};
use crate::visualizer::NUM_BARS;

pub const POPUP_WIN_DIP_W: i32 = 344;
pub const POPUP_WIN_DIP_H: i32 = 556;

pub fn popup_dip_height(cfg: &AppConfig, session_count: usize, has_vol: bool) -> i32 {
    let mut h = if cfg.popup_fluent_card { 532 } else { 504 };
    if cfg.popup_volume_style == crate::config::PopupVolumeStyle::BarBottom && has_vol {
        h += 28;
    }
    if session_count > 1 {
        h += 34;
    }
    h
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerMode {
    Hidden,
    Popup,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerHit {
    None,
    PrevSession,
    NextSession,
    Shuffle,
    Like,
    Prev,
    PlayPause,
    Next,
    Repeat,
    SeekBar,
    VolumeIcon,
    VolumeBar,
    ToggleFullscreen,
    OpenSettings,
    Close,
    OutsideCard,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerZones {
    pub card: D2D_RECT_F,
    pub prev_session: D2D_RECT_F,
    pub next_session: D2D_RECT_F,
    pub shuffle: D2D_RECT_F,
    pub like: D2D_RECT_F,
    pub prev: D2D_RECT_F,
    pub play_pause: D2D_RECT_F,
    pub next: D2D_RECT_F,
    pub repeat: D2D_RECT_F,
    pub seek_bar: D2D_RECT_F,
    pub volume_icon: D2D_RECT_F,
    pub volume_bar: D2D_RECT_F,
    pub volume_track_l: f32,
    pub volume_track_r: f32,
    pub volume_vertical: bool,
    pub volume_track_t: f32,
    pub volume_track_b: f32,
    pub toggle_fs: D2D_RECT_F,
    pub settings: D2D_RECT_F,
    pub close: D2D_RECT_F,
}

impl PlayerZones {
    pub fn hit_test(&self, x: f32, y: f32, is_fs: bool) -> PlayerHit {
        if rect_contains(self.close, x, y) {
            PlayerHit::Close
        } else if rect_contains(self.volume_icon, x, y) {
            PlayerHit::VolumeIcon
        } else if rect_contains(self.volume_bar, x, y) {
            PlayerHit::VolumeBar
        } else if rect_contains(self.toggle_fs, x, y) {
            PlayerHit::ToggleFullscreen
        } else if rect_contains(self.settings, x, y) {
            PlayerHit::OpenSettings
        } else if rect_contains(self.prev_session, x, y) {
            PlayerHit::PrevSession
        } else if rect_contains(self.next_session, x, y) {
            PlayerHit::NextSession
        } else if rect_contains(self.seek_bar, x, y) {
            PlayerHit::SeekBar
        } else if rect_contains(self.shuffle, x, y) {
            PlayerHit::Shuffle
        } else if rect_contains(self.like, x, y) {
            PlayerHit::Like
        } else if rect_contains(self.prev, x, y) {
            PlayerHit::Prev
        } else if rect_contains(self.play_pause, x, y) {
            PlayerHit::PlayPause
        } else if rect_contains(self.next, x, y) {
            PlayerHit::Next
        } else if rect_contains(self.repeat, x, y) {
            PlayerHit::Repeat
        } else if !is_fs && !rect_contains(self.card, x, y) {
            PlayerHit::OutsideCard
        } else {
            PlayerHit::None
        }
    }

    pub fn seek_ratio_at(&self, x: f32) -> f64 {
        let w = (self.seek_bar.right - self.seek_bar.left).max(1.0);
        ((x - self.seek_bar.left) / w).clamp(0.0, 1.0) as f64
    }

    pub fn volume_ratio_at(&self, x: f32, y: f32) -> f32 {
        if self.volume_vertical {
            let h = (self.volume_track_b - self.volume_track_t).max(1.0);
            return (1.0 - (y - self.volume_track_t) / h).clamp(0.0, 1.0);
        }
        let (l, r) = if self.volume_track_r > self.volume_track_l + 4.0 {
            (self.volume_track_l, self.volume_track_r)
        } else {
            (self.volume_bar.left, self.volume_bar.right)
        };
        let w = (r - l).max(1.0);
        ((x - l) / w).clamp(0.0, 1.0)
    }
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

unsafe fn draw_radial_glow(
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    rad: f32,
    rgb: [f32; 3],
    peak_alpha: f32,
) {
    if peak_alpha <= 0.004 || rad <= 1.0 {
        return;
    }
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: color(rgb[0], rgb[1], rgb[2], peak_alpha),
        },
        D2D1_GRADIENT_STOP {
            position: 0.48,
            color: color(rgb[0], rgb[1], rgb[2], peak_alpha * 0.42),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: color(rgb[0], rgb[1], rgb[2], 0.0),
        },
    ];
    if let Ok(gs) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
    {
        let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: rad,
            radiusY: rad,
        };
        if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
            rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rad,
                    radiusY: rad,
                },
                &rb,
            );
        }
    }
}

/// Fullscreen Visualizer Style 1 (Mockup 1): Dense symmetrical glowing waveform
unsafe fn draw_fs_silk_waves(
    factory: &windows::Win32::Graphics::Direct2D::ID2D1Factory,
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    rect: D2D_RECT_F,
    bars: &[f32],
    acc: [f32; 3],
    alpha: f32,
    sensitivity: f32,
    phase: f32,
) {
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    let mid_y = (rect.top + rect.bottom) * 0.5;
    let max_amp = h * 0.49;
    let n_src = bars.len().max(1);

    let band_energy = |lo: usize, hi: usize| -> f32 {
        let lo = lo.min(n_src - 1);
        let hi = hi.min(n_src).max(lo + 1);
        let mut sum = 0.0f32;
        let mut peak = 0.0f32;
        for &b in &bars[lo..hi] {
            let v = b.max(0.0);
            sum += v;
            if v > peak {
                peak = v;
            }
        }
        let avg = sum / (hi - lo) as f32;
        let combined = avg * 0.45 + peak * 0.55;
        (combined.powf(0.56) * sensitivity * 2.65).clamp(0.0, 1.35)
    };

    let e_bass = band_energy(0, 4);
    let e_low = band_energy(3, 8);
    let e_mid = band_energy(6, 12);
    let e_high = band_energy(10, 16);

    // 4 intertwined silky sine/spectrum ribbons
    // IMPORTANT: p_mul MUST be an integer (1, -1, 2, -2) so wrapping `phase % TAU` is 100% seamless with ZERO jumps!
    let layers: [(f32, f32, f32, f32, f32, f32, f32); 4] = [
        (2.0, 1.0, 0.0, e_bass, 0.22, 0.92, 1.65),
        (2.5, -1.0, 1.5, e_low, 0.18, 0.78, 1.35),
        (3.0, 2.0, 2.8, e_mid, 0.14, 0.62, 1.15),
        (3.5, -2.0, 4.2, e_high, 0.10, 0.46, 0.95),
    ];

    let steps = 76usize;
    // Rich, saturated track accent color (matches seekbar & spectrum bars 1:1!)
    let core_rgb = [
        (acc[0] * 0.76 + 0.24).min(1.0),
        (acc[1] * 0.76 + 0.24).min(1.0),
        (acc[2] * 0.76 + 0.24).min(1.0),
    ];

    // Horizontal fade-out gradient properties (zero CreateLayer / zero COM leaks!)
    let h_lp = windows::Win32::Graphics::Direct2D::D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: D2D_POINT_2F { x: rect.left, y: mid_y },
        endPoint: D2D_POINT_2F { x: rect.right, y: mid_y },
    };
    let make_h_fade_brush = |rgb: [f32; 3], a: f32| {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.00, color: color(rgb[0], rgb[1], rgb[2], 0.0) },
            D2D1_GRADIENT_STOP { position: 0.18, color: color(rgb[0], rgb[1], rgb[2], a) },
            D2D1_GRADIENT_STOP { position: 0.82, color: color(rgb[0], rgb[1], rgb[2], a) },
            D2D1_GRADIENT_STOP { position: 1.00, color: color(rgb[0], rgb[1], rgb[2], 0.0) },
        ];
        rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            .ok()
            .and_then(|gs| rt.CreateLinearGradientBrush(&h_lp, None, &gs).ok())
    };

    for (cycles, p_mul, p_off, energy, fill_a, stroke_a, stroke_w) in layers {
        let amp = (max_amp * (0.08 + energy * 0.92)).clamp(2.0, max_amp);
        let mut pts = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let env = (t * std::f32::consts::PI).sin().max(0.0).powf(1.25);
            let src_f = t * (n_src.saturating_sub(1)) as f32;
            let i0 = (src_f.floor() as usize).min(n_src - 1);
            let i1 = (i0 + 1).min(n_src - 1);
            let frac = src_f - i0 as f32;
            let local_b = bars[i0] * (1.0 - frac) + bars[i1] * frac;
            let local_boost = 0.65 + (local_b.powf(0.6) * sensitivity * 1.15).min(0.85);

            let theta = t * std::f32::consts::TAU * cycles + phase * p_mul + p_off;
            let y = mid_y + (theta.sin() * amp * env * local_boost).clamp(-max_amp, max_amp);
            pts.push(D2D_POINT_2F {
                x: rect.left + t * w,
                y,
            });
        }

        // 1. Silky vertical-gradient ribbon fill (luminous at crests, transparent at center line!)
        if let Ok(fill_geo) = factory.CreatePathGeometry() {
            if let Ok(sink) = fill_geo.Open() {
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: rect.left,
                        y: mid_y,
                    },
                    windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_FILLED,
                );
                for &pt in &pts {
                    sink.AddLine(pt);
                }
                sink.AddLine(D2D_POINT_2F {
                    x: rect.right,
                    y: mid_y,
                });
                sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    let vstops = [
                        D2D1_GRADIENT_STOP { position: 0.0, color: color(acc[0], acc[1], acc[2], fill_a * alpha) },
                        D2D1_GRADIENT_STOP { position: 0.5, color: color(acc[0], acc[1], acc[2], 0.0) },
                        D2D1_GRADIENT_STOP { position: 1.0, color: color(acc[0], acc[1], acc[2], fill_a * alpha) },
                    ];
                    if let Ok(vgs) = rt.CreateGradientStopCollection(&vstops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                        let vlp = windows::Win32::Graphics::Direct2D::D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: rect.left, y: mid_y - max_amp },
                            endPoint: D2D_POINT_2F { x: rect.left, y: mid_y + max_amp },
                        };
                        if let Ok(fb) = rt.CreateLinearGradientBrush(&vlp, None, &vgs) {
                            rt.FillGeometry(&fill_geo, &fb, None);
                        }
                    }
                }
            }
        }

        // 2. Luminous accent silk stroke (soft glow + crisp core)
        if let Ok(line_geo) = factory.CreatePathGeometry() {
            if let Ok(sink) = line_geo.Open() {
                sink.BeginFigure(
                    pts[0],
                    windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW,
                );
                for &pt in &pts[1..] {
                    sink.AddLine(pt);
                }
                sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN);
                if sink.Close().is_ok() {
                    if let Some(gb) = make_h_fade_brush(acc, stroke_a * 0.42 * alpha) {
                        rt.DrawGeometry(&line_geo, &gb, stroke_w * 3.0, None);
                    }
                    if let Some(cb) = make_h_fade_brush(core_rgb, stroke_a * alpha) {
                        rt.DrawGeometry(&line_geo, &cb, stroke_w, None);
                    }
                }
            }
        }
    }
}

unsafe fn draw_fs_spectrum_waveform(
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    rect: D2D_RECT_F,
    bars: &[f32],
    acc: [f32; 3],
    alpha: f32,
    sensitivity: f32,
) {
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    let mid_y = (rect.top + rect.bottom) * 0.5;
    let count: usize = 68;
    let step = w / count as f32;
    let bar_w = (step * 0.38).clamp(1.6, 2.8);
    let max_half = h * 0.48;

    let glow_brush = rt
        .CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.24 * alpha), None)
        .ok();
    let core_brush = rt
        .CreateSolidColorBrush(
            &color(
                (acc[0] + 0.24).min(1.0),
                (acc[1] + 0.24).min(1.0),
                (acc[2] + 0.24).min(1.0),
                0.92 * alpha,
            ),
            None,
        )
        .ok();

    let n_src = bars.len().max(1);
    for i in 0..count {
        let t = i as f32 / (count - 1).max(1) as f32;
        let env_t = (i as f32 + 0.5) / count as f32;
        let env = 0.18 + 0.82 * (env_t * std::f32::consts::PI).sin().max(0.0).powf(0.45);
        // Sample symmetrically / smoothly across audio bins
        let src_f = t * (n_src.saturating_sub(1)) as f32;
        let idx0 = (src_f.floor() as usize).min(n_src - 1);
        let idx1 = (idx0 + 1).min(n_src - 1);
        let frac = src_f - idx0 as f32;
        let raw = bars[idx0] * (1.0 - frac) + bars[idx1] * frac;
        // Punchy beat-reactive curve so bars hit full height on beats
        let micro = 0.78 + 0.22 * ((i as f32 * 1.93).sin().abs());
        let boosted = raw.max(0.0).powf(0.72) * sensitivity * 2.25;
        let val = (boosted * env * micro).clamp(0.03, 1.0);
        let half_h = (val * max_half).max(1.8);
        let x = rect.left + (i as f32 + 0.5) * step;

        if let Some(ref gb) = glow_brush {
            if half_h > 3.0 {
                let gr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x - bar_w * 0.5 - 2.2,
                        top: mid_y - half_h - 2.0,
                        right: x + bar_w * 0.5 + 2.2,
                        bottom: mid_y + half_h + 2.0,
                    },
                    radiusX: bar_w,
                    radiusY: bar_w,
                };
                rt.FillRoundedRectangle(&gr, gb);
            }
        }
        if let Some(ref cb) = core_brush {
            let cr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x - bar_w * 0.5,
                    top: mid_y - half_h,
                    right: x + bar_w * 0.5,
                    bottom: mid_y + half_h,
                },
                radiusX: bar_w * 0.5,
                radiusY: bar_w * 0.5,
            };
            rt.FillRoundedRectangle(&cr, cb);
        }
    }
}

/// Fullscreen Visualizer Style 2 (Mockup 2): Buttery-smooth full-width luminous horizon silk wave
unsafe fn draw_fs_horizon_wave(
    factory: &windows::Win32::Graphics::Direct2D::ID2D1Factory,
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    screen_w: f32,
    cy: f32,
    smooth_bass: f32,
    acc: [f32; 3],
    alpha: f32,
    sensitivity: f32,
    height_px: f32,
    phase: f32,
) {
    let half_h = (height_px * 0.5).clamp(14.0, 96.0);
    let energy = (smooth_bass * sensitivity * 1.45).clamp(0.0, 1.8);
    let beat_amp = energy.powf(0.82) * half_h * 1.15;
    let amp_base = (half_h * 0.05 + beat_amp).clamp(2.5, half_h * 1.30);

    let build_wave = |freq_mul: f32, phase_off: f32, amp_mul: f32| -> Option<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
        let geom = factory.CreatePathGeometry().ok()?;
        let sink = geom.Open().ok()?;
        let steps: usize = 160;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = t * screen_w;
            let env = 0.25 + 0.75 * (t * std::f32::consts::PI).sin().max(0.0).powf(0.55);
            let w1 = (t * 10.5 * freq_mul + phase * 2.0 + phase_off).sin();
            let w2 = (t * 21.0 * freq_mul - phase + phase_off * 1.6).sin() * 0.38;
            let w3 = (t * 5.2 * freq_mul + phase - phase_off).sin() * 0.28;
            let y = cy + (w1 + w2 + w3) * 0.68 * amp_base * amp_mul * env;
            let pt = D2D_POINT_2F { x, y };
            if i == 0 {
                sink.BeginFigure(pt, windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW);
            } else {
                sink.AddLine(pt);
            }
        }
        sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN);
        let _ = sink.Close();
        Some(geom)
    };

    if let Some(primary) = build_wave(1.0, 0.0, 1.0) {
        if let Ok(b_wide) = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.20 * alpha), None) {
            rt.DrawGeometry(&primary, &b_wide, 10.0, None);
        }
        if let Ok(b_mid) = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.44 * alpha), None) {
            rt.DrawGeometry(&primary, &b_mid, 4.2, None);
        }
        if let Ok(b_core) = rt.CreateSolidColorBrush(
            &color((acc[0] + 0.30).min(1.0), (acc[1] + 0.30).min(1.0), (acc[2] + 0.30).min(1.0), 0.95 * alpha),
            None,
        ) {
            rt.DrawGeometry(&primary, &b_core, 1.8, None);
        }
    }
    if let Some(secondary) = build_wave(0.74, 2.2, 0.56) {
        if let Ok(b_sec) = rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.40 * alpha), None) {
            rt.DrawGeometry(&secondary, &b_sec, 1.3, None);
        }
    }
}

pub struct ExpandedPlayerRenderer {
    pub surface: LayeredSurface,
    title_left_fmt: IDWriteTextFormat,
    artist_left_fmt: IDWriteTextFormat,
    title_center_fmt: IDWriteTextFormat,
    artist_center_fmt: IDWriteTextFormat,
    fs_title_fmt: IDWriteTextFormat,
    fs_artist_fmt: IDWriteTextFormat,
    time_left_fmt: IDWriteTextFormat,
    time_right_fmt: IDWriteTextFormat,
    badge_fmt: IDWriteTextFormat,
    source_fmt: IDWriteTextFormat,
    cover_bitmap: Option<ID2D1Bitmap>,
    prev_cover_bitmap: Option<ID2D1Bitmap>,
    cover_fade: f32,
    cover_version: u64,
    vinyl_bitmap: Option<ID2D1Bitmap>,
    no_cover_sleeve_bitmap: Option<ID2D1Bitmap>,
    vinyl_out: Spring,
    backdrop_bitmap: Option<ID2D1Bitmap>,
    smooth_acc: [f32; 3],
    smooth_sec: [f32; 3],
    smooth_bass: f32,
    smooth_vol: f32,
    vinyl_angle: f32,
    play_morph: f32,
    wave_phase: f32,
    fs_vol_expand: f32,
    fs_vol_hud_timer: f32,
    fs_top_bar_reveal: f32,

    /// macOS Physics Springs
    pub open_spring: Spring,
    pub closing_to_hidden: bool,
    pub cover_scale: Spring,
    pub play_btn_scale: Spring,
    pub prev_btn_scale: Spring,
    pub next_btn_scale: Spring,
    pub seek_hover_spring: Spring,
    pub hov_shuf: f32,
    pub hov_prev: f32,
    pub hov_play: f32,
    pub hov_next: f32,
    pub hov_rep: f32,
    pub hov_fs: f32,
    pub hov_set: f32,
    pub hov_like: f32,
    pub like_scale: Spring,
    pub like_burst: f32,
    pub unlike_burst: f32,
    pub like_t: f32,
    pub bridge_t: f32,
    pub vis_fade: f32,
    pub smooth_ratio: f32,
    pub seek_hold_until: Option<std::time::Instant>,
    last_liked: bool,
    pub marquee: MarqueeState,
    last_track_sig: String,

    pub zones: PlayerZones,
}

impl ExpandedPlayerRenderer {
    pub fn new(use_gpu: bool) -> windows::core::Result<Self> {
        let surface = if use_gpu {
            LayeredSurface::new_gpu()?
        } else {
            LayeredSurface::new()?
        };
        let title_left_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            18.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let artist_left_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            13.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let title_center_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            17.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
        )?;
        let artist_center_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            13.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
        )?;
        let fs_title_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            44.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let fs_artist_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            22.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let time_left_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.5,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let time_right_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.5,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            false,
        )?;
        let badge_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            9.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
        )?;
        let source_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            false,
        )?;

        Ok(Self {
            surface,
            title_left_fmt,
            artist_left_fmt,
            title_center_fmt,
            artist_center_fmt,
            fs_title_fmt,
            fs_artist_fmt,
            time_left_fmt,
            time_right_fmt,
            badge_fmt,
            source_fmt,
            cover_bitmap: None,
            prev_cover_bitmap: None,
            cover_fade: 1.0,
            cover_version: 0,
            vinyl_bitmap: None,
            no_cover_sleeve_bitmap: None,
            vinyl_out: Spring::new(1.0),
            backdrop_bitmap: None,
            smooth_acc: [0.85, 0.68, 0.58],
            smooth_sec: [0.14, 0.16, 0.22],
            smooth_bass: 0.0,
            smooth_vol: 1.0,
            vinyl_angle: 0.0,
            play_morph: 0.0,
            wave_phase: 0.0,
            fs_vol_expand: 0.0,
            fs_vol_hud_timer: 0.0,
            fs_top_bar_reveal: 0.0,
            open_spring: Spring::new(0.0),
            closing_to_hidden: false,
            cover_scale: Spring::new(1.0),
            play_btn_scale: Spring::new(1.0),
            prev_btn_scale: Spring::new(1.0),
            next_btn_scale: Spring::new(1.0),
            seek_hover_spring: Spring::new(0.0),
            hov_shuf: 0.0,
            hov_prev: 0.0,
            hov_play: 0.0,
            hov_next: 0.0,
            hov_rep: 0.0,
            hov_fs: 0.0,
            hov_set: 0.0,
            hov_like: 0.0,
            like_scale: Spring::new(1.0),
            like_burst: 1.0,
            unlike_burst: 1.0,
            like_t: 0.0,
            bridge_t: 0.0,
            vis_fade: 0.0,
            smooth_ratio: 0.0,
            seek_hold_until: None,
            last_liked: false,
            marquee: MarqueeState::default(),
            last_track_sig: String::new(),
            zones: PlayerZones::default(),
        })
    }

    pub fn trigger_vol_hud(&mut self) {
        self.fs_vol_hud_timer = 1.65;
    }

    pub fn trigger_like_anim(&mut self, will_like: bool) {
        if will_like {
            self.like_scale.impulse(5.2);
            self.like_burst = 0.0;
            self.unlike_burst = 1.0;
        } else {
            self.like_scale.impulse(-4.2);
            self.unlike_burst = 0.0;
            self.like_burst = 1.0;
        }
    }

    pub fn capture_backdrop(&mut self, sx: i32, sy: i32, sw: i32, sh: i32) {
        if sw <= 4 || sh <= 4 {
            return;
        }
        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: sw,
                    biHeight: -sh, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                ReleaseDC(None, screen_dc);
                return;
            };
            let old = SelectObject(mem_dc, hbmp);
            let _ = BitBlt(mem_dc, 0, 0, sw, sh, screen_dc, sx, sy, SRCCOPY);
            SelectObject(mem_dc, old);

            let src = std::slice::from_raw_parts(bits as *const u8, (sw * sh * 4) as usize);

            // Downsample 2x for fast, silky macOS-style frosted glass blur
            let bw = (sw / 2).max(1) as usize;
            let bh = (sh / 2).max(1) as usize;
            let mut buf = vec![0u8; bw * bh * 4];
            for y in 0..bh {
                let sy0 = (y * 2).min(sh as usize - 1);
                for x in 0..bw {
                    let sx0 = (x * 2).min(sw as usize - 1);
                    let si = (sy0 * sw as usize + sx0) * 4;
                    let di = (y * bw + x) * 4;
                    buf[di] = src[si];
                    buf[di + 1] = src[si + 1];
                    buf[di + 2] = src[si + 2];
                    buf[di + 3] = 255;
                }
            }

            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);

            // 3-pass separable box blur (r = 12 on half-res ≈ 24px smooth Gaussian blur!)
            let mut tmp = vec![0u8; bw * bh * 4];
            let r: isize = 12;
            let div = (r * 2 + 1) as u32;
            for _ in 0..3 {
                // Horizontal pass
                for y in 0..bh {
                    let row = y * bw;
                    let mut sb = 0u32;
                    let mut sg = 0u32;
                    let mut sr = 0u32;
                    for k in -r..=r {
                        let cx = k.clamp(0, bw as isize - 1) as usize;
                        let i = (row + cx) * 4;
                        sb += buf[i] as u32;
                        sg += buf[i + 1] as u32;
                        sr += buf[i + 2] as u32;
                    }
                    for x in 0..bw {
                        let di = (row + x) * 4;
                        tmp[di] = (sb / div) as u8;
                        tmp[di + 1] = (sg / div) as u8;
                        tmp[di + 2] = (sr / div) as u8;
                        tmp[di + 3] = 255;

                        let lx = (x as isize - r).clamp(0, bw as isize - 1) as usize;
                        let rx = (x as isize + r + 1).clamp(0, bw as isize - 1) as usize;
                        let li = (row + lx) * 4;
                        let ri = (row + rx) * 4;
                        sb = sb + buf[ri] as u32 - buf[li] as u32;
                        sg = sg + buf[ri + 1] as u32 - buf[li + 1] as u32;
                        sr = sr + buf[ri + 2] as u32 - buf[li + 2] as u32;
                    }
                }
                // Vertical pass
                for x in 0..bw {
                    let mut sb = 0u32;
                    let mut sg = 0u32;
                    let mut sr = 0u32;
                    for k in -r..=r {
                        let cy = k.clamp(0, bh as isize - 1) as usize;
                        let i = (cy * bw + x) * 4;
                        sb += tmp[i] as u32;
                        sg += tmp[i + 1] as u32;
                        sr += tmp[i + 2] as u32;
                    }
                    for y in 0..bh {
                        let di = (y * bw + x) * 4;
                        buf[di] = (sb / div) as u8;
                        buf[di + 1] = (sg / div) as u8;
                        buf[di + 2] = (sr / div) as u8;
                        buf[di + 3] = 255;

                        let ty = (y as isize - r).clamp(0, bh as isize - 1) as usize;
                        let by = (y as isize + r + 1).clamp(0, bh as isize - 1) as usize;
                        let ti = (ty * bw + x) * 4;
                        let bi = (by * bw + x) * 4;
                        sb = sb + tmp[bi] as u32 - tmp[ti] as u32;
                        sg = sg + tmp[bi + 1] as u32 - tmp[ti + 1] as u32;
                        sr = sr + tmp[bi + 2] as u32 - tmp[ti + 2] as u32;
                    }
                }
            }

            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            if let Ok(bmp) = self.surface.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: bw as u32,
                    height: bh as u32,
                },
                Some(buf.as_ptr() as *const std::ffi::c_void),
                (bw * 4) as u32,
                &props,
            ) {
                self.backdrop_bitmap = Some(bmp);
            }
        }
    }

    pub fn trigger_open(&mut self) {
        self.closing_to_hidden = false;
        self.open_spring.snap(0.0);
        self.open_spring.target = 1.0;
    }

    pub fn trigger_close(&mut self) {
        self.closing_to_hidden = true;
        self.open_spring.target = 0.0;
    }

    pub fn trigger_press(&mut self, hit: PlayerHit) {
        match hit {
            PlayerHit::PlayPause => self.play_btn_scale.impulse(-4.5),
            PlayerHit::Prev => self.prev_btn_scale.impulse(-4.2),
            PlayerHit::Next => self.next_btn_scale.impulse(-4.2),
            _ => {}
        }
    }

    /// Returns `true` when closing animation has finished and the HWND can be hidden.
    pub fn render(
        &mut self,
        hwnd: HWND,
        dt: f32,
        win_rect: RECT,
        scale: f32,
        mode: PlayerMode,
        opening_from_bottom: bool,
        cfg: &AppConfig,
        media: &MediaState,
        bars: &[f32; NUM_BARS],
        hover: PlayerHit,
        scrub_override: Option<f64>,
    ) -> bool {
        if mode == PlayerMode::Hidden {
            return false;
        }

        let prof = cfg.anim_profile;
        let spd = cfg.anim_speed;
        let bnc = cfg.anim_bounce;

        self.open_spring.step(dt, prof, spd * 1.05, bnc);
        if self.closing_to_hidden && self.open_spring.value <= 0.02 {
            self.open_spring.snap(0.0);
            self.closing_to_hidden = false;
            return true;
        }

        // Apple Music cover lift: 1.0 when playing, 0.92 when paused + smooth zoom bounce on track change!
        let track_sig = format!("{}|{}", media.title, media.artist);
        if track_sig != self.last_track_sig {
            if !self.last_track_sig.is_empty() && media.has_session {
                self.cover_scale.impulse(-1.6);
            }
            self.last_track_sig = track_sig;
        }
        self.cover_scale.target = if media.is_playing || !media.has_session {
            1.0
        } else {
            0.92
        };
        self.play_btn_scale.target = if hover == PlayerHit::PlayPause {
            1.08
        } else {
            1.0
        };
        self.prev_btn_scale.target = if hover == PlayerHit::Prev { 1.13 } else { 1.0 };
        self.next_btn_scale.target = if hover == PlayerHit::Next { 1.13 } else { 1.0 };
        self.seek_hover_spring.target =
            if hover == PlayerHit::SeekBar || scrub_override.is_some() {
                1.0
            } else {
                0.0
            };

        self.cover_scale.step(dt, prof, spd, bnc);
        self.play_btn_scale.step(dt, prof, spd * 1.2, bnc);
        self.prev_btn_scale.step(dt, prof, spd * 1.2, bnc);
        self.next_btn_scale.step(dt, prof, spd * 1.2, bnc);
        self.seek_hover_spring.step(dt, prof, spd * 1.3, 0.85);

        let hr = (dt * 14.0).clamp(0.05, 0.45);
        self.hov_shuf = lerp(self.hov_shuf, if hover == PlayerHit::Shuffle { 1.0 } else { 0.0 }, hr);
        self.hov_prev = lerp(self.hov_prev, if hover == PlayerHit::Prev { 1.0 } else { 0.0 }, hr);
        self.hov_play = lerp(self.hov_play, if hover == PlayerHit::PlayPause { 1.0 } else { 0.0 }, hr);
        self.hov_next = lerp(self.hov_next, if hover == PlayerHit::Next { 1.0 } else { 0.0 }, hr);
        self.hov_rep = lerp(self.hov_rep, if hover == PlayerHit::Repeat { 1.0 } else { 0.0 }, hr);
        self.hov_fs = lerp(self.hov_fs, if hover == PlayerHit::ToggleFullscreen { 1.0 } else { 0.0 }, hr);
        self.hov_set = lerp(self.hov_set, if hover == PlayerHit::OpenSettings { 1.0 } else { 0.0 }, hr);
        self.hov_like = lerp(self.hov_like, if hover == PlayerHit::Like { 1.0 } else { 0.0 }, hr);
        let target_bt = if media.bridge_connected { 1.0 } else { 0.0 };
        self.bridge_t = lerp(self.bridge_t, target_bt, (dt * 11.0).clamp(0.04, 0.35));
        let target_vf = if media.is_playing { 1.0 } else { 0.0 };
        self.vis_fade = lerp(self.vis_fade, target_vf, (dt * 7.5).clamp(0.03, 0.30));
        let target_ratio = media.progress_ratio().clamp(0.0, 1.0);
        if let Some(r) = scrub_override {
            self.smooth_ratio = (r as f32).clamp(0.0, 1.0);
            self.seek_hold_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(650));
        } else if let Some(until) = self.seek_hold_until {
            if std::time::Instant::now() >= until || (target_ratio - self.smooth_ratio).abs() < 0.03 {
                self.seek_hold_until = None;
                self.smooth_ratio = lerp(self.smooth_ratio, target_ratio, (dt * 12.0).clamp(0.05, 0.40));
            }
        } else {
            self.smooth_ratio = lerp(self.smooth_ratio, target_ratio, (dt * 12.0).clamp(0.05, 0.40));
        }
        self.last_liked = media.liked;
        self.like_scale.target = if hover == PlayerHit::Like { 1.14 } else { 1.0 };
        self.like_scale.step(dt, prof, spd * 1.25, bnc);
        if self.fs_vol_hud_timer > 0.0 {
            self.fs_vol_hud_timer = (self.fs_vol_hud_timer - dt).max(0.0);
        }
        if self.like_burst < 1.0 {
            self.like_burst = (self.like_burst + dt * 2.4).min(1.0);
        }
        if self.unlike_burst < 1.0 {
            self.unlike_burst = (self.unlike_burst + dt * 2.6).min(1.0);
        }
        self.like_t = lerp(
            self.like_t,
            if media.liked { 1.0 } else { 0.0 },
            (dt * 10.0).clamp(0.04, 0.35),
        );

        let phys_w = (win_rect.right - win_rect.left).max(1);
        let phys_h = (win_rect.bottom - win_rect.top).max(1);
        let dip_w = phys_w as f32 / scale;
        let dip_h = phys_h as f32 / scale;

        if media.cover_version != self.cover_version
            || (self.cover_bitmap.is_none() && media.cover_bytes.is_some())
        {
            self.cover_version = media.cover_version;
            let new_bmp = media
                .cover_bytes
                .as_deref()
                .and_then(|b| self.surface.decode_bitmap(b.as_slice()));
            if new_bmp.is_some() {
                if self.cover_bitmap.is_some() {
                    self.prev_cover_bitmap = self.cover_bitmap.take();
                    self.cover_fade = 0.0;
                } else {
                    self.prev_cover_bitmap = None;
                    self.cover_fade = 0.0;
                }
                self.cover_bitmap = new_bmp;
            } else {
                if self.cover_bitmap.is_some() {
                    self.prev_cover_bitmap = self.cover_bitmap.take();
                    self.cover_fade = 0.0;
                }
                self.cover_bitmap = None;
            }
        }
        if self.cover_fade < 1.0 {
            self.cover_fade = (self.cover_fade + dt * 3.4).min(1.0);
            if self.cover_fade >= 1.0 {
                self.prev_cover_bitmap = None;
            }
        }
        self.vinyl_out.target = if media.is_playing || !cfg.fs_vinyl_retract_on_pause {
            1.0
        } else {
            0.0
        };
        self.vinyl_out.step(
            dt,
            crate::config::AnimationProfile::FluidSmooth,
            cfg.anim_speed * 1.15,
            0.0,
        );

        let target_acc = if self.cover_bitmap.is_some() {
            media.accent_rgb
        } else {
            [0.52, 0.72, 0.88]
        };
        let target_sec = if self.cover_bitmap.is_some() {
            media.secondary_rgb
        } else {
            [0.10, 0.14, 0.19]
        };
        let rate = (dt * 3.8).clamp(0.02, 0.25);
        for i in 0..3 {
            self.smooth_acc[i] = lerp(self.smooth_acc[i], target_acc[i], rate);
            self.smooth_sec[i] = lerp(self.smooth_sec[i], target_sec[i], rate);
        }
        let bass = (bars[0] + bars[1] + bars[2]) / 3.0;
        self.smooth_bass = lerp(self.smooth_bass, bass, (dt * 12.0).clamp(0.05, 0.5));
        let wave_spd = if media.is_playing {
            1.4 + self.smooth_bass * 3.2
        } else {
            0.35
        };
        self.wave_phase = (self.wave_phase + dt * wave_spd) % std::f32::consts::TAU;
        if media.is_playing {
            self.vinyl_angle = (self.vinyl_angle + dt * 45.0) % 360.0;
        }
        let pm_target = if media.is_playing { 1.0 } else { 0.0 };
        self.play_morph = lerp(self.play_morph, pm_target, (dt * 14.0).clamp(0.08, 0.45));

        if !self.surface.begin(phys_w, phys_h, scale) {
            return false;
        }

        let is_fs = mode == PlayerMode::Fullscreen;
        let open_t = self.open_spring.value;
        let alpha = open_t.clamp(0.0, 1.0);
        let acc = self.smooth_acc;
        let sec = self.smooth_sec;

        // Card bounds with configurable macOS spring slide direction!
        let card_rect = if is_fs {
            D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: dip_w,
                bottom: dip_h,
            }
        } else {
            let pad = 24.0f32;
            let base = D2D_RECT_F {
                left: pad,
                top: pad,
                right: (dip_w - pad).max(pad + 40.0),
                bottom: (dip_h - pad).max(pad + 40.0),
            };
            let s = 0.88 + 0.12 * open_t;
            let mut sr = scale_rect_about_center(base, s);
            let dist = (1.0 - open_t) * 22.0;
            match cfg.popup_anim_dir {
                PopupAnimDir::Auto => {
                    let g = if opening_from_bottom { dist } else { -dist };
                    sr.top += g;
                    sr.bottom += g;
                }
                PopupAnimDir::FromBottom => {
                    sr.top += dist;
                    sr.bottom += dist;
                }
                PopupAnimDir::FromTop => {
                    sr.top -= dist;
                    sr.bottom -= dist;
                }
                PopupAnimDir::FromLeft => {
                    sr.left -= dist;
                    sr.right -= dist;
                }
                PopupAnimDir::FromRight => {
                    sr.left += dist;
                    sr.right += dist;
                }
                PopupAnimDir::ScaleOnly => {}
            }
            sr
        };

        let card_w = (card_rect.right - card_rect.left).max(40.0);
        let card_h = (card_rect.bottom - card_rect.top).max(40.0);
        // True concentric outer corner radius: inner (14px) + equal outer padding (16px) = 30px!
        let card_radius = if is_fs { 0.0 } else { 30.0 };
        let lk = look::now();
        let is_black = cfg.theme == crate::config::AppTheme::Black || (lk.from_host && lk.theme.is_black());
        let is_light = if lk.from_host {
            lk.theme.is_light()
        } else {
            cfg.theme == crate::config::AppTheme::Light || cfg.light_theme
        };
        let fg_rgb = if is_light { [0.08, 0.08, 0.10] } else { [1.0, 1.0, 1.0] };
        let fg_muted = if is_light { [0.38, 0.40, 0.46] } else { [0.68, 0.71, 0.78] };
        unsafe {
            let _ = SetWindowRgn(hwnd, HRGN::default(), false);
        }
        let mut zones = PlayerZones {
            card: card_rect,
            ..Default::default()
        };

        unsafe {
            let rt = &self.surface.rt;
            let factory = &self.surface.d2d_factory;
            let icons = &self.surface.icons;

            let card_rr = D2D1_ROUNDED_RECT {
                rect: card_rect,
                radiusX: card_radius,
                radiusY: card_radius,
            };

            // 1. Real Frosted-Glass Backdrop Blur clipped cleanly to 30px rounded corners!
            if !is_fs && cfg.popup_blur {
                if let Some(ref b_bmp) = self.backdrop_bitmap {
                    with_rounded_clip(factory, rt, card_rect, card_radius, || {
                        let dst = D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: dip_w,
                            bottom: dip_h,
                        };
                        rt.DrawBitmap(
                            b_bmp,
                            Some(&dst),
                            alpha,
                            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                            None,
                        );
                    });
                }
            }

            // 2. Card Base + Ambient Mesh (AppleCentered removed — always use clean WindhawkCard in Popup!)
            let is_windhawk_card = !is_fs;
            let blur_alpha = if !is_fs && cfg.popup_blur {
                0.54
            } else if is_fs && cfg.fs_blur {
                0.78
            } else {
                0.97
            };
            let base_bg = if is_black {
                color(0.0, 0.0, 0.0, (if is_fs { 1.0 } else { 0.98 }) * alpha)
            } else if is_light {
                color(
                    0.968,
                    0.968,
                    0.978,
                    (if is_fs { 0.97 } else { 0.94 }) * alpha,
                )
            } else if is_windhawk_card {
                color(0.110, 0.110, 0.118, blur_alpha * alpha)
            } else {
                color(0.080, 0.082, 0.092, blur_alpha * alpha)
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&base_bg, None) {
                rt.FillRoundedRectangle(&card_rr, &bg);
            }

            let glow_mul = if is_light {
                0.12
            } else if is_windhawk_card {
                cfg.cover_glow_strength * 0.55
            } else {
                1.0
            };
            if glow_mul > 0.02 {
                let pulse = 1.0 + self.smooth_bass * 0.28 * cfg.fs_bass_pulse;
                let glows = [
                    (
                        card_rect.left + card_w * 0.35,
                        card_rect.top + card_h * 0.28,
                        card_w.max(card_h) * 0.55 * pulse,
                        acc,
                        0.32 * glow_mul * alpha,
                    ),
                    (
                        card_rect.left + card_w * 0.72,
                        card_rect.top + card_h * 0.70,
                        card_w.max(card_h) * 0.58,
                        sec,
                        0.34 * glow_mul * alpha,
                    ),
                ];
                for (gx, gy, gr, gc, ga) in glows {
                    let stops = [
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: color(gc[0], gc[1], gc[2], ga),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: color(gc[0], gc[1], gc[2], 0.0),
                        },
                    ];
                    if let Ok(gs) = rt.CreateGradientStopCollection(
                        &stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    ) {
                        let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                            center: D2D_POINT_2F { x: gx, y: gy },
                            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                            radiusX: gr,
                            radiusY: gr,
                        };
                        if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                            rt.FillRoundedRectangle(&card_rr, &rb);
                        }
                    }
                }
            }

            if is_windhawk_card {
                // ==================== WINDHAWK CARD POPUP (EQUAL 16px PADDING ALL SIDES) ====================
                let pad = 16.0f32;
                let inner_l = card_rect.left + pad;
                let inner_r = card_rect.right - pad;
                let _inner_w = inner_r - inner_l;

                // Optional Multi-Session Source Switcher Header (`‹  SoundCloud • 1/2  ›`, centered!)
                let mut art_top = card_rect.top + pad;
                if media.session_count > 1 {
                    let pill_w = 220.0f32;
                    let pill_h = 26.0f32;
                    let pill_rc = D2D_RECT_F {
                        left: (inner_l + inner_r - pill_w) * 0.5,
                        top: card_rect.top + pad,
                        right: (inner_l + inner_r + pill_w) * 0.5,
                        bottom: card_rect.top + pad + pill_h,
                    };
                    let mid_x = (pill_rc.left + pill_rc.right) * 0.5;
                    zones.prev_session = D2D_RECT_F {
                        left: pill_rc.left,
                        top: pill_rc.top,
                        right: mid_x,
                        bottom: pill_rc.bottom,
                    };
                    zones.next_session = D2D_RECT_F {
                        left: mid_x,
                        top: pill_rc.top,
                        right: pill_rc.right,
                        bottom: pill_rc.bottom,
                    };
                    let hov = hover == PlayerHit::PrevSession || hover == PlayerHit::NextSession;
                    if let Ok(sb) = rt.CreateSolidColorBrush(
                        &color(
                            fg_rgb[0],
                            fg_rgb[1],
                            fg_rgb[2],
                            (if hov { 0.14 } else { 0.07 }) * alpha,
                        ),
                        None,
                    ) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: pill_rc,
                                radiusX: 13.0,
                                radiusY: 13.0,
                            },
                            &sb,
                        );
                    }
                    if let Ok(srim) = rt.CreateSolidColorBrush(
                        &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * alpha),
                        None,
                    ) {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: pill_rc,
                                radiusX: 13.0,
                                radiusY: 13.0,
                            },
                            &srim,
                            1.0,
                            None,
                        );
                    }
                    let lbl = format!(
                        "{}  •  {}/{}",
                        media.source_display_name,
                        media.session_index + 1,
                        media.session_count
                    );
                    let txt_w = self.surface.measure_text_width(&lbl, &self.source_fmt);
                    let group_w = 16.0 + 6.0 + txt_w;
                    let pill_cx = (pill_rc.left + pill_rc.right) * 0.5;
                    let ico_l = (pill_cx - group_w * 0.5).max(pill_rc.left + 26.0);
                    icons.draw_source_icon(
                        rt,
                        D2D_RECT_F {
                            left: ico_l,
                            top: pill_rc.top + 4.0,
                            right: ico_l + 16.0,
                            bottom: pill_rc.bottom - 4.0,
                        },
                        16.0,
                        &media.source_display_name,
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.88 * alpha),
                    );
                    if let Ok(sfg) = rt.CreateSolidColorBrush(
                        &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.94 * alpha),
                        None,
                    ) {
                        let l_arr: Vec<u16> = "‹".encode_utf16().collect();
                        let r_arr: Vec<u16> = "›".encode_utf16().collect();
                        rt.DrawText(
                            &l_arr,
                            &self.source_fmt,
                            &D2D_RECT_F {
                                left: pill_rc.left + 6.0,
                                top: pill_rc.top,
                                right: pill_rc.left + 24.0,
                                bottom: pill_rc.bottom,
                            },
                            &sfg,
                            Default::default(),
                            Default::default(),
                        );
                        rt.DrawText(
                            &r_arr,
                            &self.source_fmt,
                            &D2D_RECT_F {
                                left: pill_rc.right - 24.0,
                                top: pill_rc.top,
                                right: pill_rc.right - 6.0,
                                bottom: pill_rc.bottom,
                            },
                            &sfg,
                            Default::default(),
                            Default::default(),
                        );
                        let w_str: Vec<u16> = lbl.encode_utf16().collect();
                        rt.DrawText(
                            &w_str,
                            &self.source_fmt,
                            &D2D_RECT_F {
                                left: ico_l + 22.0,
                                top: pill_rc.top,
                                right: ico_l + 22.0 + txt_w + 4.0,
                                bottom: pill_rc.bottom,
                            },
                            &sfg,
                            Default::default(),
                            Default::default(),
                        );
                    }
                    art_top = pill_rc.bottom + 10.0;
                }

                // 1) Exact 1:1 Square Cover Art (`inner_w × inner_w = 312×312`, zero cropping!)
                let art_h = inner_r - inner_l;
                let art_raw = D2D_RECT_F {
                    left: inner_l,
                    top: art_top,
                    right: inner_r,
                    bottom: art_top + art_h,
                };
                let art_rect = scale_rect_about_center(art_raw, self.cover_scale.value);
                let is_vinyl = cfg.popup_vinyl;
                let art_rad = if is_vinyl { art_h * 0.5 } else { 14.0 };

                let draw_art_rect = if is_vinyl {
                    let cx = (art_rect.left + art_rect.right) * 0.5;
                    let cy = (art_rect.top + art_rect.bottom) * 0.5;
                    let r = (art_rect.bottom - art_rect.top) * 0.5;
                    D2D_RECT_F {
                        left: cx - r,
                        top: cy - r,
                        right: cx + r,
                        bottom: cy + r,
                    }
                } else {
                    art_rect
                };

                // Full-Card background visualizer (pixel-perfectly clipped to rounded popup card!)
                if cfg.popup_vis_placement == PopupVisPlacement::FullCard && media.is_playing {
                    with_rounded_clip(factory, rt, card_rect, card_radius, || {
                        let vm = if cfg.popup_vis_mode == VisualizerMode::Off {
                            VisualizerMode::Wave
                        } else {
                            cfg.popup_vis_mode
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            vm,
                            cfg.popup_vis_dir,
                            bars,
                            D2D_RECT_F {
                                left: card_rect.left,
                                top: card_rect.top + card_h * 0.56,
                                right: card_rect.right,
                                bottom: card_rect.bottom,
                            },
                            acc,
                            cfg.vis_opacity * 0.38 * alpha,
                            cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        );
                    });
                }

                // Behind-Cover Beat Aura (Windhawk style — soft pulsing halo behind the cover art!)
                if cfg.popup_vis_placement == PopupVisPlacement::AroundCover && media.is_playing {
                    draw_visualizer_around_rect(
                        rt,
                        bars,
                        draw_art_rect,
                        art_rad,
                        acc,
                        cfg.vis_opacity * alpha,
                        cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        18.0,
                    );
                }

                // Soft smooth ambient glow behind the 1:1 cover art (strictly clipped inside the popup card!)
                if cfg.cover_glow_strength > 0.02 {
                    let g_cx = (art_rect.left + art_rect.right) * 0.5;
                    let g_cy = (art_rect.top + art_rect.bottom) * 0.5;
                    let g_rad = (art_rect.right - art_rect.left) * 0.78;
                    let g_str = cfg.cover_glow_strength.max(0.45);
                    with_rounded_clip(factory, rt, card_rect, card_radius, || {
                        draw_radial_glow(rt, g_cx, g_cy, g_rad, acc, 0.52 * g_str * alpha);
                    });
                }

                if let Some(ref bmp) = self.cover_bitmap {
                    let cf = 1.0 - (1.0 - self.cover_fade).powi(3);
                    if self.cover_fade < 1.0 {
                        if let Some(ref prev_bmp) = self.prev_cover_bitmap {
                            draw_rounded_bitmap(
                                rt,
                                prev_bmp,
                                draw_art_rect,
                                art_rad,
                                if is_vinyl { self.vinyl_angle } else { 0.0 },
                                alpha,
                            );
                        }
                    }
                    draw_rounded_bitmap(
                        rt,
                        bmp,
                        draw_art_rect,
                        art_rad,
                        if is_vinyl { self.vinyl_angle } else { 0.0 },
                        alpha * cf,
                    );
                } else if is_vinyl {
                    // Spinning vinyl record when no cover art is present in Popup Vinyl mode
                    if self.vinyl_bitmap.is_none() {
                        const VINYL_PNG: &[u8] = include_bytes!("../media/vinyl.png");
                        self.vinyl_bitmap = self
                            .surface
                            .decode_bitmap(VINYL_PNG)
                            .or_else(|| create_realistic_vinyl_bitmap(rt));
                    }
                    let vcx = (draw_art_rect.left + draw_art_rect.right) * 0.5;
                    let vcy = (draw_art_rect.top + draw_art_rect.bottom) * 0.5;
                    let vr = (draw_art_rect.right - draw_art_rect.left) * 0.5;
                    if let Some(ref vbmp) = self.vinyl_bitmap {
                        draw_rounded_bitmap(rt, vbmp, draw_art_rect, vr, 0.0, alpha);
                    }
                    let rad_ang = self.vinyl_angle.to_radians();
                    if let Ok(gb) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.09 * alpha), None) {
                        for k in 0..6 {
                            let a = rad_ang + (k as f32) * (std::f32::consts::TAU / 6.0);
                            rt.DrawLine(
                                D2D_POINT_2F { x: vcx + a.cos() * vr * 0.42, y: vcy + a.sin() * vr * 0.42 },
                                D2D_POINT_2F { x: vcx + a.cos() * vr * 0.88, y: vcy + a.sin() * vr * 0.88 },
                                &gb,
                                1.2,
                                None,
                            );
                        }
                    }
                    if let Ok(lb) = rt.CreateSolidColorBrush(&color(0.93, 0.91, 0.84, 1.0 * alpha), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: vr * 0.34, radiusY: vr * 0.34 },
                            &lb,
                        );
                    }
                    if let Ok(hb) = rt.CreateSolidColorBrush(&color(0.05, 0.05, 0.06, 0.98 * alpha), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: 4.5, radiusY: 4.5 },
                            &hb,
                        );
                    }
                } else {
                    // Frosted glass cover placeholder (matching the glass Play button style)
                    let rr = D2D1_ROUNDED_RECT {
                        rect: draw_art_rect,
                        radiusX: art_rad,
                        radiusY: art_rad,
                    };
                    let g_stops = if cfg.light_theme {
                        [
                            D2D1_GRADIENT_STOP { position: 0.0, color: color(1.0, 1.0, 1.0, 0.78 * alpha) },
                            D2D1_GRADIENT_STOP { position: 1.0, color: color(0.90, 0.91, 0.94, 0.56 * alpha) },
                        ]
                    } else {
                        [
                            D2D1_GRADIENT_STOP { position: 0.0, color: color(1.0, 1.0, 1.0, 0.14 * alpha) },
                            D2D1_GRADIENT_STOP { position: 1.0, color: color(1.0, 1.0, 1.0, 0.05 * alpha) },
                        ]
                    };
                    if let Ok(gs) = rt.CreateGradientStopCollection(&g_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                        let lp = windows::Win32::Graphics::Direct2D::D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: draw_art_rect.left, y: draw_art_rect.top },
                            endPoint: D2D_POINT_2F { x: draw_art_rect.right, y: draw_art_rect.bottom },
                        };
                        if let Ok(gb) = rt.CreateLinearGradientBrush(&lp, None, &gs) {
                            rt.FillRoundedRectangle(&rr, &gb);
                        }
                    }
                    let brd_col = if cfg.light_theme {
                        color(0.0, 0.0, 0.0, 0.10 * alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.20 * alpha)
                    };
                    if let Ok(bb) = rt.CreateSolidColorBrush(&brd_col, None) {
                        rt.DrawRoundedRectangle(&rr, &bb, 1.15, None);
                    }
                    let note_col = if cfg.light_theme {
                        color(0.32, 0.34, 0.38, 1.0 * alpha)
                    } else {
                        color(0.76, 0.78, 0.82, 1.0 * alpha)
                    };
                    icons.draw_music_note(rt, draw_art_rect, 46.0, note_col);
                }
                if self.cover_bitmap.is_none() && self.cover_fade < 1.0 {
                    if let Some(ref prev_bmp) = self.prev_cover_bitmap {
                        let cf = 1.0 - (1.0 - self.cover_fade).powi(3);
                        draw_rounded_bitmap(
                            rt,
                            prev_bmp,
                            draw_art_rect,
                            art_rad,
                            if is_vinyl { self.vinyl_angle } else { 0.0 },
                            alpha * (1.0 - cf).max(0.0),
                        );
                    }
                }

                // Inside-Cover visualizer (pixel-perfectly clipped to cover art's rounded corners!)
                if cfg.popup_vis_placement == PopupVisPlacement::InsideCover && media.is_playing {
                    let vp = cfg.popup_vis_padding.clamp(0.0, 24.0);
                    with_rounded_clip(factory, rt, draw_art_rect, art_rad, || {
                        let vis_rc = D2D_RECT_F {
                            left: draw_art_rect.left + vp,
                            top: draw_art_rect.bottom - 38.0 - vp * 0.5,
                            right: draw_art_rect.right - vp,
                            bottom: draw_art_rect.bottom - vp * 0.5,
                        };
                        let vm = if cfg.popup_vis_mode == VisualizerMode::Off {
                            VisualizerMode::Bars
                        } else {
                            cfg.popup_vis_mode
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            vm,
                            cfg.popup_vis_dir,
                            bars,
                            vis_rc,
                            [1.0, 1.0, 1.0],
                            cfg.vis_opacity * 0.85 * alpha,
                            cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        );
                    });
                }

                if cfg.show_border {
                    if let Ok(ab) =
                        rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.09 * alpha), None)
                    {
                        rt.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: draw_art_rect,
                                radiusX: art_rad,
                                radiusY: art_rad,
                            },
                            &ab,
                            1.0,
                            None,
                        );
                    }
                }

                // Optional Inner Frosted Fluent Sub-Card (equal 16px bottom padding & generous 16px inner padding!)
                let fluent_card_rc = D2D_RECT_F {
                    left: inner_l,
                    top: art_raw.bottom + 12.0,
                    right: inner_r,
                    bottom: card_rect.bottom - pad,
                };
                if cfg.popup_fluent_card {
                    let f_rr = D2D1_ROUNDED_RECT {
                        rect: fluent_card_rc,
                        radiusX: 14.0,
                        radiusY: 14.0,
                    };
                    let sub_bg = if is_light {
                        color(1.0, 1.0, 1.0, 0.96 * alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.065 * alpha)
                    };
                    if let Ok(fb) = rt.CreateSolidColorBrush(&sub_bg, None) {
                        rt.FillRoundedRectangle(&f_rr, &fb);
                    }
                    if is_light {
                        if let Ok(fbr) = rt.CreateSolidColorBrush(&color(0.0, 0.0, 0.0, 0.08 * alpha), None) {
                            rt.DrawRoundedRectangle(&f_rr, &fbr, 1.0, None);
                        }
                    }
                    if cfg.popup_vis_placement == PopupVisPlacement::InsideFluentCard
                        && self.vis_fade > 0.01
                    {
                        with_rounded_clip(factory, rt, fluent_card_rc, 14.0, || {
                            let vm = if cfg.popup_vis_mode == VisualizerMode::Off {
                                VisualizerMode::Wave
                            } else {
                                cfg.popup_vis_mode
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                vm,
                                cfg.popup_vis_dir,
                                bars,
                                D2D_RECT_F {
                                    left: fluent_card_rc.left,
                                    top: fluent_card_rc.top,
                                    right: fluent_card_rc.right,
                                    bottom: fluent_card_rc.bottom,
                                },
                                acc,
                                cfg.vis_opacity * 0.42 * alpha * self.vis_fade,
                                cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                            );
                        });
                    }
                    if cfg.show_border {
                        let sub_br = if is_light {
                            color(0.0, 0.0, 0.0, 0.09 * alpha)
                        } else {
                            color(1.0, 1.0, 1.0, 0.10 * alpha)
                        };
                        if let Ok(fbr) = rt.CreateSolidColorBrush(&sub_br, None) {
                            rt.DrawRoundedRectangle(&f_rr, &fbr, 1.0, None);
                        }
                    }
                }

                // 2) Left-Aligned Title + Artist Row with Right-Side Action Icons
                let sub_pad = if cfg.popup_fluent_card { 16.0 } else { 0.0 };
                let inner_l = inner_l + sub_pad;
                let inner_r = inner_r - sub_pad;
                let inner_w = inner_r - inner_l;
                let row_y = art_raw.bottom + if cfg.popup_fluent_card { 24.0 } else { 14.0 };
                let btn_box = 30.0f32;
                let set_r = D2D_RECT_F {
                    left: inner_r - btn_box,
                    top: row_y + 6.0,
                    right: inner_r,
                    bottom: row_y + 6.0 + btn_box,
                };
                let fs_r = D2D_RECT_F {
                    left: set_r.left - 6.0 - btn_box,
                    top: row_y + 6.0,
                    right: set_r.left - 6.0,
                    bottom: row_y + 6.0 + btn_box,
                };
                zones.settings = set_r;
                zones.toggle_fs = fs_r;

                for (r, hit) in [
                    (fs_r, PlayerHit::ToggleFullscreen),
                    (set_r, PlayerHit::OpenSettings),
                ] {
                    if hover == hit {
                        if let Ok(hb) =
                            rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10 * alpha), None)
                        {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: r,
                                    radiusX: 8.0,
                                    radiusY: 8.0,
                                },
                                &hb,
                            );
                        }
                    }
                }
                icons.draw_fullscreen_toggle(
                    rt,
                    fs_r,
                    16.5,
                    false,
                    color(
                        fg_rgb[0],
                        fg_rgb[1],
                        fg_rgb[2],
                        (if hover == PlayerHit::ToggleFullscreen {
                            1.0
                        } else {
                            0.78
                        }) * alpha,
                    ),
                );
                icons.draw_sliders(
                    rt,
                    set_r,
                    17.5,
                    color(
                        fg_rgb[0],
                        fg_rgb[1],
                        fg_rgb[2],
                        (if hover == PlayerHit::OpenSettings {
                            1.0
                        } else {
                            0.78
                        }) * alpha,
                    ),
                );

                let title_txt = if media.has_session && !media.title.is_empty() {
                    media.title.as_str()
                } else {
                    "Usagi Island"
                };
                let artist_txt = if media.has_session && !media.artist.is_empty() {
                    media.artist.as_str()
                } else {
                    tr("Нет активного медиа", "No active media")
                };

                let text_max_r = fs_r.left - 10.0;
                let avail_tw = (text_max_r - inner_l).max(20.0);
                let measured_tw = self
                    .surface
                    .measure_text_width(title_txt, &self.title_left_fmt);
                self.marquee.reset_if_changed(title_txt);
                self.marquee
                    .step(dt, (measured_tw - avail_tw).max(0.0), cfg.marquee_titles);

                let t_clip = D2D_RECT_F {
                    left: inner_l,
                    top: row_y,
                    right: text_max_r,
                    bottom: row_y + 24.0,
                };
                rt.PushAxisAlignedClip(&t_clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                if let Ok(tb) = rt.CreateSolidColorBrush(
                    &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], alpha),
                    None,
                ) {
                    let tw: Vec<u16> = title_txt.encode_utf16().collect();
                    rt.DrawText(
                        &tw,
                        &self.title_left_fmt,
                        &D2D_RECT_F {
                            left: inner_l - self.marquee.offset,
                            top: t_clip.top,
                            right: inner_l - self.marquee.offset + measured_tw.max(avail_tw) + 12.0,
                            bottom: t_clip.bottom,
                        },
                        &tb,
                        Default::default(),
                        Default::default(),
                    );
                }
                rt.PopAxisAlignedClip();

                if let Ok(ab) =
                    rt.CreateSolidColorBrush(&color(0.68, 0.71, 0.78, 0.88 * alpha), None)
                {
                    let aw: Vec<u16> = artist_txt.encode_utf16().collect();
                    rt.DrawText(
                        &aw,
                        &self.artist_left_fmt,
                        &D2D_RECT_F {
                            left: inner_l,
                            top: row_y + 24.0,
                            right: text_max_r,
                            bottom: row_y + 44.0,
                        },
                        &ab,
                        Default::default(),
                        Default::default(),
                    );
                }

                // 3) Rounded Seek Bar + Time Labels (`1:11` ... `2:58`)
                let seek_y = row_y + 58.0;
                zones.seek_bar = D2D_RECT_F {
                    left: inner_l,
                    top: seek_y - 8.0,
                    right: inner_r,
                    bottom: seek_y + 14.0,
                };
                let ratio = scrub_override
                    .map(|r| r.clamp(0.0, 1.0) as f32)
                    .unwrap_or(self.smooth_ratio);
                let sh_t = self.seek_hover_spring.value.clamp(0.0, 1.2);
                let track_h = 4.2 + 1.8 * sh_t;

                let track_col = color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * alpha);
                if let Ok(tr_b) = rt.CreateSolidColorBrush(&track_col, None) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: inner_l,
                                top: seek_y - track_h * 0.5,
                                right: inner_r,
                                bottom: seek_y + track_h * 0.5,
                            },
                            radiusX: track_h * 0.5,
                            radiusY: track_h * 0.5,
                        },
                        &tr_b,
                    );
                }
                let kx = inner_l + inner_w * ratio;
                if cfg.popup_progress_glow && kx > inner_l + 1.0 {
                    for (pad_g, op_g) in [(4.5f32, 0.14f32), (2.2f32, 0.24f32)] {
                        if let Ok(gb) = rt.CreateSolidColorBrush(
                            &color(acc[0], acc[1], acc[2], op_g * alpha),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        left: inner_l - 1.0,
                                        top: seek_y - track_h * 0.5 - pad_g,
                                        right: kx + 1.0,
                                        bottom: seek_y + track_h * 0.5 + pad_g,
                                    },
                                    radiusX: track_h * 0.5 + pad_g,
                                    radiusY: track_h * 0.5 + pad_g,
                                },
                                &gb,
                            );
                        }
                    }
                }
                if let Ok(fl_b) =
                    rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.95 * alpha), None)
                {
                    if kx > inner_l + 1.0 {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: inner_l,
                                    top: seek_y - track_h * 0.5,
                                    right: kx,
                                    bottom: seek_y + track_h * 0.5,
                                },
                                radiusX: track_h * 0.5,
                                radiusY: track_h * 0.5,
                            },
                            &fl_b,
                        );
                    }
                    // Always-visible luminous accent thumb with smooth radial gradient glow!
                    let thumb_r = 5.0 + 1.1 * sh_t;
                    let glow_r = thumb_r + 9.0;
                    let t_stops = [
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: color(acc[0], acc[1], acc[2], 0.45 * alpha),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 0.55,
                            color: color(acc[0], acc[1], acc[2], 0.16 * alpha),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: color(acc[0], acc[1], acc[2], 0.0),
                        },
                    ];
                    if let Ok(gs) = rt.CreateGradientStopCollection(
                        &t_stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    ) {
                        let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                            center: D2D_POINT_2F { x: kx, y: seek_y },
                            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                            radiusX: glow_r,
                            radiusY: glow_r,
                        };
                        if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F { x: kx, y: seek_y },
                                    radiusX: glow_r,
                                    radiusY: glow_r,
                                },
                                &rb,
                            );
                        }
                    }
                    if let Ok(tb_c) = rt.CreateSolidColorBrush(
                        &color(
                            (acc[0] + 0.18).min(1.0),
                            (acc[1] + 0.18).min(1.0),
                            (acc[2] + 0.18).min(1.0),
                            alpha,
                        ),
                        None,
                    ) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: kx, y: seek_y },
                                radiusX: thumb_r,
                                radiusY: thumb_r,
                            },
                            &tb_c,
                        );
                    }
                }

                let shown_pos = scrub_override
                    .map(|r| r * media.duration_secs)
                    .unwrap_or_else(|| media.live_position_secs());
                if let Ok(t_b) =
                    rt.CreateSolidColorBrush(&color(0.68, 0.71, 0.78, 0.85 * alpha), None)
                {
                    let lt: Vec<u16> = fmt_time(shown_pos).encode_utf16().collect();
                    let rt_txt: Vec<u16> = fmt_time(media.duration_secs).encode_utf16().collect();
                    let trc = D2D_RECT_F {
                        left: inner_l,
                        top: seek_y + 9.0,
                        right: inner_r,
                        bottom: seek_y + 26.0,
                    };
                    rt.DrawText(
                        &lt,
                        &self.time_left_fmt,
                        &trc,
                        &t_b,
                        Default::default(),
                        Default::default(),
                    );
                    rt.DrawText(
                        &rt_txt,
                        &self.time_right_fmt,
                        &trc,
                        &t_b,
                        Default::default(),
                        Default::default(),
                    );
                }

                // 4) Bottom Transport Row: smooth morph between 4-icon and 7-icon symmetric layout!
                let ctrl_cy = seek_y + 56.0;
                let cx = (inner_l + inner_r) * 0.5;
                let bt = self.bridge_t.clamp(0.0, 1.0);
                let show_shuf_rep = bt > 0.02;
                let ba = alpha * bt;
                let bsc = 0.72 + 0.28 * bt;

                let p_sz = 50.0 + (44.0 - 50.0) * bt;
                let s_sz = 36.0 + (30.0 - 36.0) * bt;
                let gap_s = 18.0 + (10.0 - 18.0) * bt;
                let a_sz = 26.0f32;
                let gap_a = 8.0 * bt;

                let play_r = D2D_RECT_F {
                    left: cx - p_sz * 0.5,
                    top: ctrl_cy - p_sz * 0.5,
                    right: cx + p_sz * 0.5,
                    bottom: ctrl_cy + p_sz * 0.5,
                };
                let prev_r = D2D_RECT_F {
                    left: play_r.left - gap_s - s_sz,
                    top: ctrl_cy - s_sz * 0.5,
                    right: play_r.left - gap_s,
                    bottom: ctrl_cy + s_sz * 0.5,
                };
                let next_r = D2D_RECT_F {
                    left: play_r.right + gap_s,
                    top: ctrl_cy - s_sz * 0.5,
                    right: play_r.right + gap_s + s_sz,
                    bottom: ctrl_cy + s_sz * 0.5,
                };
                let shuf_r = D2D_RECT_F {
                    left: prev_r.left - gap_a - a_sz,
                    top: ctrl_cy - a_sz * 0.5,
                    right: prev_r.left - gap_a,
                    bottom: ctrl_cy + a_sz * 0.5,
                };
                let rep_r = D2D_RECT_F {
                    left: next_r.right + gap_a,
                    top: ctrl_cy - a_sz * 0.5,
                    right: next_r.right + gap_a + a_sz,
                    bottom: ctrl_cy + a_sz * 0.5,
                };
                zones.play_pause = play_r;
                zones.prev = prev_r;
                zones.next = next_r;
                if show_shuf_rep {
                    if media.bridge_connected {
                        if media.can_shuffle {
                            zones.shuffle = shuf_r;
                        }
                        if media.can_repeat {
                            zones.repeat = rep_r;
                        }
                    }
                    // Like (Heart) on the far LEFT, mirroring Volume on the far RIGHT!
                    let like_cx = inner_l + 14.0 - (1.0 - bt) * 6.0;
                    let like_r = D2D_RECT_F {
                        left: like_cx - 14.0,
                        top: ctrl_cy - 14.0,
                        right: like_cx + 14.0,
                        bottom: ctrl_cy + 14.0,
                    };
                    if media.bridge_connected {
                        zones.like = like_r;
                    }
                    // Hover plate
                    if self.hov_like > 0.01 {
                        let lrr = D2D1_ROUNDED_RECT {
                            rect: like_r,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        };
                        if let Ok(hb) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.10 * self.hov_like * ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(&lrr, &hb);
                        }
                    }
                    // Immersive particle burst & crimson glow when liked!
                    if self.like_burst < 0.99 {
                        let lbt = self.like_burst;
                        let ease = 1.0 - (1.0 - lbt).powi(3);
                        let fade = (1.0 - lbt).max(0.0) * ba;
                        draw_radial_glow(
                            rt,
                            like_cx,
                            ctrl_cy,
                            10.0 + 16.0 * ease,
                            [0.98, 0.25, 0.38],
                            0.42 * fade,
                        );
                        if let Ok(pb) = rt.CreateSolidColorBrush(&color(1.0, 0.36, 0.48, fade), None) {
                            for k in 0..6 {
                                let ang = (k as f32) * (std::f32::consts::TAU / 6.0) - 0.3;
                                let dist = 6.0 + 14.0 * ease;
                                let pr = (2.1 * (1.0 - lbt)).max(0.4);
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: D2D_POINT_2F {
                                            x: like_cx + ang.cos() * dist,
                                            y: ctrl_cy + ang.sin() * dist,
                                        },
                                        radiusX: pr,
                                        radiusY: pr,
                                    },
                                    &pb,
                                );
                            }
                        }
                    }
                    let l_col = if media.liked {
                        color(0.96, 0.28, 0.38, ba)
                    } else {
                        color(
                            fg_rgb[0],
                            fg_rgb[1],
                            fg_rgb[2],
                            (0.65 + 0.32 * self.hov_like) * ba,
                        )
                    };
                    let l_sz = (15.5 * self.like_scale.value * bsc).clamp(9.0, 22.0);
                    icons.draw_heart(factory, rt, like_r, l_sz, media.liked, l_col);
                }

                // Translucent frosted glass Play/Pause button with smooth radial gradient bloom halo!
                let play_sr = scale_rect_about_center(play_r, self.play_btn_scale.value);
                let play_cx = (play_sr.left + play_sr.right) * 0.5;
                let play_rad = (play_sr.right - play_sr.left) * 0.5;
                let halo_r = (play_r.right - play_r.left) * 0.5 + 14.0;
                let h_stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.45,
                        color: color(acc[0], acc[1], acc[2], 0.26 * alpha),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.78,
                        color: color(acc[0], acc[1], acc[2], 0.08 * alpha),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: color(acc[0], acc[1], acc[2], 0.0),
                    },
                ];
                if let Ok(gs) = rt.CreateGradientStopCollection(
                    &h_stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                ) {
                    let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: D2D_POINT_2F { x: play_cx, y: ctrl_cy },
                        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                        radiusX: halo_r,
                        radiusY: halo_r,
                    };
                    if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: play_cx, y: ctrl_cy },
                                radiusX: halo_r,
                                radiusY: halo_r,
                            },
                            &rb,
                        );
                    }
                }
                // Live frosted-glass blur behind the Play button (blurs the visualizer wave underneath!)
                self.surface.draw_frosted_region(play_sr, play_rad, scale, 7, alpha);
                // Dark smoked-glass tint so Play button stays sleek and never blinds the eye
                let play_bg = if is_light {
                    color(0.96, 0.96, 0.98, (0.42 + 0.12 * self.hov_play) * alpha)
                } else {
                    color(
                        0.24 + acc[0] * 0.12,
                        0.24 + acc[1] * 0.12,
                        0.27 + acc[2] * 0.12,
                        (0.34 + 0.10 * self.hov_play) * alpha,
                    )
                };
                if let Ok(pb) = rt.CreateSolidColorBrush(&play_bg, None) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: play_cx, y: ctrl_cy },
                            radiusX: play_rad,
                            radiusY: play_rad,
                        },
                        &pb,
                    );
                }
                if let Ok(pbr) = rt.CreateSolidColorBrush(
                    &color(acc[0], acc[1], acc[2], (0.72 + 0.24 * self.hov_play) * alpha),
                    None,
                ) {
                    rt.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: play_cx, y: ctrl_cy },
                            radiusX: play_rad,
                            radiusY: play_rad,
                        },
                        &pbr,
                        1.5,
                        None,
                    );
                }
                icons.draw_play_pause_morph(
                    factory,
                    rt,
                    play_sr,
                    21.0 * self.play_btn_scale.value,
                    self.play_morph,
                    color(fg_rgb[0], fg_rgb[1], fg_rgb[2], alpha),
                );

                // Smoothly animated rounded-square hover plates for Shuffle / Prev / Next / Repeat!
                for (r, ht) in [
                    (shuf_r, self.hov_shuf),
                    (prev_r, self.hov_prev),
                    (next_r, self.hov_next),
                    (rep_r, self.hov_rep),
                ] {
                    if ht > 0.01 {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: r,
                            radiusX: 9.0,
                            radiusY: 9.0,
                        };
                        if let Ok(hb) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.10 * ht * alpha),
                            None,
                        ) {
                            rt.FillRoundedRectangle(&rr, &hb);
                        }
                        if let Ok(hbr) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.08 * ht * alpha),
                            None,
                        ) {
                            rt.DrawRoundedRectangle(&rr, &hbr, 1.0, None);
                        }
                    }
                }

                let prev_sr = scale_rect_about_center(prev_r, self.prev_btn_scale.value);
                let next_sr = scale_rect_about_center(next_r, self.next_btn_scale.value);
                icons.draw_skip(
                    factory,
                    rt,
                    prev_sr,
                    20.5 * self.prev_btn_scale.value,
                    false,
                    color(
                        fg_rgb[0],
                        fg_rgb[1],
                        fg_rgb[2],
                        (if hover == PlayerHit::Prev { 1.0 } else { 0.90 }) * alpha,
                    ),
                );
                icons.draw_skip(
                    factory,
                    rt,
                    next_sr,
                    20.5 * self.next_btn_scale.value,
                    true,
                    color(
                        fg_rgb[0],
                        fg_rgb[1],
                        fg_rgb[2],
                        (if hover == PlayerHit::Next { 1.0 } else { 0.90 }) * alpha,
                    ),
                );

                if show_shuf_rep {
                    if media.can_shuffle && media.shuffle_active {
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: shuf_r,
                                    radiusX: 9.0,
                                    radiusY: 9.0,
                                },
                                &ab,
                            );
                        }
                    }
                    let shuf_col = if !media.can_shuffle {
                        color(fg_muted[0], fg_muted[1], fg_muted[2], 0.22 * ba)
                    } else if media.shuffle_active {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], ba)
                    } else {
                        color(
                            fg_muted[0],
                            fg_muted[1],
                            fg_muted[2],
                            (if hover == PlayerHit::Shuffle {
                                0.95
                            } else {
                                0.55
                            }) * ba,
                        )
                    };
                    icons.draw_shuffle(factory, rt, shuf_r, 17.0 * bsc, shuf_col);

                    if media.can_repeat && media.repeat_mode > 0 {
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: rep_r,
                                    radiusX: 9.0,
                                    radiusY: 9.0,
                                },
                                &ab,
                            );
                        }
                    }
                    let rep_col = if !media.can_repeat {
                        color(fg_muted[0], fg_muted[1], fg_muted[2], 0.22 * ba)
                    } else if media.repeat_mode > 0 {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], ba)
                    } else {
                        color(
                            fg_muted[0],
                            fg_muted[1],
                            fg_muted[2],
                            (if hover == PlayerHit::Repeat {
                                0.95
                            } else {
                                0.55
                            }) * ba,
                        )
                    };
                    icons.draw_repeat(factory, rt, rep_r, 17.0 * bsc, rep_col);
                    if media.repeat_mode == 2 {
                        if let Ok(bb) = rt.CreateSolidColorBrush(&rep_col, None) {
                            let one: Vec<u16> = "1".encode_utf16().collect();
                            rt.DrawText(
                                &one,
                                &self.badge_fmt,
                                &rep_r,
                                &bb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                }

                // 5) Per-App Volume Control: Bottom Bar OR Compact Right Hover Button (slides UP, matching Fullscreen style!)
                if cfg.popup_volume_style == crate::config::PopupVolumeStyle::HoverButton {
                    if let Some(target_vol) = media.app_volume {
                        self.smooth_vol =
                            lerp(self.smooth_vol, target_vol.clamp(0.0, 1.0), (dt * 16.0).min(1.0));
                        let vol = self.smooth_vol;
                        // Flush right-aligned with comfortable breathing room for 100% label
                        let v_cx = inner_r - 16.0;
                        let icon_rc = D2D_RECT_F {
                            left: v_cx - 14.0,
                            top: ctrl_cy - 14.0,
                            right: v_cx + 14.0,
                            bottom: ctrl_cy + 14.0,
                        };
                        let vol_open_target =
                            if matches!(hover, PlayerHit::VolumeBar | PlayerHit::VolumeIcon) {
                                1.0
                            } else {
                                0.0
                            };
                        self.fs_vol_expand =
                            lerp(self.fs_vol_expand, vol_open_target, (dt * 14.0).clamp(0.06, 0.45));
                        let exp = self.fs_vol_expand;

                        // Unified frosted pill expanding UPWARD from the speaker icon (1:1 Fullscreen look!)
                        if exp > 0.02 {
                            let pill_w = 46.0f32;
                            let pill_b = icon_rc.bottom + 10.0;
                            let pill_h = 48.0 + 150.0 * exp;
                            let pill_t = pill_b - pill_h;
                            let pill_rc = D2D_RECT_F {
                                left: v_cx - pill_w * 0.5,
                                top: pill_t,
                                right: v_cx + pill_w * 0.5,
                                bottom: pill_b,
                            };
                            let pill_rr = D2D1_ROUNDED_RECT {
                                rect: pill_rc,
                                radiusX: pill_w * 0.5,
                                radiusY: pill_w * 0.5,
                            };
                            // Subtle elevation shadow behind pill
                            draw_radial_glow(
                                rt,
                                v_cx,
                                (pill_t + pill_b) * 0.5,
                                pill_h * 0.55,
                                [0.0, 0.0, 0.0],
                                0.20 * exp * alpha,
                            );
                            // Live nested frosted-glass blur of cover art, text, icons & visualizer behind the pill!
                            self.surface.draw_frosted_region(pill_rc, pill_w * 0.5, scale, 9, exp * alpha);
                            // Cohesive smoked-glass matching Fullscreen pill + subtle track accent tint
                            let base_col = if is_light {
                                color(0.95, 0.95, 0.97, 0.52 * exp * alpha)
                            } else {
                                color(
                                    0.09 + acc[0] * 0.07,
                                    0.09 + acc[1] * 0.07,
                                    0.11 + acc[2] * 0.07,
                                    0.48 * exp * alpha,
                                )
                            };
                            if let Ok(bb) = rt.CreateSolidColorBrush(&base_col, None) {
                                rt.FillRoundedRectangle(&pill_rr, &bb);
                            }
                            // Subtle frosted sheen
                            if !is_light {
                                if let Ok(veil) = rt.CreateSolidColorBrush(
                                    &color(1.0, 1.0, 1.0, 0.05 * exp * alpha),
                                    None,
                                ) {
                                    rt.FillRoundedRectangle(&pill_rr, &veil);
                                }
                            }
                            if let Ok(pbr) = rt.CreateSolidColorBrush(
                                &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.18 * exp * alpha),
                                None,
                            ) {
                                rt.DrawRoundedRectangle(&pill_rr, &pbr, 1.0, None);
                            }
                            // Crisp Fullscreen-matching percentage label at top of unified pill
                            if exp > 0.55 {
                                let pct_str = format!("{}%", (vol * 100.0).round() as i32);
                                let pw_str: Vec<u16> = pct_str.encode_utf16().collect();
                                if let Ok(ptb) = rt.CreateSolidColorBrush(
                                    &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.90 * exp * alpha),
                                    None,
                                ) {
                                    rt.DrawText(
                                        &pw_str,
                                        &self.artist_center_fmt,
                                        &D2D_RECT_F {
                                            left: pill_rc.left,
                                            top: pill_t + 12.0,
                                            right: pill_rc.right,
                                            bottom: pill_t + 30.0,
                                        },
                                        &ptb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                            }
                            let tr_t = pill_t + 36.0;
                            let tr_b = (icon_rc.top - 10.0).max(tr_t + 4.0);
                            let tr_w = 3.8f32;
                            if let Ok(tb) = rt.CreateSolidColorBrush(
                                &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.20 * exp * alpha),
                                None,
                            ) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: v_cx - tr_w * 0.5,
                                            top: tr_t,
                                            right: v_cx + tr_w * 0.5,
                                            bottom: tr_b,
                                        },
                                        radiusX: tr_w * 0.5,
                                        radiusY: tr_w * 0.5,
                                    },
                                    &tb,
                                );
                            }
                            let ky = tr_b - (tr_b - tr_t) * vol;
                            if tr_b > ky + 1.0 {
                                if let Ok(fb) = rt.CreateSolidColorBrush(
                                    &color(acc[0], acc[1], acc[2], 0.95 * exp * alpha),
                                    None,
                                ) {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: v_cx - tr_w * 0.5,
                                                top: ky,
                                                right: v_cx + tr_w * 0.5,
                                                bottom: tr_b,
                                            },
                                            radiusX: tr_w * 0.5,
                                            radiusY: tr_w * 0.5,
                                        },
                                        &fb,
                                    );
                                }
                            }
                            if let Ok(kn) = rt.CreateSolidColorBrush(
                                &color(
                                    (acc[0] + 0.16).min(1.0),
                                    (acc[1] + 0.16).min(1.0),
                                    (acc[2] + 0.16).min(1.0),
                                    exp * alpha,
                                ),
                                None,
                            ) {
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: D2D_POINT_2F { x: v_cx, y: ky },
                                        radiusX: 5.0,
                                        radiusY: 5.0,
                                    },
                                    &kn,
                                );
                            }
                            zones.volume_vertical = true;
                            zones.volume_track_t = tr_t;
                            zones.volume_track_b = tr_b;
                            zones.volume_bar = D2D_RECT_F {
                                left: pill_rc.left - 4.0,
                                top: pill_rc.top - 4.0,
                                right: pill_rc.right + 4.0,
                                bottom: icon_rc.top,
                            };
                        } else {
                            zones.volume_vertical = true;
                            zones.volume_track_t = icon_rc.top - 110.0;
                            zones.volume_track_b = icon_rc.top - 16.0;
                            zones.volume_bar = D2D_RECT_F::default();
                        }

                        // Speaker icon drawn ON TOP of the unified frosted pill
                        let icon_col = color(
                            fg_rgb[0],
                            fg_rgb[1],
                            fg_rgb[2],
                            (0.76 + 0.24 * exp) * alpha,
                        );
                        if vol < 0.01 {
                            icons.draw_speaker(
                                factory,
                                rt,
                                icon_rc,
                                15.5,
                                color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.42 * alpha),
                            );
                            if let Ok(xb) = rt.CreateSolidColorBrush(&icon_col, None) {
                                rt.DrawLine(
                                    D2D_POINT_2F { x: v_cx - 7.0, y: ctrl_cy - 7.0 },
                                    D2D_POINT_2F { x: v_cx + 7.0, y: ctrl_cy + 7.0 },
                                    &xb,
                                    1.6,
                                    None,
                                );
                            }
                        } else {
                            icons.draw_speaker(factory, rt, icon_rc, 15.5, icon_col);
                        }
                        zones.volume_icon = icon_rc;
                    }
                } else if cfg.popup_volume_style == crate::config::PopupVolumeStyle::BarBottom {
                    if let Some(target_vol) = media.app_volume {
                        self.smooth_vol = lerp(self.smooth_vol, target_vol.clamp(0.0, 1.0), (dt * 16.0).min(1.0));
                        let vol = self.smooth_vol;
                        let vy = ctrl_cy + 44.0;
                        let vl = inner_l + 36.0;
                        let vr = inner_r - 36.0;
                        if vr > vl + 40.0 {
                            zones.volume_bar = D2D_RECT_F {
                                left: vl,
                                top: vy - 8.0,
                                right: vr,
                                bottom: vy + 10.0,
                            };
                            let spk_rc = D2D_RECT_F {
                                left: inner_l,
                                top: vy - 8.0,
                                right: inner_l + 16.0,
                                bottom: vy + 8.0,
                            };
                            zones.volume_icon = D2D_RECT_F {
                                left: inner_l - 4.0,
                                top: vy - 12.0,
                                right: inner_l + 22.0,
                                bottom: vy + 12.0,
                            };
                            let spk_col = color(
                                fg_muted[0],
                                fg_muted[1],
                                fg_muted[2],
                                (if hover == PlayerHit::VolumeIcon { 1.0 } else { 0.85 }) * alpha,
                            );
                            if vol < 0.01 {
                                icons.draw_speaker(
                                    factory,
                                    rt,
                                    spk_rc,
                                    15.0,
                                    color(fg_muted[0], fg_muted[1], fg_muted[2], 0.42 * alpha),
                                );
                                if let Ok(xb) = rt.CreateSolidColorBrush(&spk_col, None) {
                                    rt.DrawLine(
                                        D2D_POINT_2F { x: inner_l + 1.0, y: vy - 7.0 },
                                        D2D_POINT_2F { x: inner_l + 15.0, y: vy + 7.0 },
                                        &xb,
                                        1.6,
                                        None,
                                    );
                                }
                            } else {
                                icons.draw_speaker(factory, rt, spk_rc, 15.0, spk_col);
                            }
                            if let Ok(vtb) = rt.CreateSolidColorBrush(
                                &color(fg_muted[0], fg_muted[1], fg_muted[2], 0.85 * alpha),
                                None,
                            ) {
                                let pct: Vec<u16> = format!("{:.0}%", vol * 100.0).encode_utf16().collect();
                                rt.DrawText(
                                    &pct,
                                    &self.time_right_fmt,
                                    &D2D_RECT_F {
                                        left: vr + 4.0,
                                        top: vy - 8.0,
                                        right: inner_r,
                                        bottom: vy + 8.0,
                                    },
                                    &vtb,
                                    Default::default(),
                                    Default::default(),
                                );
                            }
                            if let Ok(tr) =
                                rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.14 * alpha), None)
                            {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: vl,
                                            top: vy - 2.0,
                                            right: vr,
                                            bottom: vy + 2.0,
                                        },
                                        radiusX: 2.0,
                                        radiusY: 2.0,
                                    },
                                    &tr,
                                );
                            }
                            let vx = vl + (vr - vl) * vol.clamp(0.0, 1.0);
                            if let Ok(fl) = rt.CreateSolidColorBrush(
                                &color(acc[0], acc[1], acc[2], 0.92 * alpha),
                                None,
                            ) {
                                if vx > vl + 1.0 {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: vl,
                                                top: vy - 2.0,
                                                right: vx,
                                                bottom: vy + 2.0,
                                            },
                                            radiusX: 2.0,
                                            radiusY: 2.0,
                                        },
                                        &fl,
                                    );
                                }
                            }
                            if let Ok(kn) = rt.CreateSolidColorBrush(
                                &color(
                                    (acc[0] + 0.18).min(1.0),
                                    (acc[1] + 0.18).min(1.0),
                                    (acc[2] + 0.18).min(1.0),
                                    alpha,
                                ),
                                None,
                            ) {
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: D2D_POINT_2F { x: vx, y: vy },
                                        radiusX: 4.8,
                                        radiusY: 4.8,
                                    },
                                    &kn,
                                );
                            }
                        }
                    }
                }
            } else {
                // ==================== APPLE MUSIC CENTERED / FULLSCREEN IMMERSIVE ====================
                let top_pad = if is_fs { 26.0 } else { 14.0 };
                let right_pad = if is_fs { 28.0 } else { 14.0 };
                let act_sz = if is_fs { 36.0 } else { 28.0 };

                // In Fullscreen, auto-hide top-right buttons (Settings + Close) and slide them down smoothly on top-right hover!
                let top_reveal = if is_fs {
                    let mut pt = windows::Win32::Foundation::POINT::default();
                    let in_corner = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt).is_ok() && {
                        let lx = (pt.x - win_rect.left) as f32 / scale;
                        let ly = (pt.y - win_rect.top) as f32 / scale;
                        lx >= card_rect.right - 180.0 && ly <= card_rect.top + 110.0
                    };
                    let target = if in_corner || matches!(hover, PlayerHit::Close | PlayerHit::OpenSettings) {
                        1.0
                    } else {
                        0.0
                    };
                    self.fs_top_bar_reveal = lerp(self.fs_top_bar_reveal, target, (dt * 12.0).clamp(0.06, 0.45));
                    self.fs_top_bar_reveal
                } else {
                    1.0
                };
                let slide_y = if is_fs { -(1.0 - top_reveal) * 28.0 } else { 0.0 };
                let btn_a = alpha * top_reveal;

                let close_r = D2D_RECT_F {
                    left: card_rect.right - right_pad - act_sz,
                    top: card_rect.top + top_pad + slide_y,
                    right: card_rect.right - right_pad,
                    bottom: card_rect.top + top_pad + act_sz + slide_y,
                };
                // In Fullscreen, omit redundant Shrink button — only Sliders (Settings) + Close (✕)
                let (fs_r, set_r) = if is_fs {
                    (
                        D2D_RECT_F::default(),
                        D2D_RECT_F {
                            left: close_r.left - 8.0 - act_sz,
                            top: close_r.top,
                            right: close_r.left - 8.0,
                            bottom: close_r.bottom,
                        },
                    )
                } else {
                    let f = D2D_RECT_F {
                        left: close_r.left - 8.0 - act_sz,
                        top: close_r.top,
                        right: close_r.left - 8.0,
                        bottom: close_r.bottom,
                    };
                    let s = D2D_RECT_F {
                        left: f.left - 8.0 - act_sz,
                        top: close_r.top,
                        right: f.left - 8.0,
                        bottom: close_r.bottom,
                    };
                    (f, s)
                };
                if top_reveal > 0.15 {
                    zones.close = close_r;
                    zones.toggle_fs = fs_r;
                    zones.settings = set_r;
                }

                if top_reveal > 0.01 {
                    for (r, hit) in [
                        (set_r, PlayerHit::OpenSettings),
                        (fs_r, PlayerHit::ToggleFullscreen),
                        (close_r, PlayerHit::Close),
                    ] {
                        if r.right <= r.left {
                            continue;
                        }
                        let hov = hover == hit;
                        let bg_c = if hov && hit == PlayerHit::Close {
                            color(0.92, 0.25, 0.32, 0.72 * btn_a)
                        } else if hov {
                            color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * btn_a)
                        } else {
                            color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.07 * btn_a)
                        };
                        if let Ok(b) = rt.CreateSolidColorBrush(&bg_c, None) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: r,
                                    radiusX: act_sz * 0.5,
                                    radiusY: act_sz * 0.5,
                                },
                                &b,
                            );
                        }
                    }
                    let act_ic = color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.88 * btn_a);
                    let close_ic = if hover == PlayerHit::Close {
                        color(1.0, 1.0, 1.0, 0.96 * btn_a)
                    } else {
                        act_ic
                    };
                    icons.draw_sliders(rt, set_r, if is_fs { 17.0 } else { 14.5 }, act_ic);
                    if !is_fs {
                        icons.draw_fullscreen_toggle(rt, fs_r, 14.0, false, act_ic);
                    }
                    icons.draw_close(rt, close_r, if is_fs { 16.0 } else { 13.5 }, close_ic);
                }

                // Screen-bottom full-width visualizer in Fullscreen mode
                if is_fs
                    && cfg.fs_vis_mode != VisualizerMode::Off
                    && cfg.fs_vis_placement == FsVisPlacement::ScreenBottom
                    && media.is_playing
                {
                    draw_visualizer(
                        factory,
                        icons,
                        rt,
                        cfg.fs_vis_mode,
                        cfg.popup_vis_dir,
                        bars,
                        D2D_RECT_F {
                            left: 0.0,
                            top: card_h - 110.0,
                            right: card_w,
                            bottom: card_h,
                        },
                        acc,
                        cfg.vis_opacity * 0.48 * alpha,
                        cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                    );
                }

                let is_vinyl_sleeve =
                    is_fs && cfg.fs_cover_style == crate::config::FsCoverStyle::VinylSleeve;
                let fs_ease = 1.0 - (1.0 - alpha).powi(3);
                let fs_scale = if is_fs { 0.90 + 0.10 * fs_ease } else { 1.0 };
                let fs_glide = if is_fs { (1.0 - fs_ease) * 32.0 } else { 0.0 };

                let content_w = if is_fs {
                    (card_w * 0.42).clamp(440.0, 620.0) * fs_scale
                } else {
                    card_w - 36.0
                };
                let art_sz = if is_fs {
                    (cfg.fs_cover_size as f32).clamp(180.0, (card_h * 0.56).max(200.0)) * fs_scale
                } else {
                    216.0
                };
                // Account for the protruding vinyl disc width so SplitWide NEVER overlaps the right block,
                // and smoothly glides to the center when paused (vinyl slides back into the sleeve)!
                let v_out = self.vinyl_out.value.clamp(0.0, 1.06);
                let sleeve_extra = if is_vinyl_sleeve {
                    art_sz * 0.47 * v_out.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let total_art_w = art_sz + sleeve_extra;
                let pair_gap = 64.0f32 * fs_scale;
                let pair_left =
                    card_rect.left + (card_w - (total_art_w + pair_gap + content_w)) * 0.5;
                let cx = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    pair_left + total_art_w + pair_gap + content_w * 0.5
                } else {
                    card_rect.left + card_w * 0.5
                };
                let block_h = art_sz + if is_fs { 310.0 } else { 196.0 };
                let start_y =
                    (card_rect.top + (card_h - block_h) * 0.5).max(close_r.bottom + 8.0) + fs_glide;

                let art_raw = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    let ay = card_rect.top + (card_h - art_sz) * 0.5 + fs_glide;
                    D2D_RECT_F {
                        left: pair_left,
                        top: ay,
                        right: pair_left + art_sz,
                        bottom: ay + art_sz,
                    }
                } else {
                    let c_left = cx - total_art_w * 0.5;
                    D2D_RECT_F {
                        left: c_left,
                        top: start_y,
                        right: c_left + art_sz,
                        bottom: start_y + art_sz,
                    }
                };
                let art_rect = scale_rect_about_center(art_raw, self.cover_scale.value);
                let is_vinyl = if is_fs {
                    !is_vinyl_sleeve && cfg.fs_cover_style == crate::config::FsCoverStyle::VinylDisc
                } else {
                    cfg.popup_vinyl
                };
                let art_rad = if is_vinyl {
                    art_sz * 0.5
                } else if is_vinyl_sleeve {
                    14.0
                } else if is_fs {
                    22.0
                } else {
                    16.0
                };

                // Fullscreen Style 2 (Horizon): full-width luminous sine wave behind cover & controls
                if is_fs && cfg.fs_vis_mode == VisualizerMode::Wave {
                    draw_fs_horizon_wave(
                        factory,
                        rt,
                        card_w,
                        card_rect.top + card_h * 0.5,
                        self.smooth_bass,
                        acc,
                        cfg.vis_opacity.max(0.75) * alpha,
                        cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        cfg.fs_vis_height.clamp(28.0, 160.0),
                        self.wave_phase,
                    );
                } else if !is_fs
                    && cfg.popup_vis_placement == PopupVisPlacement::AroundCover
                    && media.is_playing
                {
                    draw_visualizer_around_rect(
                        rt,
                        bars,
                        art_rect,
                        art_rad,
                        acc,
                        cfg.vis_opacity * alpha,
                        cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        18.0,
                    );
                }

                // Soft smooth ambient glow + feathered radial shadow behind the 1:1 cover art
                if cfg.cover_glow_strength > 0.02 || is_fs {
                    let g_cx = (art_rect.left + art_rect.right) * 0.5;
                    let g_cy = (art_rect.top + art_rect.bottom) * 0.5;
                    let g_rad = (art_rect.right - art_rect.left) * 0.84;
                    let g_str = cfg.cover_glow_strength.max(0.52);
                    draw_radial_glow(rt, g_cx, g_cy, g_rad, acc, 0.55 * g_str * alpha);
                    if is_fs {
                        draw_radial_glow(
                            rt,
                            g_cx,
                            g_cy + 16.0,
                            g_rad * 0.68,
                            [0.0, 0.0, 0.0],
                            0.55 * alpha,
                        );
                    }
                }

                // SoundCloud-style Vinyl Sleeve: realistic embedded media/vinyl.png spinning vinyl disc!
                if is_vinyl_sleeve {
                    if self.vinyl_bitmap.is_none() {
                        const VINYL_PNG: &[u8] = include_bytes!("../media/vinyl.png");
                        self.vinyl_bitmap = self
                            .surface
                            .decode_bitmap(VINYL_PNG)
                            .or_else(|| create_realistic_vinyl_bitmap(rt));
                    }
                    let v_rad = (art_rect.bottom - art_rect.top) * 0.47;
                    let art_cx = (art_rect.left + art_rect.right) * 0.5;
                    let v_cx = art_cx + (art_rect.right - art_cx) * v_out;
                    let v_cy = (art_rect.top + art_rect.bottom) * 0.5;
                    let v_rect = D2D_RECT_F {
                        left: v_cx - v_rad,
                        top: v_cy - v_rad,
                        right: v_cx + v_rad,
                        bottom: v_cy + v_rad,
                    };

                    // Soft drop shadow behind vinyl disc (fades cleanly as vinyl tucks into sleeve)
                    let v_vis = v_out.clamp(0.0, 1.0);
                    if v_vis > 0.01 {
                        draw_radial_glow(
                            rt,
                            v_cx + 4.0,
                            v_cy + 12.0,
                            v_rad * 1.18,
                            [0.0, 0.0, 0.0],
                            0.60 * alpha * v_vis,
                        );
                    }

                    // Realistic 512x512 vinyl record texture with FIXED top-right light source (angle = 0.0)
                    // so the anisotropic specular reflection stays locked to the top-right light while the disc spins!
                    if let Some(ref vbmp) = self.vinyl_bitmap {
                        draw_rounded_bitmap(rt, vbmp, v_rect, v_rad, 0.0, alpha);
                    }
                    // Subtle rotating groove micro-ticks so the vinyl rotation is physically felt under the fixed light
                    {
                        let rad_ang = self.vinyl_angle.to_radians();
                        if let Ok(gb) = rt.CreateSolidColorBrush(
                            &color(1.0, 1.0, 1.0, 0.055 * alpha),
                            None,
                        ) {
                            for k in 0..6 {
                                let a = rad_ang + (k as f32) * (std::f32::consts::TAU / 6.0);
                                let r_in = v_rad * (0.44 + (k % 3) as f32 * 0.14);
                                let r_out = r_in + v_rad * 0.06;
                                let p0 = D2D_POINT_2F {
                                    x: v_cx + a.cos() * r_in,
                                    y: v_cy + a.sin() * r_in,
                                };
                                let p1 = D2D_POINT_2F {
                                    x: v_cx + a.cos() * r_out,
                                    y: v_cy + a.sin() * r_out,
                                };
                                rt.DrawLine(p0, p1, &gb, 0.9, None);
                            }
                        }
                    }
                    // Fixed top-right directional specular light reflection clipped to the vinyl disc
                    with_rounded_clip(factory, rt, v_rect, v_rad, || {
                        draw_radial_glow(
                            rt,
                            v_cx + v_rad * 0.52,
                            v_cy - v_rad * 0.52,
                            v_rad * 0.72,
                            [1.0, 1.0, 1.0],
                            0.14 * alpha,
                        );
                    });

                    // Center spinning label with mini cover art
                    let lbl_r = v_rad * 0.34;
                    let lbl_rect = D2D_RECT_F {
                        left: v_cx - lbl_r,
                        top: v_cy - lbl_r,
                        right: v_cx + lbl_r,
                        bottom: v_cy + lbl_r,
                    };
                    if let Some(ref bmp) = self.cover_bitmap {
                        let cf = 1.0 - (1.0 - self.cover_fade).powi(3);
                        if self.cover_fade < 1.0 {
                            if let Some(ref prev_bmp) = self.prev_cover_bitmap {
                                draw_rounded_bitmap(rt, prev_bmp, lbl_rect, lbl_r, self.vinyl_angle, alpha);
                            }
                        }
                        draw_rounded_bitmap(rt, bmp, lbl_rect, lbl_r, self.vinyl_angle, alpha * cf);
                    } else if let Ok(ab) =
                        rt.CreateSolidColorBrush(&color(0.93, 0.91, 0.84, 1.0 * alpha), None)
                    {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: v_cx, y: v_cy },
                                radiusX: lbl_r,
                                radiusY: lbl_r,
                            },
                            &ab,
                        );
                    }
                    // Subtle dark ring around center label + metallic spindle hole
                    if let Ok(lr) =
                        rt.CreateSolidColorBrush(&color(0.0, 0.0, 0.0, 0.45 * alpha), None)
                    {
                        rt.DrawEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: v_cx, y: v_cy },
                                radiusX: lbl_r,
                                radiusY: lbl_r,
                            },
                            &lr,
                            1.4,
                            None,
                        );
                    }
                    if let Ok(hb) =
                        rt.CreateSolidColorBrush(&color(0.04, 0.04, 0.05, 0.98 * alpha), None)
                    {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: v_cx, y: v_cy },
                                radiusX: 5.5,
                                radiusY: 5.5,
                            },
                            &hb,
                        );
                    }
                }

                if let Some(ref bmp) = self.cover_bitmap {
                    let cf = 1.0 - (1.0 - self.cover_fade).powi(3);
                    if self.cover_fade < 1.0 {
                        if let Some(ref prev_bmp) = self.prev_cover_bitmap {
                            draw_rounded_bitmap(
                                rt,
                                prev_bmp,
                                art_rect,
                                art_rad,
                                if is_vinyl { self.vinyl_angle } else { 0.0 },
                                alpha,
                            );
                        }
                    }
                    draw_rounded_bitmap(
                        rt,
                        bmp,
                        art_rect,
                        art_rad,
                        if is_vinyl { self.vinyl_angle } else { 0.0 },
                        alpha * cf,
                    );
                } else if is_vinyl_sleeve {
                    // Custom physical die-cut vinyl sleeve PNG (only in VinylSleeve fullscreen mode!)
                    if self.no_cover_sleeve_bitmap.is_none() {
                        const NO_COVER_SLEEVE_PNG: &[u8] =
                            include_bytes!("../media/no_cover_sleeve.png");
                        self.no_cover_sleeve_bitmap =
                            self.surface.decode_bitmap(NO_COVER_SLEEVE_PNG);
                    }
                    if let Some(ref sbmp) = self.no_cover_sleeve_bitmap {
                        draw_rounded_bitmap(rt, sbmp, art_rect, art_rad, 0.0, alpha);
                    }
                } else if is_vinyl {
                    // Spinning vinyl record when no cover art is present in Fullscreen VinylDisc mode
                    if self.vinyl_bitmap.is_none() {
                        const VINYL_PNG: &[u8] = include_bytes!("../media/vinyl.png");
                        self.vinyl_bitmap = self
                            .surface
                            .decode_bitmap(VINYL_PNG)
                            .or_else(|| create_realistic_vinyl_bitmap(rt));
                    }
                    let vcx = (art_rect.left + art_rect.right) * 0.5;
                    let vcy = (art_rect.top + art_rect.bottom) * 0.5;
                    let vr = (art_rect.right - art_rect.left) * 0.5;
                    if let Some(ref vbmp) = self.vinyl_bitmap {
                        draw_rounded_bitmap(rt, vbmp, art_rect, vr, 0.0, alpha);
                    }
                    let rad_ang = self.vinyl_angle.to_radians();
                    if let Ok(gb) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.08 * alpha), None) {
                        for k in 0..6 {
                            let a = rad_ang + (k as f32) * (std::f32::consts::TAU / 6.0);
                            rt.DrawLine(
                                D2D_POINT_2F { x: vcx + a.cos() * vr * 0.42, y: vcy + a.sin() * vr * 0.42 },
                                D2D_POINT_2F { x: vcx + a.cos() * vr * 0.88, y: vcy + a.sin() * vr * 0.88 },
                                &gb,
                                1.5,
                                None,
                            );
                        }
                    }
                    if let Ok(lb) = rt.CreateSolidColorBrush(&color(0.93, 0.91, 0.84, 1.0 * alpha), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: vr * 0.34, radiusY: vr * 0.34 },
                            &lb,
                        );
                    }
                    if let Ok(hb) = rt.CreateSolidColorBrush(&color(0.05, 0.05, 0.06, 0.98 * alpha), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: 6.0, radiusY: 6.0 },
                            &hb,
                        );
                    }
                } else {
                    // Frosted glass cover placeholder (same clean glass card + note as Popup)
                    let rr = D2D1_ROUNDED_RECT {
                        rect: art_rect,
                        radiusX: art_rad,
                        radiusY: art_rad,
                    };
                    let g_stops = if cfg.light_theme {
                        [
                            D2D1_GRADIENT_STOP { position: 0.0, color: color(1.0, 1.0, 1.0, 0.78 * alpha) },
                            D2D1_GRADIENT_STOP { position: 1.0, color: color(0.90, 0.91, 0.94, 0.56 * alpha) },
                        ]
                    } else {
                        [
                            D2D1_GRADIENT_STOP { position: 0.0, color: color(1.0, 1.0, 1.0, 0.14 * alpha) },
                            D2D1_GRADIENT_STOP { position: 1.0, color: color(1.0, 1.0, 1.0, 0.05 * alpha) },
                        ]
                    };
                    if let Ok(gs) = rt.CreateGradientStopCollection(&g_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                        let lp = windows::Win32::Graphics::Direct2D::D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: D2D_POINT_2F { x: art_rect.left, y: art_rect.top },
                            endPoint: D2D_POINT_2F { x: art_rect.right, y: art_rect.bottom },
                        };
                        if let Ok(gb) = rt.CreateLinearGradientBrush(&lp, None, &gs) {
                            rt.FillRoundedRectangle(&rr, &gb);
                        }
                    }
                    let brd_col = if cfg.light_theme {
                        color(0.0, 0.0, 0.0, 0.10 * alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.20 * alpha)
                    };
                    if let Ok(bb) = rt.CreateSolidColorBrush(&brd_col, None) {
                        rt.DrawRoundedRectangle(&rr, &bb, 1.25, None);
                    }
                    let note_col = if cfg.light_theme {
                        color(0.32, 0.34, 0.38, 1.0 * alpha)
                    } else {
                        color(0.76, 0.78, 0.82, 1.0 * alpha)
                    };
                    let note_sz = ((art_rect.right - art_rect.left) * 0.20).clamp(44.0, 86.0);
                    icons.draw_music_note(rt, art_rect, note_sz, note_col);
                }
                if self.cover_bitmap.is_none() && self.cover_fade < 1.0 {
                    if let Some(ref prev_bmp) = self.prev_cover_bitmap {
                        let cf = 1.0 - (1.0 - self.cover_fade).powi(3);
                        draw_rounded_bitmap(
                            rt,
                            prev_bmp,
                            art_rect,
                            art_rad,
                            if is_vinyl { self.vinyl_angle } else { 0.0 },
                            alpha * (1.0 - cf).max(0.0),
                        );
                    }
                }
                if let Ok(ab) =
                    rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.14 * alpha), None)
                {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: art_rect,
                            radiusX: art_rad,
                            radiusY: art_rad,
                        },
                        &ab,
                        1.0,
                        None,
                    );
                }

                let fs_show_spec = is_fs
                    && matches!(
                        cfg.fs_vis_mode,
                        VisualizerMode::Mirrored | VisualizerMode::Bars | VisualizerMode::SilkWaves
                    );
                let fs_vis_h = cfg.fs_vis_height.clamp(28.0, 160.0);
                let fs_right_h =
                    108.0 + if fs_show_spec { fs_vis_h + 18.0 } else { 12.0 } + 56.0 + 31.0;
                let mut y = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    card_rect.top + (card_h - fs_right_h) * 0.5
                } else {
                    art_raw.bottom + if is_fs { 48.0 } else { 14.0 }
                };

                // Optional Inner Frosted Fluent Sub-Card in Apple Centered Popup mode too!
                if !is_fs && cfg.popup_fluent_card {
                    let sub_rc = D2D_RECT_F {
                        left: card_rect.left + 14.0,
                        top: y - 4.0,
                        right: card_rect.right - 14.0,
                        bottom: card_rect.bottom - 14.0,
                    };
                    let f_rr = D2D1_ROUNDED_RECT {
                        rect: sub_rc,
                        radiusX: 14.0,
                        radiusY: 14.0,
                    };
                    if let Ok(fb) =
                        rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.075 * alpha), None)
                    {
                        rt.FillRoundedRectangle(&f_rr, &fb);
                    }
                    if cfg.popup_vis_placement == PopupVisPlacement::InsideFluentCard
                        && media.is_playing
                    {
                        with_rounded_clip(factory, rt, sub_rc, 14.0, || {
                            let vm = if cfg.popup_vis_mode == VisualizerMode::Off {
                                VisualizerMode::Wave
                            } else {
                                cfg.popup_vis_mode
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                vm,
                                cfg.popup_vis_dir,
                                bars,
                                D2D_RECT_F {
                                    left: sub_rc.left,
                                    top: sub_rc.top + 36.0,
                                    right: sub_rc.right,
                                    bottom: sub_rc.bottom,
                                },
                                acc,
                                cfg.vis_opacity * 0.44 * alpha,
                                cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                            );
                        });
                    }
                    if cfg.show_border {
                        if let Ok(fbr) =
                            rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.11 * alpha), None)
                        {
                            rt.DrawRoundedRectangle(&f_rr, &fbr, 1.0, None);
                        }
                    }
                    y += 4.0;
                }
                let th = if is_fs { 56.0 } else { 24.0 };
                let ah = if is_fs { 30.0 } else { 18.0 };

                let title_txt = if media.has_session && !media.title.is_empty() {
                    media.title.as_str()
                } else {
                    "Usagi Immersive Player"
                };
                let artist_txt = if media.has_session && !media.artist.is_empty() {
                    if !media.album.is_empty() && is_fs {
                        format!("{}  •  {}", media.artist, media.album)
                    } else {
                        media.artist.clone()
                    }
                } else {
                    tr("Нет активного медиа", "No active media").to_string()
                };

                if let Ok(tb) = rt.CreateSolidColorBrush(
                    &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], alpha),
                    None,
                ) {
                    let tw: Vec<u16> = title_txt.encode_utf16().collect();
                    rt.DrawText(
                        &tw,
                        if is_fs {
                            &self.fs_title_fmt
                        } else {
                            &self.title_center_fmt
                        },
                        &D2D_RECT_F {
                            left: cx - content_w * 0.5,
                            top: y,
                            right: cx + content_w * 0.5,
                            bottom: y + th,
                        },
                        &tb,
                        Default::default(),
                        Default::default(),
                    );
                }
                y += th + 2.0;

                if let Ok(ab) = rt.CreateSolidColorBrush(
                    &color(fg_muted[0], fg_muted[1], fg_muted[2], 0.88 * alpha),
                    None,
                ) {
                    let aw: Vec<u16> = artist_txt.encode_utf16().collect();
                    rt.DrawText(
                        &aw,
                        if is_fs {
                            &self.fs_artist_fmt
                        } else {
                            &self.artist_center_fmt
                        },
                        &D2D_RECT_F {
                            left: cx - content_w * 0.5,
                            top: y,
                            right: cx + content_w * 0.5,
                            bottom: y + ah,
                        },
                        &ab,
                        Default::default(),
                        Default::default(),
                    );
                }
                y += ah + if is_fs { 20.0 } else { 10.0 };

                let show_below_vis = if is_fs {
                    matches!(
                        cfg.fs_vis_mode,
                        VisualizerMode::Mirrored | VisualizerMode::Bars | VisualizerMode::SilkWaves
                    )
                } else {
                    cfg.popup_vis_placement == PopupVisPlacement::BelowCover
                };
                if show_below_vis {
                    let vh = if is_fs {
                        cfg.fs_vis_height.clamp(28.0, 160.0)
                    } else {
                        24.0
                    };
                    if is_fs {
                        let vis_rect = D2D_RECT_F {
                            left: cx - content_w * 0.5,
                            top: y,
                            right: cx + content_w * 0.5,
                            bottom: y + vh,
                        };
                        if cfg.fs_vis_mode == VisualizerMode::SilkWaves {
                            y += 14.0;
                            let silk_rect = D2D_RECT_F {
                                left: vis_rect.left,
                                top: y,
                                right: vis_rect.right,
                                bottom: y + vh,
                            };
                            draw_fs_silk_waves(
                                factory,
                                rt,
                                silk_rect,
                                bars,
                                acc,
                                cfg.vis_opacity.max(0.75) * alpha,
                                cfg.vis_sensitivity * cfg.fs_vis_gain,
                                self.wave_phase,
                            );
                            y += 14.0;
                        } else {
                            draw_fs_spectrum_waveform(
                                rt,
                                vis_rect,
                                bars,
                                acc,
                                cfg.vis_opacity * alpha,
                                cfg.vis_sensitivity * cfg.fs_vis_gain,
                            );
                        }
                    } else {
                        let vm = if cfg.popup_vis_mode == VisualizerMode::Off {
                            VisualizerMode::Mirrored
                        } else {
                            cfg.popup_vis_mode
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            vm,
                            cfg.popup_vis_dir,
                            bars,
                            D2D_RECT_F {
                                left: cx - content_w * 0.42,
                                top: y,
                                right: cx + content_w * 0.42,
                                bottom: y + vh,
                            },
                            acc,
                            cfg.vis_opacity * alpha,
                            cfg.vis_sensitivity * if is_fs { cfg.fs_vis_gain } else { cfg.popup_vis_gain },
                        );
                    }
                    y += vh + if is_fs { 18.0 } else { 10.0 };
                } else {
                    y += 12.0;
                }

                // Seek bar
                let bl = cx - content_w * 0.5;
                let br = cx + content_w * 0.5;
                zones.seek_bar = D2D_RECT_F {
                    left: bl,
                    top: y - 8.0,
                    right: br,
                    bottom: y + 14.0,
                };
                let ratio = scrub_override
                    .map(|r| r.clamp(0.0, 1.0) as f32)
                    .unwrap_or(self.smooth_ratio);
                let sh_t = self.seek_hover_spring.value.clamp(0.0, 1.2);
                let track_h = 4.2 + 2.0 * sh_t;

                let track_col = color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * alpha);
                if let Ok(tr_b) = rt.CreateSolidColorBrush(&track_col, None) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: bl,
                                top: y - track_h * 0.5,
                                right: br,
                                bottom: y + track_h * 0.5,
                            },
                            radiusX: track_h * 0.5,
                            radiusY: track_h * 0.5,
                        },
                        &tr_b,
                    );
                }
                let kx = bl + (br - bl) * ratio;
                if let Ok(fl_b) =
                    rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.96 * alpha), None)
                {
                    if kx > bl + 1.0 {
                        let p_glow = if is_fs {
                            cfg.fs_progress_glow
                        } else {
                            cfg.popup_progress_glow
                        };
                        if p_glow {
                            // Smooth feathered vertical gradient glow (zero stepped rings, blends seamlessly into thumb bloom!)
                            let glow_h = 11.0f32;
                            let g_stops = [
                                D2D1_GRADIENT_STOP { position: 0.00, color: color(acc[0], acc[1], acc[2], 0.0) },
                                D2D1_GRADIENT_STOP { position: 0.30, color: color(acc[0], acc[1], acc[2], 0.07 * alpha) },
                                D2D1_GRADIENT_STOP { position: 0.50, color: color(acc[0], acc[1], acc[2], 0.24 * alpha) },
                                D2D1_GRADIENT_STOP { position: 0.70, color: color(acc[0], acc[1], acc[2], 0.07 * alpha) },
                                D2D1_GRADIENT_STOP { position: 1.00, color: color(acc[0], acc[1], acc[2], 0.0) },
                            ];
                            if let Ok(gs) = rt.CreateGradientStopCollection(&g_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                                let lp = windows::Win32::Graphics::Direct2D::D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                                    startPoint: D2D_POINT_2F { x: bl, y: y - glow_h },
                                    endPoint: D2D_POINT_2F { x: bl, y: y + glow_h },
                                };
                                if let Ok(gb) = rt.CreateLinearGradientBrush(&lp, None, &gs) {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: bl,
                                                top: y - glow_h,
                                                right: kx,
                                                bottom: y + glow_h,
                                            },
                                            radiusX: glow_h * 0.35,
                                            radiusY: glow_h * 0.35,
                                        },
                                        &gb,
                                    );
                                }
                            }
                        }
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: bl,
                                    top: y - track_h * 0.5,
                                    right: kx,
                                    bottom: y + track_h * 0.5,
                                },
                                radiusX: track_h * 0.5,
                                radiusY: track_h * 0.5,
                            },
                            &fl_b,
                        );
                    }
                    // Always-visible luminous accent thumb with smooth radial bloom on Fullscreen progress bar
                    let thumb_r = 6.0 + 1.4 * sh_t;
                    draw_radial_glow(rt, kx, y, thumb_r + 12.0, acc, 0.55 * alpha);
                    if let Ok(tb_c) = rt.CreateSolidColorBrush(
                        &color(
                            (acc[0] + 0.18).min(1.0),
                            (acc[1] + 0.18).min(1.0),
                            (acc[2] + 0.18).min(1.0),
                            alpha,
                        ),
                        None,
                    ) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: kx, y },
                                radiusX: thumb_r,
                                radiusY: thumb_r,
                            },
                            &tb_c,
                        );
                    }
                }

                let shown_pos = scrub_override
                    .map(|r| r * media.duration_secs)
                    .unwrap_or_else(|| media.live_position_secs());
                if let Ok(t_b) =
                    rt.CreateSolidColorBrush(&color(0.74, 0.78, 0.86, 0.80 * alpha), None)
                {
                    let lt: Vec<u16> = fmt_time(shown_pos).encode_utf16().collect();
                    let rt_txt: Vec<u16> = fmt_time(media.duration_secs).encode_utf16().collect();
                    let trc = D2D_RECT_F {
                        left: bl,
                        top: y + 9.0,
                        right: br,
                        bottom: y + 26.0,
                    };
                    rt.DrawText(&lt, &self.time_left_fmt, &trc, &t_b, Default::default(), Default::default());
                    rt.DrawText(&rt_txt, &self.time_right_fmt, &trc, &t_b, Default::default(), Default::default());
                }
                y += if is_fs { 56.0 } else { 44.0 };

                // Controls row
                let play_sz = if is_fs { 62.0 } else { 48.0 };
                let side_sz = if is_fs { 46.0 } else { 36.0 };
                let aux_sz = if is_fs { 38.0 } else { 32.0 };
                let gap = if is_fs { 24.0 } else { 16.0 };

                let play_r = D2D_RECT_F {
                    left: cx - play_sz * 0.5,
                    top: y - play_sz * 0.5,
                    right: cx + play_sz * 0.5,
                    bottom: y + play_sz * 0.5,
                };
                let prev_r = D2D_RECT_F {
                    left: play_r.left - gap - side_sz,
                    top: y - side_sz * 0.5,
                    right: play_r.left - gap,
                    bottom: y + side_sz * 0.5,
                };
                let next_r = D2D_RECT_F {
                    left: play_r.right + gap,
                    top: y - side_sz * 0.5,
                    right: play_r.right + gap + side_sz,
                    bottom: y + side_sz * 0.5,
                };
                let shuf_r = D2D_RECT_F {
                    left: prev_r.left - gap - aux_sz,
                    top: y - aux_sz * 0.5,
                    right: prev_r.left - gap,
                    bottom: y + aux_sz * 0.5,
                };
                let rep_r = D2D_RECT_F {
                    left: next_r.right + gap,
                    top: y - aux_sz * 0.5,
                    right: next_r.right + gap + aux_sz,
                    bottom: y + aux_sz * 0.5,
                };
                let show_shuf_rep = self.bridge_t > 0.02;
                let fs_bt = self.bridge_t.clamp(0.0, 1.0);
                let fs_ba = alpha * fs_bt;
                let fs_bsc = 0.78 + 0.22 * fs_bt;
                zones.play_pause = play_r;
                zones.prev = prev_r;
                zones.next = next_r;
                if show_shuf_rep {
                    if media.bridge_connected {
                        if media.can_shuffle {
                            zones.shuffle = shuf_r;
                        }
                        if media.can_repeat {
                            zones.repeat = rep_r;
                        }
                    }
                    // Like (Heart) on the far left of the Fullscreen controls row, mirroring Volume on the far right!
                    let like_cx = bl + 18.0;
                    let like_r = D2D_RECT_F {
                        left: like_cx - 18.0,
                        top: y - 18.0,
                        right: like_cx + 18.0,
                        bottom: y + 18.0,
                    };
                    if media.bridge_connected {
                        zones.like = like_r;
                    }
                    if self.hov_like > 0.01 {
                        if let Ok(hb) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.10 * self.hov_like * fs_ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: like_r,
                                    radiusX: 10.0,
                                    radiusY: 10.0,
                                },
                                &hb,
                            );
                        }
                    }
                    if self.like_burst < 0.99 {
                        let lbt = self.like_burst;
                        let ease = 1.0 - (1.0 - lbt).powi(3);
                        let fade = (1.0 - lbt).max(0.0) * fs_ba;
                        draw_radial_glow(
                            rt,
                            like_cx,
                            y,
                            12.0 + 20.0 * ease,
                            [0.98, 0.25, 0.38],
                            0.45 * fade,
                        );
                        if let Ok(pb) = rt.CreateSolidColorBrush(&color(1.0, 0.36, 0.48, fade), None) {
                            for k in 0..6 {
                                let ang = (k as f32) * (std::f32::consts::TAU / 6.0) - 0.3;
                                let dist = 8.0 + 18.0 * ease;
                                let pr = (2.4 * (1.0 - lbt)).max(0.5);
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: D2D_POINT_2F {
                                            x: like_cx + ang.cos() * dist,
                                            y: y + ang.sin() * dist,
                                        },
                                        radiusX: pr,
                                        radiusY: pr,
                                    },
                                    &pb,
                                );
                            }
                        }
                    }
                    let l_col = if media.liked {
                        color(0.96, 0.28, 0.38, fs_ba)
                    } else {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.65 + 0.32 * self.hov_like) * fs_ba)
                    };
                    let l_sz = (20.0 * self.like_scale.value * fs_bsc).clamp(13.0, 28.0);
                    icons.draw_heart(factory, rt, like_r, l_sz, media.liked, l_col);
                }

                // Unified Play/Pause button matching Popup Player's dark frosted glass + accent ring
                let play_sr = scale_rect_about_center(play_r, self.play_btn_scale.value);
                let fs_play_rad = (play_sr.right - play_sr.left) * 0.5;
                draw_radial_glow(
                    rt,
                    cx,
                    y,
                    play_sz * 0.5 + 18.0,
                    acc,
                    0.26 * alpha,
                );
                let fs_play_fill = if is_light {
                    color(1.0, 1.0, 1.0, (0.86 + 0.12 * self.hov_play) * alpha)
                } else {
                    color(1.0, 1.0, 1.0, (0.13 + 0.09 * self.hov_play) * alpha)
                };
                if let Ok(pb) = rt.CreateSolidColorBrush(&fs_play_fill, None) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y },
                            radiusX: fs_play_rad,
                            radiusY: fs_play_rad,
                        },
                        &pb,
                    );
                }
                if let Ok(pring) = rt.CreateSolidColorBrush(
                    &color(
                        acc[0],
                        acc[1],
                        acc[2],
                        (0.76 + 0.22 * self.hov_play) * alpha,
                    ),
                    None,
                ) {
                    rt.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y },
                            radiusX: fs_play_rad,
                            radiusY: fs_play_rad,
                        },
                        &pring,
                        1.7,
                        None,
                    );
                }
                let p_icon_sz = (if is_fs { 25.0 } else { 20.0 }) * self.play_btn_scale.value;
                let fs_play_icon_col = if is_light {
                    color(acc[0], acc[1], acc[2], alpha)
                } else {
                    color(1.0, 1.0, 1.0, alpha)
                };
                icons.draw_play_pause_morph(
                    factory,
                    rt,
                    play_sr,
                    p_icon_sz,
                    self.play_morph,
                    fs_play_icon_col,
                );

                // Hover plates for Prev / Next
                for (r, hv) in [(prev_r, self.hov_prev), (next_r, self.hov_next)] {
                    if hv > 0.01 {
                        if let Ok(hb) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.10 * hv * alpha),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: r,
                                    radiusX: 11.0,
                                    radiusY: 11.0,
                                },
                                &hb,
                            );
                        }
                    }
                }
                let prev_sr = scale_rect_about_center(prev_r, self.prev_btn_scale.value);
                let next_sr = scale_rect_about_center(next_r, self.next_btn_scale.value);
                let s_icon_sz = if is_fs { 22.0 } else { 18.0 };
                icons.draw_skip(
                    factory,
                    rt,
                    prev_sr,
                    s_icon_sz * self.prev_btn_scale.value,
                    false,
                    color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.86 + 0.14 * self.hov_prev) * alpha),
                );
                icons.draw_skip(
                    factory,
                    rt,
                    next_sr,
                    s_icon_sz * self.next_btn_scale.value,
                    true,
                    color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.86 + 0.14 * self.hov_next) * alpha),
                );

                if show_shuf_rep {
                    if media.can_shuffle && (media.shuffle_active || self.hov_shuf > 0.01) {
                        let a_bg = if media.shuffle_active {
                            0.14
                        } else {
                            0.09 * self.hov_shuf
                        };
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], a_bg * fs_ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: shuf_r,
                                    radiusX: 10.0,
                                    radiusY: 10.0,
                                },
                                &ab,
                            );
                        }
                    }
                    let fs_shuf_col = if !media.can_shuffle {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.22 * fs_ba)
                    } else if media.shuffle_active {
                        color(acc[0], acc[1], acc[2], fs_ba)
                    } else {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.55 + 0.40 * self.hov_shuf) * fs_ba)
                    };
                    icons.draw_shuffle(
                        factory,
                        rt,
                        shuf_r,
                        (if is_fs { 19.0 } else { 16.5 }) * fs_bsc,
                        fs_shuf_col,
                    );

                    if media.can_repeat && (media.repeat_mode > 0 || self.hov_rep > 0.01) {
                        let a_bg = if media.repeat_mode > 0 {
                            0.14
                        } else {
                            0.09 * self.hov_rep
                        };
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], a_bg * fs_ba),
                            None,
                        ) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: rep_r,
                                    radiusX: 10.0,
                                    radiusY: 10.0,
                                },
                                &ab,
                            );
                        }
                    }
                    let fs_rep_col = if !media.can_repeat {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.22 * fs_ba)
                    } else if media.repeat_mode > 0 {
                        color(acc[0], acc[1], acc[2], fs_ba)
                    } else {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.55 + 0.40 * self.hov_rep) * fs_ba)
                    };
                    icons.draw_repeat(
                        factory,
                        rt,
                        rep_r,
                        (if is_fs { 19.0 } else { 16.5 }) * fs_bsc,
                        fs_rep_col,
                    );
                    if media.can_repeat && media.repeat_mode == 2 {
                        if let Ok(bb) = rt.CreateSolidColorBrush(&fs_rep_col, None) {
                            let one: Vec<u16> = "1".encode_utf16().collect();
                            rt.DrawText(
                                &one,
                                &self.badge_fmt,
                                &rep_r,
                                &bb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                }

                // Side-sliding Volume Pill pinned on the right edge of the transport row (slides out to the right!)
                if is_fs && cfg.popup_show_volume {
                  if let Some(target_vol) = media.app_volume {
                    self.smooth_vol = lerp(self.smooth_vol, target_vol.clamp(0.0, 1.0), (dt * 16.0).min(1.0));
                    let target_exp = if matches!(hover, PlayerHit::VolumeBar | PlayerHit::VolumeIcon)
                        || self.fs_vol_hud_timer > 0.0
                    {
                        1.0f32
                    } else {
                        0.0f32
                    };
                    self.fs_vol_expand = lerp(self.fs_vol_expand, target_exp, (dt * 14.0).min(1.0));
                    let exp_t = self.fs_vol_expand.clamp(0.0, 1.0);

                    let vy = y;
                    let pill_h = 36.0f32;
                    let pill_l = br - pill_h;
                    let full_r = pill_l + pill_h + 192.0;
                    let pill_r = pill_l + pill_h + 192.0 * exp_t;
                    let pill_rc = D2D_RECT_F {
                        left: pill_l,
                        top: vy - pill_h * 0.5,
                        right: pill_r,
                        bottom: vy + pill_h * 0.5,
                    };
                    // Stable non-shrinking hover zone once open so the pill never twitches!
                    zones.volume_bar = D2D_RECT_F {
                        left: pill_l - 6.0,
                        top: vy - 24.0,
                        right: if exp_t > 0.08 { full_r + 8.0 } else { pill_l + pill_h + 6.0 },
                        bottom: vy + 24.0,
                    };
                    zones.volume_track_l = pill_l + 34.0;
                    zones.volume_track_r = full_r - 58.0;

                    let cur_vol = self.smooth_vol.clamp(0.0, 1.0);
                    if exp_t > 0.01 {
                        if is_light {
                            // Subtle elevation shadow so the white volume capsule stands out cleanly on light studio backdrop
                            if let Ok(shb) = rt.CreateSolidColorBrush(
                                &color(0.0, 0.0, 0.0, 0.06 * exp_t * alpha),
                                None,
                            ) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: pill_rc.left - 1.0,
                                            top: pill_rc.top + 2.0,
                                            right: pill_rc.right + 1.0,
                                            bottom: pill_rc.bottom + 4.0,
                                        },
                                        radiusX: pill_h * 0.5 + 1.0,
                                        radiusY: pill_h * 0.5 + 1.0,
                                    },
                                    &shb,
                                );
                            }
                        }
                        let pill_bg_c = if is_light {
                            color(1.0, 1.0, 1.0, 0.95 * exp_t * alpha)
                        } else {
                            color(1.0, 1.0, 1.0, 0.11 * exp_t * alpha)
                        };
                        if let Ok(pbg) = rt.CreateSolidColorBrush(&pill_bg_c, None) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: pill_rc,
                                    radiusX: pill_h * 0.5,
                                    radiusY: pill_h * 0.5,
                                },
                                &pbg,
                            );
                        }
                        let pill_rim_c = if is_light {
                            color(0.0, 0.0, 0.0, 0.13 * exp_t * alpha)
                        } else {
                            color(1.0, 1.0, 1.0, 0.16 * exp_t * alpha)
                        };
                        if let Ok(prim) = rt.CreateSolidColorBrush(&pill_rim_c, None) {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: pill_rc,
                                    radiusX: pill_h * 0.5,
                                    radiusY: pill_h * 0.5,
                                },
                                &prim,
                                1.0,
                                None,
                            );
                        }
                    }

                    let spk_x = pill_l + 10.0;
                    let spk_rc = D2D_RECT_F {
                        left: spk_x,
                        top: vy - 8.0,
                        right: spk_x + 16.0,
                        bottom: vy + 8.0,
                    };
                    zones.volume_icon = D2D_RECT_F {
                        left: pill_l,
                        top: vy - 18.0,
                        right: pill_l + 32.0,
                        bottom: vy + 18.0,
                    };
                    let spk_col = if is_light {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], (0.82 + 0.16 * exp_t) * alpha)
                    } else {
                        color(0.86, 0.90, 0.96, (0.78 + 0.20 * exp_t) * alpha)
                    };
                    if cur_vol < 0.01 {
                        icons.draw_speaker(
                            factory,
                            rt,
                            spk_rc,
                            16.0,
                            if is_light {
                                color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.38 * alpha)
                            } else {
                                color(0.86, 0.90, 0.96, 0.40 * alpha)
                            },
                        );
                        if let Ok(xb) = rt.CreateSolidColorBrush(&spk_col, None) {
                            rt.DrawLine(
                                D2D_POINT_2F { x: spk_x + 1.0, y: vy - 7.0 },
                                D2D_POINT_2F { x: spk_x + 15.0, y: vy + 7.0 },
                                &xb,
                                1.6,
                                None,
                            );
                        }
                    } else {
                        icons.draw_speaker(factory, rt, spk_rc, 16.0, spk_col);
                    }

                    let vis_a = ((exp_t - 0.14) / 0.86).clamp(0.0, 1.0) * alpha;
                    if vis_a > 0.01 {
                        let vbar_l = spk_x + 24.0;
                        let vbar_r = (pill_r - 58.0).max(vbar_l + 8.0);
                        let vth = 4.0f32;
                        let vtr_col = if is_light {
                            color(0.0, 0.0, 0.0, 0.14 * vis_a)
                        } else {
                            color(1.0, 1.0, 1.0, 0.16 * vis_a)
                        };
                        if let Ok(vtr) = rt.CreateSolidColorBrush(&vtr_col, None) {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        left: vbar_l,
                                        top: vy - vth * 0.5,
                                        right: vbar_r,
                                        bottom: vy + vth * 0.5,
                                    },
                                    radiusX: vth * 0.5,
                                    radiusY: vth * 0.5,
                                },
                                &vtr,
                            );
                        }
                        let vkx = vbar_l + (vbar_r - vbar_l) * cur_vol;
                        if let Ok(vfl) =
                            rt.CreateSolidColorBrush(&color(acc[0], acc[1], acc[2], 0.94 * vis_a), None)
                        {
                            if vkx > vbar_l + 1.0 {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: vbar_l,
                                            top: vy - vth * 0.5,
                                            right: vkx,
                                            bottom: vy + vth * 0.5,
                                        },
                                        radiusX: vth * 0.5,
                                        radiusY: vth * 0.5,
                                    },
                                    &vfl,
                                );
                            }
                        }
                        let vthumb_r = 5.4f32;
                        if let Ok(vtb) = rt.CreateSolidColorBrush(
                            &color(
                                (acc[0] + 0.18).min(1.0),
                                (acc[1] + 0.18).min(1.0),
                                (acc[2] + 0.18).min(1.0),
                                vis_a,
                            ),
                            None,
                        ) {
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F { x: vkx, y: vy },
                                    radiusX: vthumb_r,
                                    radiusY: vthumb_r,
                                },
                                &vtb,
                            );
                        }
                        let vp_col = if is_light {
                            color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.88 * vis_a)
                        } else {
                            color(0.78, 0.82, 0.90, 0.85 * vis_a)
                        };
                        if let Ok(vp_b) = rt.CreateSolidColorBrush(&vp_col, None) {
                            let pct: Vec<u16> = format!("{}%", (cur_vol * 100.0).round() as u32)
                                .encode_utf16()
                                .collect();
                            rt.DrawText(
                                &pct,
                                &self.time_right_fmt,
                                &D2D_RECT_F {
                                    left: vbar_r + 4.0,
                                    top: vy - 8.5,
                                    right: pill_r - 12.0,
                                    bottom: vy + 8.5,
                                },
                                &vp_b,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                  }
                }
            }

            if !is_fs && cfg.popup_border {
                let rim_col = if is_light {
                    color(0.0, 0.0, 0.0, 0.14 * alpha)
                } else {
                    color(1.0, 1.0, 1.0, 0.14 * alpha)
                };
                if let Ok(rim) = rt.CreateSolidColorBrush(&rim_col, None) {
                    rt.DrawRoundedRectangle(&card_rr, &rim, 1.0, None);
                }
            }
        }

        self.zones = zones;
        self.surface.end_and_present(hwnd);
        false
    }
}

/// Generates a photo-realistic 512x512 premultiplied BGRA vinyl record texture
/// (micro-grooves, glossy anisotropic conical highlights, beveled outer edge, run-out groove).
unsafe fn create_realistic_vinyl_bitmap(
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
) -> Option<ID2D1Bitmap> {
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
    };
    use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    const SZ: usize = 512;
    let mut buf = vec![0u8; SZ * SZ * 4];
    let half = (SZ as f32) * 0.5;
    let max_r = half - 2.0;

    for y in 0..SZ {
        for x in 0..SZ {
            let dx = x as f32 + 0.5 - half;
            let dy = y as f32 + 0.5 - half;
            let dist = (dx * dx + dy * dy).sqrt();
            let nr = dist / max_r;
            if nr > 1.01 {
                continue;
            }
            // Anti-aliased outer edge
            let alpha = ((1.0 - nr) * max_r).clamp(0.0, 1.0);
            let angle = dy.atan2(dx);

            // Base deep glossy vinyl black
            let mut v = 0.048f32;

            // Dense concentric micro-grooves in the playable band (0.37 .. 0.96)
            if nr > 0.37 && nr < 0.96 {
                let g1 = (dist * 2.35).sin() * 0.5 + 0.5;
                let g2 = (dist * 5.7).sin() * 0.5 + 0.5;
                let band_gap = if (nr - 0.56).abs() < 0.008 || (nr - 0.76).abs() < 0.007 {
                    0.35
                } else {
                    1.0
                };
                v += (g1 * 0.022 + g2 * 0.011) * band_gap;

                // Realistic anisotropic conical light sheen (two opposite glossy cones)
                let cone1 = (angle - 0.72).cos().abs().powf(9.0);
                let cone2 = (angle - 0.72 + 0.28).cos().abs().powf(24.0);
                let groove_mod = 0.55 + 0.45 * g1;
                v += (cone1 * 0.16 + cone2 * 0.10) * groove_mod * band_gap;
            } else if nr >= 0.96 {
                // Glossy beveled outer rim
                let rim = ((nr - 0.96) / 0.04).clamp(0.0, 1.0);
                let bevel = (1.0 - (rim - 0.45).abs() * 2.2).clamp(0.0, 1.0);
                v += bevel * 0.11;
            } else {
                // Inner dead-wax run-out groove near label
                let runout = (dist * 1.4).sin() * 0.5 + 0.5;
                v += runout * 0.012;
            }

            let r = (v * 0.96).clamp(0.0, 1.0);
            let g = (v * 0.98).clamp(0.0, 1.0);
            let b = (v * 1.04).clamp(0.0, 1.0);

            let idx = (y * SZ + x) * 4;
            buf[idx] = (b * alpha * 255.0) as u8;
            buf[idx + 1] = (g * alpha * 255.0) as u8;
            buf[idx + 2] = (r * alpha * 255.0) as u8;
            buf[idx + 3] = (alpha * 255.0) as u8;
        }
    }

    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    rt.CreateBitmap(
        D2D_SIZE_U {
            width: SZ as u32,
            height: SZ as u32,
        },
        Some(buf.as_ptr() as *const _),
        (SZ * 4) as u32,
        &props,
    )
    .ok()
}
