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
    AppConfig, FsVisPlacement, FullscreenLayout, PopupAnimDir, PopupLayout, PopupVisPlacement,
    VisualStyle, VisualizerMode,
};
use crate::media::MediaState;
use crate::render::{
    color, draw_rounded_bitmap, draw_visualizer, draw_visualizer_around_rect, lerp, rect_contains,
    scale_rect_about_center, with_rounded_clip, LayeredSurface,
};
use crate::visualizer::NUM_BARS;

pub const POPUP_WIN_DIP_W: i32 = 344;
pub const POPUP_WIN_DIP_H: i32 = 556;

pub fn popup_dip_height(cfg: &AppConfig, session_count: usize, has_vol: bool) -> i32 {
    let mut h = 516;
    if cfg.popup_show_volume && has_vol {
        h += 38;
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
    Prev,
    PlayPause,
    Next,
    Repeat,
    SeekBar,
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
    pub prev: D2D_RECT_F,
    pub play_pause: D2D_RECT_F,
    pub next: D2D_RECT_F,
    pub repeat: D2D_RECT_F,
    pub seek_bar: D2D_RECT_F,
    pub volume_bar: D2D_RECT_F,
    pub toggle_fs: D2D_RECT_F,
    pub settings: D2D_RECT_F,
    pub close: D2D_RECT_F,
}

impl PlayerZones {
    pub fn hit_test(&self, x: f32, y: f32, is_fs: bool) -> PlayerHit {
        if rect_contains(self.close, x, y) {
            PlayerHit::Close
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
        } else if rect_contains(self.volume_bar, x, y) {
            PlayerHit::VolumeBar
        } else if rect_contains(self.shuffle, x, y) {
            PlayerHit::Shuffle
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

    pub fn volume_ratio_at(&self, x: f32) -> f32 {
        let w = (self.volume_bar.right - self.volume_bar.left).max(1.0);
        ((x - self.volume_bar.left) / w).clamp(0.0, 1.0)
    }
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

pub struct ExpandedPlayerRenderer {
    surface: LayeredSurface,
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
    cover_version: u64,
    backdrop_bitmap: Option<ID2D1Bitmap>,
    smooth_acc: [f32; 3],
    smooth_sec: [f32; 3],
    smooth_bass: f32,
    vinyl_angle: f32,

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
    pub marquee: MarqueeState,

    pub zones: PlayerZones,
}

impl ExpandedPlayerRenderer {
    pub fn new() -> windows::core::Result<Self> {
        let surface = LayeredSurface::new()?;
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
            32.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
        )?;
        let fs_artist_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            17.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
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
            cover_version: 0,
            backdrop_bitmap: None,
            smooth_acc: [0.85, 0.68, 0.58],
            smooth_sec: [0.14, 0.16, 0.22],
            smooth_bass: 0.0,
            vinyl_angle: 0.0,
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
            marquee: MarqueeState::default(),
            zones: PlayerZones::default(),
        })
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
        if self.open_spring.value < 0.05 {
            self.open_spring.snap(0.0);
        }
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

        // Apple Music cover lift: 1.0 when playing, 0.92 when paused!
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

        let phys_w = (win_rect.right - win_rect.left).max(1);
        let phys_h = (win_rect.bottom - win_rect.top).max(1);
        let dip_w = phys_w as f32 / scale;
        let dip_h = phys_h as f32 / scale;

        if media.cover_version != self.cover_version {
            self.cover_version = media.cover_version;
            self.cover_bitmap = media
                .cover_bytes
                .as_deref()
                .and_then(|b| self.surface.decode_bitmap(b));
        }

        let rate = (dt * 6.0).clamp(0.02, 0.35);
        for i in 0..3 {
            self.smooth_acc[i] = lerp(self.smooth_acc[i], media.accent_rgb[i], rate);
            self.smooth_sec[i] = lerp(self.smooth_sec[i], media.secondary_rgb[i], rate);
        }
        let bass = (bars[0] + bars[1] + bars[2]) / 3.0;
        self.smooth_bass = lerp(self.smooth_bass, bass, (dt * 12.0).clamp(0.05, 0.5));
        if media.is_playing {
            self.vinyl_angle = (self.vinyl_angle + dt * 45.0) % 360.0;
        }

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
            let base = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: dip_w,
                bottom: dip_h,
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
        let is_light = !is_fs && cfg.light_theme;
        let fg_rgb = if is_light { [0.08, 0.08, 0.10] } else { [1.0, 1.0, 1.0] };
        let fg_muted = if is_light { [0.34, 0.36, 0.42] } else { [0.68, 0.71, 0.78] };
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
                0.68
            } else if is_fs && cfg.fs_blur {
                0.80
            } else {
                0.97
            };
            let base_bg = if is_light {
                color(0.961, 0.961, 0.969, blur_alpha * alpha)
            } else if is_windhawk_card {
                color(0.110, 0.110, 0.118, blur_alpha * alpha)
            } else {
                color(0.080, 0.082, 0.092, blur_alpha * alpha)
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&base_bg, None) {
                rt.FillRoundedRectangle(&card_rr, &bg);
            }

            let glow_mul = if is_windhawk_card {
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
                    if let Ok(sfg) = rt.CreateSolidColorBrush(
                        &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.94 * alpha),
                        None,
                    ) {
                        let lbl = format!(
                            "‹   {}  •  {}/{}   ›",
                            media.source_display_name,
                            media.session_index + 1,
                            media.session_count
                        );
                        let w_str: Vec<u16> = lbl.encode_utf16().collect();
                        rt.DrawText(
                            &w_str,
                            &self.source_fmt,
                            &pill_rc,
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
                let is_vinyl = cfg.style == VisualStyle::VinylCard;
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
                        let vm = if cfg.visualizer_mode == VisualizerMode::Off {
                            VisualizerMode::Wave
                        } else {
                            cfg.visualizer_mode
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            vm,
                            cfg.vis_direction,
                            bars,
                            D2D_RECT_F {
                                left: card_rect.left,
                                top: card_rect.top + card_h * 0.56,
                                right: card_rect.right,
                                bottom: card_rect.bottom,
                            },
                            acc,
                            cfg.vis_opacity * 0.38 * alpha,
                            cfg.vis_sensitivity,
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
                        cfg.vis_sensitivity,
                        18.0,
                    );
                }

                if let Some(ref bmp) = self.cover_bitmap {
                    draw_rounded_bitmap(
                        rt,
                        bmp,
                        draw_art_rect,
                        art_rad,
                        if is_vinyl { self.vinyl_angle } else { 0.0 },
                        alpha,
                    );
                } else {
                    if let Ok(ph) =
                        rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.06 * alpha), None)
                    {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: draw_art_rect,
                                radiusX: art_rad,
                                radiusY: art_rad,
                            },
                            &ph,
                        );
                    }
                    icons.draw_music_note(
                        rt,
                        draw_art_rect,
                        42.0,
                        color(0.85, 0.88, 0.95, 0.65 * alpha),
                    );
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
                        let vm = if cfg.visualizer_mode == VisualizerMode::Off {
                            VisualizerMode::Bars
                        } else {
                            cfg.visualizer_mode
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            vm,
                            cfg.vis_direction,
                            bars,
                            vis_rc,
                            [1.0, 1.0, 1.0],
                            cfg.vis_opacity * 0.85 * alpha,
                            cfg.vis_sensitivity,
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
                    if let Ok(fb) =
                        rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.065 * alpha), None)
                    {
                        rt.FillRoundedRectangle(&f_rr, &fb);
                    }
                    if cfg.popup_vis_placement == PopupVisPlacement::InsideFluentCard
                        && media.is_playing
                    {
                        with_rounded_clip(factory, rt, fluent_card_rc, 14.0, || {
                            let vm = if cfg.visualizer_mode == VisualizerMode::Off {
                                VisualizerMode::Wave
                            } else {
                                cfg.visualizer_mode
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                vm,
                                cfg.vis_direction,
                                bars,
                                D2D_RECT_F {
                                    left: fluent_card_rc.left,
                                    top: fluent_card_rc.top + 38.0,
                                    right: fluent_card_rc.right,
                                    bottom: fluent_card_rc.bottom,
                                },
                                acc,
                                cfg.vis_opacity * 0.42 * alpha,
                                cfg.vis_sensitivity,
                            );
                        });
                    }
                    if cfg.show_border {
                        if let Ok(fbr) =
                            rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10 * alpha), None)
                        {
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
                        1.0,
                        1.0,
                        1.0,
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
                        1.0,
                        1.0,
                        1.0,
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
                    "Нет активного медиа"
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
                if let Ok(tb) = rt.CreateSolidColorBrush(&color(0.98, 0.99, 1.0, alpha), None) {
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
                    .unwrap_or_else(|| media.progress_ratio());
                let sh_t = self.seek_hover_spring.value.clamp(0.0, 1.2);
                let track_h = 4.2 + 1.8 * sh_t;

                if let Ok(tr_b) =
                    rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.14 * alpha), None)
                {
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
                if cfg.progress_glow && kx > inner_l + 1.0 {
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
                    if sh_t > 0.05 {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: kx, y: seek_y },
                                radiusX: 5.8 * sh_t,
                                radiusY: 5.8 * sh_t,
                            },
                            &fl_b,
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

                // 4) Bottom Transport Row: `Shuffle  |◀  ( ▶ )  ▶|  Repeat`
                let ctrl_cy = seek_y + 56.0;
                let cx = (inner_l + inner_r) * 0.5;
                let play_sz = 50.0f32;
                let side_sz = 36.0f32;
                let aux_sz = 32.0f32;

                let play_r = D2D_RECT_F {
                    left: cx - play_sz * 0.5,
                    top: ctrl_cy - play_sz * 0.5,
                    right: cx + play_sz * 0.5,
                    bottom: ctrl_cy + play_sz * 0.5,
                };
                let prev_r = D2D_RECT_F {
                    left: play_r.left - 18.0 - side_sz,
                    top: ctrl_cy - side_sz * 0.5,
                    right: play_r.left - 18.0,
                    bottom: ctrl_cy + side_sz * 0.5,
                };
                let next_r = D2D_RECT_F {
                    left: play_r.right + 18.0,
                    top: ctrl_cy - side_sz * 0.5,
                    right: play_r.right + 18.0 + side_sz,
                    bottom: ctrl_cy + side_sz * 0.5,
                };
                let shuf_r = D2D_RECT_F {
                    left: prev_r.left - 14.0 - aux_sz,
                    top: ctrl_cy - aux_sz * 0.5,
                    right: prev_r.left - 14.0,
                    bottom: ctrl_cy + aux_sz * 0.5,
                };
                let rep_r = D2D_RECT_F {
                    left: next_r.right + 14.0,
                    top: ctrl_cy - aux_sz * 0.5,
                    right: next_r.right + 14.0 + aux_sz,
                    bottom: ctrl_cy + aux_sz * 0.5,
                };

                let show_shuf_rep = media.source_display_name == "SoundCloud"
                    || media.source_display_name == "Яндекс Музыка";
                zones.play_pause = play_r;
                zones.prev = prev_r;
                zones.next = next_r;
                if show_shuf_rep {
                    zones.shuffle = shuf_r;
                    zones.repeat = rep_r;
                }

                // Translucent frosted glass Play/Pause button
                let play_sr = scale_rect_about_center(play_r, self.play_btn_scale.value);
                let play_bg = color(1.0, 1.0, 1.0, (0.11 + 0.09 * self.hov_play) * alpha);
                if let Ok(pb) = rt.CreateSolidColorBrush(&play_bg, None) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: ctrl_cy },
                            radiusX: (play_sr.right - play_sr.left) * 0.5,
                            radiusY: (play_sr.bottom - play_sr.top) * 0.5,
                        },
                        &pb,
                    );
                }
                if let Ok(pbr) = rt.CreateSolidColorBrush(
                    &color(1.0, 1.0, 1.0, (0.16 + 0.10 * self.hov_play) * alpha),
                    None,
                ) {
                    rt.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: ctrl_cy },
                            radiusX: (play_sr.right - play_sr.left) * 0.5,
                            radiusY: (play_sr.bottom - play_sr.top) * 0.5,
                        },
                        &pbr,
                        1.0,
                        None,
                    );
                }
                if media.is_playing {
                    icons.draw_pause(
                        rt,
                        play_sr,
                        21.0 * self.play_btn_scale.value,
                        color(1.0, 1.0, 1.0, alpha),
                    );
                } else {
                    icons.draw_play(
                        factory,
                        rt,
                        play_sr,
                        21.0 * self.play_btn_scale.value,
                        color(1.0, 1.0, 1.0, alpha),
                    );
                }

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
                            &color(1.0, 1.0, 1.0, 0.11 * ht * alpha),
                            None,
                        ) {
                            rt.FillRoundedRectangle(&rr, &hb);
                        }
                        if let Ok(hbr) = rt.CreateSolidColorBrush(
                            &color(1.0, 1.0, 1.0, 0.08 * ht * alpha),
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
                        1.0,
                        1.0,
                        1.0,
                        (if hover == PlayerHit::Prev { 1.0 } else { 0.94 }) * alpha,
                    ),
                );
                icons.draw_skip(
                    factory,
                    rt,
                    next_sr,
                    20.5 * self.next_btn_scale.value,
                    true,
                    color(
                        1.0,
                        1.0,
                        1.0,
                        (if hover == PlayerHit::Next { 1.0 } else { 0.94 }) * alpha,
                    ),
                );

                if show_shuf_rep {
                    if media.shuffle_active {
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * alpha),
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
                    let shuf_col = if media.shuffle_active {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], alpha)
                    } else {
                        color(
                            fg_muted[0],
                            fg_muted[1],
                            fg_muted[2],
                            (if hover == PlayerHit::Shuffle {
                                0.95
                            } else {
                                0.55
                            }) * alpha,
                        )
                    };
                    icons.draw_shuffle(factory, rt, shuf_r, 17.0, shuf_col);

                    if media.repeat_mode > 0 {
                        if let Ok(ab) = rt.CreateSolidColorBrush(
                            &color(fg_rgb[0], fg_rgb[1], fg_rgb[2], 0.14 * alpha),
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
                    let rep_col = if media.repeat_mode > 0 {
                        color(fg_rgb[0], fg_rgb[1], fg_rgb[2], alpha)
                    } else {
                        color(
                            fg_muted[0],
                            fg_muted[1],
                            fg_muted[2],
                            (if hover == PlayerHit::Repeat {
                                0.95
                            } else {
                                0.55
                            }) * alpha,
                        )
                    };
                    icons.draw_repeat(factory, rt, rep_r, 17.0, rep_col);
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

                // 5) Per-App Volume Slider (more top margin, tighter bottom margin — visually centered!)
                if cfg.popup_show_volume {
                    if let Some(vol) = media.app_volume {
                        let vy = ctrl_cy + 46.0;
                        let vl = inner_l + 32.0;
                        let vr = inner_r - 36.0;
                        if vr > vl + 40.0 {
                            zones.volume_bar = D2D_RECT_F {
                                left: vl,
                                top: vy - 8.0,
                                right: vr,
                                bottom: vy + 10.0,
                            };
                            if let Ok(vtb) =
                                rt.CreateSolidColorBrush(&color(0.75, 0.78, 0.85, 0.80 * alpha), None)
                            {
                                let spk: Vec<u16> = "Vol".encode_utf16().collect();
                                rt.DrawText(
                                    &spk,
                                    &self.time_left_fmt,
                                    &D2D_RECT_F {
                                        left: inner_l,
                                        top: vy - 8.0,
                                        right: vl - 4.0,
                                        bottom: vy + 8.0,
                                    },
                                    &vtb,
                                    Default::default(),
                                    Default::default(),
                                );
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
                            if let Ok(kn) =
                                rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.95 * alpha), None)
                            {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: vx - 6.0,
                                            top: vy - 4.5,
                                            right: vx + 6.0,
                                            bottom: vy + 4.5,
                                        },
                                        radiusX: 4.5,
                                        radiusY: 4.5,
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

                let close_r = D2D_RECT_F {
                    left: card_rect.right - right_pad - act_sz,
                    top: card_rect.top + top_pad,
                    right: card_rect.right - right_pad,
                    bottom: card_rect.top + top_pad + act_sz,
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
                zones.close = close_r;
                zones.toggle_fs = fs_r;
                zones.settings = set_r;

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
                        color(0.92, 0.25, 0.32, 0.58 * alpha)
                    } else if hov {
                        color(1.0, 1.0, 1.0, 0.16 * alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.07 * alpha)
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
                icons.draw_sliders(rt, set_r, if is_fs { 17.0 } else { 14.5 }, color(1.0, 1.0, 1.0, 0.88 * alpha));
                if !is_fs {
                    icons.draw_fullscreen_toggle(
                        rt,
                        fs_r,
                        14.0,
                        false,
                        color(1.0, 1.0, 1.0, 0.88 * alpha),
                    );
                }
                icons.draw_close(rt, close_r, if is_fs { 16.0 } else { 13.5 }, color(1.0, 1.0, 1.0, 0.88 * alpha));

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
                        cfg.vis_direction,
                        bars,
                        D2D_RECT_F {
                            left: 0.0,
                            top: card_h - 110.0,
                            right: card_w,
                            bottom: card_h,
                        },
                        acc,
                        cfg.vis_opacity * 0.48 * alpha,
                        cfg.vis_sensitivity,
                    );
                }

                let content_w = if is_fs {
                    (card_w * 0.44).clamp(440.0, 640.0)
                } else {
                    card_w - 36.0
                };
                let cx = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    card_rect.left + card_w * 0.64
                } else {
                    card_rect.left + card_w * 0.5
                };
                let art_sz = if is_fs {
                    (cfg.fs_cover_size as f32).clamp(180.0, (card_h * 0.56).max(200.0))
                } else {
                    216.0
                };
                let block_h = art_sz + if is_fs { 268.0 } else { 196.0 };
                let start_y =
                    (card_rect.top + (card_h - block_h) * 0.5).max(close_r.bottom + 8.0);

                let art_raw = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    let ax = card_rect.left + card_w * 0.28 - art_sz * 0.5;
                    let ay = card_rect.top + (card_h - art_sz) * 0.5;
                    D2D_RECT_F {
                        left: ax,
                        top: ay,
                        right: ax + art_sz,
                        bottom: ay + art_sz,
                    }
                } else {
                    D2D_RECT_F {
                        left: cx - art_sz * 0.5,
                        top: start_y,
                        right: cx + art_sz * 0.5,
                        bottom: start_y + art_sz,
                    }
                };
                let art_rect = scale_rect_about_center(art_raw, self.cover_scale.value);
                let is_vinyl = cfg.style == VisualStyle::VinylCard;
                let art_rad = if is_vinyl {
                    art_sz * 0.5
                } else if is_fs {
                    22.0
                } else {
                    16.0
                };

                if ((is_fs
                    && cfg.fs_vis_mode != VisualizerMode::Off
                    && cfg.fs_vis_placement == FsVisPlacement::AroundCover)
                    || (!is_fs && cfg.popup_vis_placement == PopupVisPlacement::AroundCover))
                    && media.is_playing
                {
                    draw_visualizer_around_rect(
                        rt,
                        bars,
                        art_rect,
                        art_rad,
                        acc,
                        cfg.vis_opacity * alpha,
                        cfg.vis_sensitivity,
                        if is_fs { 36.0 } else { 18.0 },
                    );
                }

                if let Some(ref bmp) = self.cover_bitmap {
                    draw_rounded_bitmap(
                        rt,
                        bmp,
                        art_rect,
                        art_rad,
                        if is_vinyl { self.vinyl_angle } else { 0.0 },
                        alpha,
                    );
                } else {
                    if let Ok(ph) =
                        rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.07 * alpha), None)
                    {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: art_rect,
                                radiusX: art_rad,
                                radiusY: art_rad,
                            },
                            &ph,
                        );
                    }
                    icons.draw_music_note(rt, art_rect, 48.0, color(1.0, 1.0, 1.0, 0.65 * alpha));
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

                let mut y = if is_fs && cfg.fs_layout == FullscreenLayout::SplitWide {
                    card_rect.top + (card_h - 240.0) * 0.5
                } else {
                    art_raw.bottom + if is_fs { 28.0 } else { 14.0 }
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
                            let vm = if cfg.visualizer_mode == VisualizerMode::Off {
                                VisualizerMode::Wave
                            } else {
                                cfg.visualizer_mode
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                vm,
                                cfg.vis_direction,
                                bars,
                                D2D_RECT_F {
                                    left: sub_rc.left,
                                    top: sub_rc.top + 36.0,
                                    right: sub_rc.right,
                                    bottom: sub_rc.bottom,
                                },
                                acc,
                                cfg.vis_opacity * 0.44 * alpha,
                                cfg.vis_sensitivity,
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
                let th = if is_fs { 40.0 } else { 24.0 };
                let ah = if is_fs { 24.0 } else { 18.0 };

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
                    "Нет активного медиа".to_string()
                };

                if let Ok(tb) = rt.CreateSolidColorBrush(&color(0.98, 0.99, 1.0, alpha), None) {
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

                if let Ok(ab) =
                    rt.CreateSolidColorBrush(&color(0.75, 0.79, 0.87, 0.84 * alpha), None)
                {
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
                    cfg.fs_vis_mode != VisualizerMode::Off
                        && cfg.fs_vis_placement == FsVisPlacement::BelowInfo
                } else {
                    cfg.popup_vis_placement == PopupVisPlacement::BelowCover
                };
                if show_below_vis {
                    let vh = if is_fs { 46.0 } else { 24.0 };
                    let vm = if is_fs {
                        cfg.fs_vis_mode
                    } else if cfg.visualizer_mode == VisualizerMode::Off {
                        VisualizerMode::Mirrored
                    } else {
                        cfg.visualizer_mode
                    };
                    draw_visualizer(
                        factory,
                        icons,
                        rt,
                        vm,
                        cfg.vis_direction,
                        bars,
                        D2D_RECT_F {
                            left: cx - content_w * 0.42,
                            top: y,
                            right: cx + content_w * 0.42,
                            bottom: y + vh,
                        },
                        acc,
                        cfg.vis_opacity * alpha,
                        cfg.vis_sensitivity,
                    );
                    y += vh + if is_fs { 20.0 } else { 10.0 };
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
                    .unwrap_or_else(|| media.progress_ratio());
                let sh_t = self.seek_hover_spring.value.clamp(0.0, 1.2);
                let track_h = 4.2 + 2.0 * sh_t;

                if let Ok(tr_b) =
                    rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.14 * alpha), None)
                {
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
                    if sh_t > 0.05 {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: kx, y },
                                radiusX: 6.2 * sh_t,
                                radiusY: 6.2 * sh_t,
                            },
                            &fl_b,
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
                let show_shuf_rep = media.source_display_name == "SoundCloud"
                    || media.source_display_name == "Яндекс Музыка";
                zones.play_pause = play_r;
                zones.prev = prev_r;
                zones.next = next_r;
                if show_shuf_rep {
                    zones.shuffle = shuf_r;
                    zones.repeat = rep_r;
                }

                let play_sr = scale_rect_about_center(play_r, self.play_btn_scale.value);
                if let Ok(pb) = rt.CreateSolidColorBrush(
                    &color(1.0, 1.0, 1.0, (if hover == PlayerHit::PlayPause { 0.22 } else { 0.14 }) * alpha),
                    None,
                ) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y },
                            radiusX: (play_sr.right - play_sr.left) * 0.5,
                            radiusY: (play_sr.bottom - play_sr.top) * 0.5,
                        },
                        &pb,
                    );
                }
                let p_icon_sz = (if is_fs { 25.0 } else { 20.0 }) * self.play_btn_scale.value;
                if media.is_playing {
                    icons.draw_pause(rt, play_sr, p_icon_sz, color(1.0, 1.0, 1.0, alpha));
                } else {
                    icons.draw_play(factory, rt, play_sr, p_icon_sz, color(1.0, 1.0, 1.0, alpha));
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
                    color(1.0, 1.0, 1.0, 0.94 * alpha),
                );
                icons.draw_skip(
                    factory,
                    rt,
                    next_sr,
                    s_icon_sz * self.next_btn_scale.value,
                    true,
                    color(1.0, 1.0, 1.0, 0.94 * alpha),
                );

                icons.draw_shuffle(
                    factory,
                    rt,
                    shuf_r,
                    if is_fs { 19.0 } else { 16.5 },
                    if media.shuffle_active {
                        color(acc[0], acc[1], acc[2], alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.55 * alpha)
                    },
                );
                icons.draw_repeat(
                    factory,
                    rt,
                    rep_r,
                    if is_fs { 19.0 } else { 16.5 },
                    if media.repeat_mode > 0 {
                        color(acc[0], acc[1], acc[2], alpha)
                    } else {
                        color(1.0, 1.0, 1.0, 0.55 * alpha)
                    },
                );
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
