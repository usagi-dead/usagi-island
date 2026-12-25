use std::mem::size_of;
use windows::core::{w, Interface};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1DCRenderTarget,
    ID2D1Device, ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1, ID2D1RenderTarget,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

use crate::anim::{MarqueeState, Spring};
use crate::config::{
    AppConfig, CapsuleLayout, TaskbarVisPlacement, VisDirection, VisualStyle, VisualizerMode,
    VpnBadgeStyle,
};
use crate::icons::VectorIcons;
use crate::look::{self, tr};
use crate::media::MediaState;
use crate::visualizer::NUM_BARS;

#[inline]
pub fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn scale_rect_about_center(r: D2D_RECT_F, s: f32) -> D2D_RECT_F {
    let cx = (r.left + r.right) * 0.5;
    let cy = (r.top + r.bottom) * 0.5;
    let hw = (r.right - r.left) * 0.5 * s;
    let hh = (r.bottom - r.top) * 0.5 * s;
    D2D_RECT_F {
        left: cx - hw,
        top: cy - hh,
        right: cx + hw,
        bottom: cy + hh,
    }
}

pub struct GpuBackend {
    _d3d_device: ID3D11Device,
    dxgi_device: IDXGIDevice,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    dcomp_device: IDCompositionDevice,
    dcomp_target: Option<IDCompositionTarget>,
    dcomp_visual: Option<IDCompositionVisual>,
    swap_chain: Option<IDXGISwapChain1>,
    target_bmp: Option<ID2D1Bitmap1>,
    bound_hwnd: isize,
    needs_commit: bool,
}

pub struct LayeredSurface {
    pub d2d_factory: ID2D1Factory,
    pub dwrite_factory: IDWriteFactory,
    pub wic_factory: IWICImagingFactory,
    pub rt: ID2D1RenderTarget,
    pub icons: VectorIcons,
    dc_rt: Option<ID2D1DCRenderTarget>,
    gpu: Option<GpuBackend>,
    mem_dc: HDC,
    dib: HBITMAP,
    old_bmp: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl LayeredSurface {
    pub fn new() -> windows::core::Result<Self> {
        Self::new_with_mode(false)
    }

    pub fn new_gpu() -> windows::core::Result<Self> {
        Self::new_with_mode(true)
    }

    pub fn is_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    fn new_with_mode(try_gpu: bool) -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic_factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let icons = VectorIcons::new(&d2d_factory)?;

            if try_gpu {
                if let Ok(gpu) = Self::init_gpu_backend(&d2d_factory) {
                    let rt: ID2D1RenderTarget = gpu.d2d_ctx.cast()?;
                    return Ok(Self {
                        d2d_factory,
                        dwrite_factory,
                        wic_factory,
                        rt,
                        icons,
                        dc_rt: None,
                        gpu: Some(gpu),
                        mem_dc: HDC::default(),
                        dib: HBITMAP::default(),
                        old_bmp: Default::default(),
                        bits: std::ptr::null_mut(),
                        width: 0,
                        height: 0,
                    });
                }
            }

            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: Default::default(),
            };
            let dc_rt = d2d_factory.CreateDCRenderTarget(&props)?;
            let rt: ID2D1RenderTarget = dc_rt.cast()?;
            let mem_dc = CreateCompatibleDC(HDC::default());

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                wic_factory,
                rt,
                icons,
                dc_rt: Some(dc_rt),
                gpu: None,
                mem_dc,
                dib: HBITMAP::default(),
                old_bmp: Default::default(),
                bits: std::ptr::null_mut(),
                width: 0,
                height: 0,
            })
        }
    }

    unsafe fn init_gpu_backend(d2d_factory: &ID2D1Factory) -> windows::core::Result<GpuBackend> {
        let mut d3d_dev: Option<ID3D11Device> = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d_dev),
            None,
            None,
        )?;
        let d3d_device = d3d_dev.ok_or_else(windows::core::Error::from_win32)?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let d2d_factory1: ID2D1Factory1 = d2d_factory.cast()?;
        let d2d_device: ID2D1Device = d2d_factory1.CreateDevice(&dxgi_device)?;
        let d2d_ctx: ID2D1DeviceContext =
            d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;

        Ok(GpuBackend {
            _d3d_device: d3d_device,
            dxgi_device,
            _d2d_device: d2d_device,
            d2d_ctx,
            dcomp_device,
            dcomp_target: None,
            dcomp_visual: None,
            swap_chain: None,
            target_bmp: None,
            bound_hwnd: 0,
            needs_commit: false,
        })
    }

    pub fn make_text_format(
        &self,
        family_wide: windows::core::PCWSTR,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        ellipsis: bool,
    ) -> windows::core::Result<IDWriteTextFormat> {
        unsafe {
            let fmt = self.dwrite_factory.CreateTextFormat(
                family_wide,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("ru-ru"),
            )?;
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if ellipsis {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, None);
            }
            Ok(fmt)
        }
    }

    pub fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat) -> f32 {
        unsafe {
            let wide: Vec<u16> = text.encode_utf16().collect();
            if wide.is_empty() {
                return 0.0;
            }
            let Ok(layout) = self.dwrite_factory.CreateTextLayout(&wide, fmt, 4096.0, 64.0) else {
                return 0.0;
            };
            let mut metrics = Default::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.width
            } else {
                0.0
            }
        }
    }

    /// Real-time nested frosted-glass blur of whatever was already rendered inside `rect`!
    pub unsafe fn draw_frosted_region(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        scale: f32,
        blur_r: isize,
        alpha: f32,
    ) {
        if let Some(ref gpu) = self.gpu {
            if self.width <= 0 || self.height <= 0 || alpha <= 0.01 {
                return;
            }
            let x0 = ((rect.left * scale).floor() as i32).clamp(0, self.width - 1);
            let y0 = ((rect.top * scale).floor() as i32).clamp(0, self.height - 1);
            let x1 = ((rect.right * scale).ceil() as i32).clamp(x0 + 1, self.width);
            let y1 = ((rect.bottom * scale).ceil() as i32).clamp(y0 + 1, self.height);
            let rw = (x1 - x0) as u32;
            let rh = (y1 - y0) as u32;
            if rw < 2 || rh < 2 {
                return;
            }
            let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
            };
            let Ok(tmp_bmp) = self.rt.CreateBitmap(
                windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                    width: rw,
                    height: rh,
                },
                None,
                0,
                &props,
            ) else {
                return;
            };
            let src_u = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_U {
                left: x0 as u32,
                top: y0 as u32,
                right: x1 as u32,
                bottom: y1 as u32,
            };
            if tmp_bmp.CopyFromRenderTarget(None, &self.rt, Some(&src_u)).is_err() {
                return;
            }
            let Ok(effect) = gpu.d2d_ctx.CreateEffect(&CLSID_D2D1GaussianBlur) else {
                return;
            };
            effect.SetInput(0, &tmp_bmp, true);
            let std_dev: f32 = (blur_r as f32 * 0.7).clamp(1.0, 14.0);
            let _ = effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                windows::Win32::Graphics::Direct2D::D2D1_PROPERTY_TYPE_FLOAT,
                &std_dev.to_ne_bytes(),
            );
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            if let Ok(geom) = self.d2d_factory.CreateRoundedRectangleGeometry(&rr) {
                if let Ok(layer) = self.rt.CreateLayer(None) {
                    let lp = D2D1_LAYER_PARAMETERS {
                        contentBounds: rect,
                        geometricMask: std::mem::ManuallyDrop::new(Some(geom.into())),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: Matrix3x2::identity(),
                        opacity: alpha.clamp(0.0, 1.0),
                        opacityBrush: std::mem::ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS_NONE,
                    };
                    self.rt.PushLayer(&lp, &layer);
                    if let Ok(out_img) = effect.GetOutput() {
                        let pt = D2D_POINT_2F {
                            x: x0 as f32 / scale,
                            y: y0 as f32 / scale,
                        };
                        gpu.d2d_ctx.DrawImage(
                            &out_img,
                            Some(&pt),
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                    }
                    self.rt.PopLayer();
                }
            }
            return;
        }
        if self.bits.is_null() || self.width <= 0 || self.height <= 0 || alpha <= 0.01 {
            return;
        }
        let _ = self.rt.Flush(None, None);

        let x0 = ((rect.left * scale).floor() as i32).clamp(0, self.width - 1);
        let y0 = ((rect.top * scale).floor() as i32).clamp(0, self.height - 1);
        let x1 = ((rect.right * scale).ceil() as i32).clamp(x0 + 1, self.width);
        let y1 = ((rect.bottom * scale).ceil() as i32).clamp(y0 + 1, self.height);
        let rw = (x1 - x0) as usize;
        let rh = (y1 - y0) as usize;
        if rw < 2 || rh < 2 {
            return;
        }

        let stride = self.width as usize;
        let src = std::slice::from_raw_parts(self.bits as *const u8, stride * (self.height as usize) * 4);
        let mut buf = vec![0u8; rw * rh * 4];
        for y in 0..rh {
            let sy = y0 as usize + y;
            let s_off = (sy * stride + x0 as usize) * 4;
            let d_off = y * rw * 4;
            buf[d_off..d_off + rw * 4].copy_from_slice(&src[s_off..s_off + rw * 4]);
        }

        // Fast 2-pass separable box blur on premultiplied BGRA32
        let r = blur_r.clamp(1, 16);
        let div = (r * 2 + 1) as u32;
        let mut tmp = vec![0u8; rw * rh * 4];
        for _ in 0..2 {
            for y in 0..rh {
                let row = y * rw;
                let (mut sb, mut sg, mut sr, mut sa) = (0u32, 0u32, 0u32, 0u32);
                for k in -r..=r {
                    let cx = k.clamp(0, rw as isize - 1) as usize;
                    let i = (row + cx) * 4;
                    sb += buf[i] as u32;
                    sg += buf[i + 1] as u32;
                    sr += buf[i + 2] as u32;
                    sa += buf[i + 3] as u32;
                }
                for x in 0..rw {
                    let di = (row + x) * 4;
                    tmp[di] = (sb / div) as u8;
                    tmp[di + 1] = (sg / div) as u8;
                    tmp[di + 2] = (sr / div) as u8;
                    tmp[di + 3] = (sa / div) as u8;
                    let lx = (x as isize - r).clamp(0, rw as isize - 1) as usize;
                    let rx = (x as isize + r + 1).clamp(0, rw as isize - 1) as usize;
                    let li = (row + lx) * 4;
                    let ri = (row + rx) * 4;
                    sb = sb + buf[ri] as u32 - buf[li] as u32;
                    sg = sg + buf[ri + 1] as u32 - buf[li + 1] as u32;
                    sr = sr + buf[ri + 2] as u32 - buf[li + 2] as u32;
                    sa = sa + buf[ri + 3] as u32 - buf[li + 3] as u32;
                }
            }
            for x in 0..rw {
                let (mut sb, mut sg, mut sr, mut sa) = (0u32, 0u32, 0u32, 0u32);
                for k in -r..=r {
                    let cy = k.clamp(0, rh as isize - 1) as usize;
                    let i = (cy * rw + x) * 4;
                    sb += tmp[i] as u32;
                    sg += tmp[i + 1] as u32;
                    sr += tmp[i + 2] as u32;
                    sa += tmp[i + 3] as u32;
                }
                for y in 0..rh {
                    let di = (y * rw + x) * 4;
                    buf[di] = (sb / div) as u8;
                    buf[di + 1] = (sg / div) as u8;
                    buf[di + 2] = (sr / div) as u8;
                    buf[di + 3] = (sa / div) as u8;
                    let ty = (y as isize - r).clamp(0, rh as isize - 1) as usize;
                    let by = (y as isize + r + 1).clamp(0, rh as isize - 1) as usize;
                    let ti = (ty * rw + x) * 4;
                    let bi = (by * rw + x) * 4;
                    sb = sb + tmp[bi] as u32 - tmp[ti] as u32;
                    sg = sg + tmp[bi + 1] as u32 - tmp[ti + 1] as u32;
                    sr = sr + tmp[bi + 2] as u32 - tmp[ti + 2] as u32;
                    sa = sa + tmp[bi + 3] as u32 - tmp[ti + 3] as u32;
                }
            }
        }

        let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let Ok(bmp) = self.rt.CreateBitmap(
            windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                width: rw as u32,
                height: rh as u32,
            },
            Some(buf.as_ptr() as *const std::ffi::c_void),
            (rw * 4) as u32,
            &props,
        ) else {
            return;
        };

        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        if let Ok(geom) = self.d2d_factory.CreateRoundedRectangleGeometry(&rr) {
            if let Ok(layer) = self.rt.CreateLayer(None) {
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: rect,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geom.into())),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: alpha.clamp(0.0, 1.0),
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                self.rt.PushLayer(&lp, &layer);
                let dst = D2D_RECT_F {
                    left: x0 as f32 / scale,
                    top: y0 as f32 / scale,
                    right: x1 as f32 / scale,
                    bottom: y1 as f32 / scale,
                };
                self.rt.DrawBitmap(
                    &bmp,
                    Some(&dst),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                self.rt.PopLayer();
            }
        }
    }

    pub fn decode_bitmap(&self, bytes: &[u8]) -> Option<ID2D1Bitmap> {
        unsafe {
            let stream = self.wic_factory.CreateStream().ok()?;
            stream.InitializeFromMemory(bytes).ok()?;
            let decoder = self
                .wic_factory
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let conv = self.wic_factory.CreateFormatConverter().ok()?;
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
            self.rt.CreateBitmapFromWicBitmap(&conv, None).ok()
        }
    }

    pub fn begin(&mut self, phys_w: i32, phys_h: i32, scale: f32) -> bool {
        let pw = phys_w.max(1);
        let ph = phys_h.max(1);
        unsafe {
            if let Some(ref mut gpu) = self.gpu {
                if pw != self.width || ph != self.height || gpu.swap_chain.is_none() {
                    gpu.d2d_ctx.SetTarget(None);
                    gpu.target_bmp = None;

                    if let Some(ref sc) = gpu.swap_chain {
                        if sc
                            .ResizeBuffers(
                                2,
                                pw as u32,
                                ph as u32,
                                DXGI_FORMAT_B8G8R8A8_UNORM,
                                DXGI_SWAP_CHAIN_FLAG(0),
                            )
                            .is_err()
                        {
                            return false;
                        }
                    } else {
                        let Ok(factory2): windows::core::Result<IDXGIFactory2> =
                            CreateDXGIFactory2(windows::Win32::Graphics::Dxgi::DXGI_CREATE_FACTORY_FLAGS(0))
                        else {
                            return false;
                        };
                        let desc = DXGI_SWAP_CHAIN_DESC1 {
                            Width: pw as u32,
                            Height: ph as u32,
                            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            Stereo: false.into(),
                            SampleDesc: DXGI_SAMPLE_DESC {
                                Count: 1,
                                Quality: 0,
                            },
                            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                            BufferCount: 2,
                            Scaling: windows::Win32::Graphics::Dxgi::DXGI_SCALING_STRETCH,
                            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                            Flags: 0,
                        };
                        let Ok(sc) = factory2.CreateSwapChainForComposition(&gpu.dxgi_device, &desc, None) else {
                            return false;
                        };
                        gpu.swap_chain = Some(sc);
                    }

                    let Some(ref sc) = gpu.swap_chain else {
                        return false;
                    };
                    let Ok(surface): windows::core::Result<IDXGISurface> = sc.GetBuffer(0) else {
                        return false;
                    };
                    let bmp_props = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0 * scale,
                        dpiY: 96.0 * scale,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                        colorContext: std::mem::ManuallyDrop::new(None),
                    };
                    let Ok(tbmp) = gpu.d2d_ctx.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props)) else {
                        return false;
                    };
                    gpu.d2d_ctx.SetTarget(&tbmp);
                    gpu.target_bmp = Some(tbmp);
                    gpu.needs_commit = true;
                    self.width = pw;
                    self.height = ph;
                }

                self.rt.SetDpi(96.0 * scale, 96.0 * scale);
                self.rt.BeginDraw();
                self.rt.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
                return true;
            }

            if pw != self.width || ph != self.height || self.dib.is_invalid() {
                if !self.dib.is_invalid() {
                    SelectObject(self.mem_dc, self.old_bmp);
                    let _ = DeleteObject(self.dib);
                    self.dib = HBITMAP::default();
                }
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: pw,
                        biHeight: -ph,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let Ok(hbmp) =
                    CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                else {
                    return false;
                };
                self.old_bmp = SelectObject(self.mem_dc, hbmp);
                self.dib = hbmp;
                self.bits = bits as *mut u8;
                self.width = pw;
                self.height = ph;
            }

            let bind_rc = RECT {
                left: 0,
                top: 0,
                right: pw,
                bottom: ph,
            };
            if let Some(ref dc_rt) = self.dc_rt {
                if dc_rt.BindDC(self.mem_dc, &bind_rc).is_err() {
                    return false;
                }
            }
            self.rt.SetDpi(96.0 * scale, 96.0 * scale);
            self.rt.BeginDraw();
            self.rt.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
            true
        }
    }

    pub fn end_and_present(&mut self, hwnd: HWND) {
        unsafe {
            if self.rt.EndDraw(None, None).is_err() {
                return;
            }
            if let Some(ref mut gpu) = self.gpu {
                if let Some(ref sc) = gpu.swap_chain {
                    let _ = sc.Present(0, DXGI_PRESENT(0));
                    if gpu.bound_hwnd != hwnd.0 as isize || gpu.dcomp_target.is_none() {
                        if let Ok(target) = gpu.dcomp_device.CreateTargetForHwnd(hwnd, true) {
                            if let Ok(visual) = gpu.dcomp_device.CreateVisual() {
                                let _ = visual.SetContent(sc);
                                let _ = target.SetRoot(&visual);
                                let _ = gpu.dcomp_device.Commit();
                                gpu.dcomp_target = Some(target);
                                gpu.dcomp_visual = Some(visual);
                                gpu.bound_hwnd = hwnd.0 as isize;
                                gpu.needs_commit = false;
                            }
                        }
                    } else if gpu.needs_commit {
                        let _ = gpu.dcomp_device.Commit();
                        gpu.needs_commit = false;
                    }
                }
                return;
            }
            let screen_dc = GetDC(HWND::default());
            let pt_src = POINT { x: 0, y: 0 };
            let sz = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                None,
                Some(&sz),
                self.mem_dc,
                Some(&pt_src),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(HWND::default(), screen_dc);
        }
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_invalid() {
                SelectObject(self.mem_dc, self.old_bmp);
                let _ = DeleteObject(self.dib);
            }
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

pub unsafe fn draw_rounded_bitmap(
    rt: &ID2D1RenderTarget,
    bmp: &ID2D1Bitmap,
    dest: D2D_RECT_F,
    radius: f32,
    rotation_deg: f32,
    opacity: f32,
) {
    let sz = bmp.GetSize();
    if sz.width < 1.0 || sz.height < 1.0 {
        return;
    }
    let dw = (dest.right - dest.left).max(1.0);
    let dh = (dest.bottom - dest.top).max(1.0);
    let scale = (dw / sz.width).max(dh / sz.height);
    let sw = sz.width * scale;
    let sh = sz.height * scale;
    let tx = dest.left + (dw - sw) * 0.5;
    let ty = dest.top + (dh - sh) * 0.5;

    let mut mat = Matrix3x2 {
        M11: scale,
        M12: 0.0,
        M21: 0.0,
        M22: scale,
        M31: tx,
        M32: ty,
    };

    if rotation_deg.abs() > 0.01 {
        let cx = (dest.left + dest.right) * 0.5;
        let cy = (dest.top + dest.bottom) * 0.5;
        let rad = rotation_deg.to_radians();
        let (s, c) = rad.sin_cos();
        let rot = Matrix3x2 {
            M11: c,
            M12: s,
            M21: -s,
            M22: c,
            M31: cx - cx * c + cy * s,
            M32: cy - cx * s - cy * c,
        };
        mat = Matrix3x2 {
            M11: mat.M11 * rot.M11 + mat.M12 * rot.M21,
            M12: mat.M11 * rot.M12 + mat.M12 * rot.M22,
            M21: mat.M21 * rot.M11 + mat.M22 * rot.M21,
            M22: mat.M21 * rot.M12 + mat.M22 * rot.M22,
            M31: mat.M31 * rot.M11 + mat.M32 * rot.M21 + rot.M31,
            M32: mat.M31 * rot.M12 + mat.M32 * rot.M22 + rot.M32,
        };
    }

    let bbp = D2D1_BITMAP_BRUSH_PROPERTIES {
        extendModeX: D2D1_EXTEND_MODE_CLAMP,
        extendModeY: D2D1_EXTEND_MODE_CLAMP,
        interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    };
    let bp = D2D1_BRUSH_PROPERTIES {
        opacity: opacity.clamp(0.0, 1.0),
        transform: mat,
    };
    if let Ok(brush) = rt.CreateBitmapBrush(bmp, Some(&bbp), Some(&bp)) {
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: dest,
                radiusX: radius,
                radiusY: radius,
            },
            &brush,
        );
    }
}

/// Clips drawing strictly to an anti-aliased rounded rectangle using a Direct2D geometric layer mask.
pub unsafe fn with_rounded_clip<F: FnOnce()>(
    factory: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    draw_fn: F,
) {
    let rr = D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    };
    if let Ok(geom) = factory.CreateRoundedRectangleGeometry(&rr) {
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(geom.into())),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&params, None);
        draw_fn();
        rt.PopLayer();
        // Drop the ManuallyDrop geometry cleanly
        let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
    } else {
        rt.PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        draw_fn();
        rt.PopAxisAlignedClip();
    }
}

fn reorder_bars(bars: &[f32; NUM_BARS], dir: VisDirection) -> [f32; NUM_BARS] {
    let mut out = *bars;
    match dir {
        VisDirection::LeftToRight => {}
        VisDirection::RightToLeft => {
            out.reverse();
        }
        VisDirection::CenterOut => {
            // Bass/lows in the center, highs radiating out to both left & right edges
            let mid = NUM_BARS / 2;
            for i in 0..NUM_BARS {
                let dist = if i < mid { mid - 1 - i } else { i - mid };
                let src = (dist * 2).min(NUM_BARS - 1);
                out[i] = bars[src];
            }
        }
    }
    out
}

/// Smooth audio spectrum renderer (Bars, Mirrored, or Cubic-Bezier Smooth Wave with direction support)
pub unsafe fn draw_visualizer(
    factory: &ID2D1Factory,
    icons: &VectorIcons,
    rt: &ID2D1RenderTarget,
    mode: VisualizerMode,
    dir: VisDirection,
    raw_bars: &[f32; NUM_BARS],
    area: D2D_RECT_F,
    accent: [f32; 3],
    alpha: f32,
    sensitivity: f32,
) {
    if mode == VisualizerMode::Off {
        return;
    }
    let w = area.right - area.left;
    let h = area.bottom - area.top;
    if w < 8.0 || h < 4.0 {
        return;
    }
    let bars = reorder_bars(raw_bars, dir);

    let Ok(brush) = rt.CreateSolidColorBrush(&color(accent[0], accent[1], accent[2], alpha), None)
    else {
        return;
    };

    let step = w / (NUM_BARS as f32);
    match mode {
        VisualizerMode::Bars => {
            let bw = (step * 0.56).clamp(1.8, 5.0);
            for (i, &raw) in bars.iter().enumerate() {
                let v = (raw * sensitivity).clamp(0.0, 1.0);
                let bh = (v * h).max(2.0);
                let x = area.left + i as f32 * step + (step - bw) * 0.5;
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x,
                            top: area.bottom - bh,
                            right: x + bw,
                            bottom: area.bottom,
                        },
                        radiusX: bw * 0.5,
                        radiusY: bw * 0.5,
                    },
                    &brush,
                );
            }
        }
        VisualizerMode::Mirrored => {
            let bw = (step * 0.54).clamp(1.8, 4.8);
            let mid = (area.top + area.bottom) * 0.5;
            for (i, &raw) in bars.iter().enumerate() {
                let v = (raw * sensitivity).clamp(0.0, 1.0);
                let half_h = (v * h * 0.48).max(1.4);
                let x = area.left + i as f32 * step + (step - bw) * 0.5;
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: x,
                            top: mid - half_h,
                            right: x + bw,
                            bottom: mid + half_h,
                        },
                        radiusX: bw * 0.5,
                        radiusY: bw * 0.5,
                    },
                    &brush,
                );
            }
        }
        VisualizerMode::Wave | VisualizerMode::SilkWaves => {
            let mut pts = [D2D_POINT_2F { x: 0.0, y: 0.0 }; NUM_BARS];
            for (i, &raw) in bars.iter().enumerate() {
                let v = (raw * sensitivity).clamp(0.0, 1.0);
                pts[i] = D2D_POINT_2F {
                    x: area.left + (i as f32 / (NUM_BARS - 1) as f32) * w,
                    y: area.bottom - 1.5 - (v * (h - 3.0)),
                };
            }

            // Soft filled glow under the Bezier wave
            if let Ok(fill_path) = factory.CreatePathGeometry() {
                if let Ok(sink) = fill_path.Open() {
                    sink.BeginFigure(
                        D2D_POINT_2F {
                            x: pts[0].x,
                            y: area.bottom,
                        },
                        D2D1_FIGURE_BEGIN_FILLED,
                    );
                    sink.AddLine(pts[0]);
                    for i in 0..(NUM_BARS - 1) {
                        let mid_x = (pts[i].x + pts[i + 1].x) * 0.5;
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F {
                                x: mid_x,
                                y: pts[i].y,
                            },
                            point2: D2D_POINT_2F {
                                x: mid_x,
                                y: pts[i + 1].y,
                            },
                            point3: pts[i + 1],
                        });
                    }
                    sink.AddLine(D2D_POINT_2F {
                        x: pts[NUM_BARS - 1].x,
                        y: area.bottom,
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    if let Ok(fb) = rt.CreateSolidColorBrush(
                        &color(accent[0], accent[1], accent[2], alpha * 0.22),
                        None,
                    ) {
                        rt.FillGeometry(&fill_path, &fb, None);
                    }
                }
            }

            // Crisp Cubic Bezier stroke
            if let Ok(stroke_path) = factory.CreatePathGeometry() {
                if let Ok(sink) = stroke_path.Open() {
                    sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_HOLLOW);
                    for i in 0..(NUM_BARS - 1) {
                        let mid_x = (pts[i].x + pts[i + 1].x) * 0.5;
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F {
                                x: mid_x,
                                y: pts[i].y,
                            },
                            point2: D2D_POINT_2F {
                                x: mid_x,
                                y: pts[i + 1].y,
                            },
                            point3: pts[i + 1],
                        });
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    // Soft luminous bloom pass behind the crisp wave
                    if let Ok(gb) = rt.CreateSolidColorBrush(
                        &color(accent[0], accent[1], accent[2], alpha * 0.36),
                        None,
                    ) {
                        rt.DrawGeometry(&stroke_path, &gb, 5.4, icons.stroke_style());
                    }
                    if let Ok(sb) = rt.CreateSolidColorBrush(
                        &color(
                            (accent[0] + 0.22).min(1.0),
                            (accent[1] + 0.22).min(1.0),
                            (accent[2] + 0.22).min(1.0),
                            (alpha * 1.1).clamp(0.0, 1.0),
                        ),
                        None,
                    ) {
                        rt.DrawGeometry(&stroke_path, &sb, 1.85, icons.stroke_style());
                    }
                }
            }
        }
        VisualizerMode::Off => {}
    }
}

/// Draws a dynamic, lively multi-band Beat Aura behind the cover art (8 directional lobes pulsing to individual FFT bands!)
pub unsafe fn draw_visualizer_around_rect(
    rt: &ID2D1RenderTarget,
    bars: &[f32; NUM_BARS],
    cover: D2D_RECT_F,
    cover_radius: f32,
    accent: [f32; 3],
    alpha: f32,
    sensitivity: f32,
    max_spread: f32,
) {
    let bass = ((bars[0] + bars[1] + bars[2]) / 3.0 * sensitivity).clamp(0.0, 1.0);
    let mid = ((bars[4] + bars[5] + bars[6]) / 3.0 * sensitivity).clamp(0.0, 1.0);
    let high = ((bars[9] + bars[10] + bars[11]) / 3.0 * sensitivity).clamp(0.0, 1.0);
    let energy = (bass * 0.55 + mid * 0.30 + high * 0.15).clamp(0.0, 1.0);
    if energy < 0.015 {
        return;
    }

    let cx = (cover.left + cover.right) * 0.5;
    let cy = (cover.top + cover.bottom) * 0.5;
    let hw = (cover.right - cover.left) * 0.5;
    let hh = (cover.bottom - cover.top) * 0.5;

    // 1. Directional frequency-driven radial lobes around the perimeter (non-static!)
    let lobe_dirs: [(f32, f32, usize); 8] = [
        (-0.85, -0.85, 0),
        (0.0, -1.0, 2),
        (0.85, -0.85, 4),
        (1.0, 0.0, 6),
        (0.85, 0.85, 1),
        (0.0, 1.0, 3),
        (-0.85, 0.85, 5),
        (-1.0, 0.0, 7),
    ];
    for &(dx, dy, bin) in &lobe_dirs {
        let bv = (bars[bin] * sensitivity).clamp(0.0, 1.0);
        if bv < 0.03 {
            continue;
        }
        let rad = max_spread * (0.65 + 1.15 * bv) + hw.min(hh) * 0.42;
        let lx = cx + dx * (hw * 0.72 + bv * max_spread * 0.35);
        let ly = cy + dy * (hh * 0.72 + bv * max_spread * 0.35);
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: color(accent[0], accent[1], accent[2], (0.58 * bv * alpha).clamp(0.0, 0.75)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: color(accent[0], accent[1], accent[2], 0.0),
            },
        ];
        if let Ok(gs) =
            rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        {
            let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F { x: lx, y: ly },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rad,
                radiusY: rad,
            };
            if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: lx, y: ly },
                        radiusX: rad,
                        radiusY: rad,
                    },
                    &rb,
                );
            }
        }
    }

    // 2. Crisp inner beat-reactive rim halo hugging the rounded cover art
    let rim_spread = 2.0 + max_spread * 0.45 * energy;
    let rr = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: cover.left - rim_spread,
            top: cover.top - rim_spread,
            right: cover.right + rim_spread,
            bottom: cover.bottom + rim_spread,
        },
        radiusX: cover_radius + rim_spread * 0.75,
        radiusY: cover_radius + rim_spread * 0.75,
    };
    if let Ok(b) = rt.CreateSolidColorBrush(
        &color(accent[0], accent[1], accent[2], 0.30 * energy * alpha),
        None,
    ) {
        rt.FillRoundedRectangle(&rr, &b);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitZone {
    None,
    CoverArt,
    OpenPlayer,
    Prev,
    PlayPause,
    Next,
    Like,
    Vpn,
    Settings,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutZones {
    pub cover_art: D2D_RECT_F,
    pub open_player: D2D_RECT_F,
    pub prev: D2D_RECT_F,
    pub play_pause: D2D_RECT_F,
    pub next: D2D_RECT_F,
    pub like: D2D_RECT_F,
    pub vpn: D2D_RECT_F,
    pub settings: D2D_RECT_F,
}

#[inline]
pub fn rect_contains(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    r.right > r.left && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

impl LayoutZones {
    pub fn hit_test(&self, x: f32, y: f32) -> HitZone {
        if rect_contains(self.prev, x, y) {
            HitZone::Prev
        } else if rect_contains(self.play_pause, x, y) {
            HitZone::PlayPause
        } else if rect_contains(self.next, x, y) {
            HitZone::Next
        } else if rect_contains(self.like, x, y) {
            HitZone::Like
        } else if rect_contains(self.vpn, x, y) {
            HitZone::Vpn
        } else if rect_contains(self.settings, x, y) {
            HitZone::Settings
        } else if rect_contains(self.cover_art, x, y) {
            HitZone::CoverArt
        } else if rect_contains(self.open_player, x, y) {
            HitZone::OpenPlayer
        } else {
            HitZone::None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum HudKind {
    Volume(f32),
    Like(bool),
    Shuffle(bool),
    Repeat(u8),
}

pub struct IslandRenderer {
    pub surface: LayeredSurface,
    title_fmt: IDWriteTextFormat,
    artist_fmt: IDWriteTextFormat,
    vpn_fmt: IDWriteTextFormat,
    cover_bitmap: Option<ID2D1Bitmap>,
    prev_cover_bitmap: Option<ID2D1Bitmap>,
    cover_fade: f32,
    cover_version: u64,
    smooth_accent: [f32; 3],
    smooth_secondary: [f32; 3],

    /// macOS Physics Springs
    pub media_scale: Spring,
    pub vpn_scale: Spring,
    pub vpn_on_t: Spring,
    pub vpn_busy_timer: f32,
    pub vpn_phase: f32,
    pub last_vpn_connected: bool,
    pub controls_reveal: Spring,
    pub track_slide: Spring,
    pub btn_prev_scale: Spring,
    pub btn_play_scale: Spring,
    pub btn_next_scale: Spring,
    pub btn_like_scale: Spring,
    pub btn_gear_scale: Spring,
    pub like_burst: f32,
    pub unlike_burst: f32,
    pub like_t: f32,
    pub last_liked: bool,
    pub hud_kind: Option<HudKind>,
    pub hud_timer: f32,
    pub hud_t: Spring,
    pub hud_vol_bar: Spring,
    pub hud_burst: f32,
    pub marquee: MarqueeState,
    last_track_sig: String,
    vinyl_angle: f32,
    play_morph: f32,

    pub zones: LayoutZones,
}

impl IslandRenderer {
    pub fn new(use_gpu: bool) -> windows::core::Result<Self> {
        let surface = if use_gpu {
            LayeredSurface::new_gpu()?
        } else {
            LayeredSurface::new()?
        };
        let title_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            12.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;
        let artist_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            true,
        )?;
        let vpn_fmt = surface.make_text_format(
            w!("Segoe UI Variable Display"),
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            false,
        )?;

        Ok(Self {
            surface,
            title_fmt,
            artist_fmt,
            vpn_fmt,
            cover_bitmap: None,
            prev_cover_bitmap: None,
            cover_fade: 1.0,
            cover_version: 0,
            smooth_accent: [0.42, 0.74, 1.0],
            smooth_secondary: [0.14, 0.17, 0.25],
            media_scale: Spring::new(1.0),
            vpn_scale: Spring::new(1.0),
            vpn_on_t: Spring::new(0.0),
            vpn_busy_timer: 0.0,
            vpn_phase: 0.0,
            last_vpn_connected: false,
            controls_reveal: Spring::new(1.0),
            track_slide: Spring::new(0.0),
            btn_prev_scale: Spring::new(1.0),
            btn_play_scale: Spring::new(1.0),
            btn_next_scale: Spring::new(1.0),
            btn_like_scale: Spring::new(1.0),
            btn_gear_scale: Spring::new(1.0),
            like_burst: 0.0,
            unlike_burst: 0.0,
            like_t: 0.0,
            last_liked: false,
            hud_kind: None,
            hud_timer: 0.0,
            hud_t: Spring::new(0.0),
            hud_vol_bar: Spring::new(0.5),
            hud_burst: 0.0,
            marquee: MarqueeState::default(),
            last_track_sig: String::new(),
            vinyl_angle: 0.0,
            play_morph: 0.0,
            zones: LayoutZones::default(),
        })
    }

    pub fn trigger_hud(&mut self, kind: HudKind) {
        if let HudKind::Volume(v) = kind {
            let vc = v.clamp(0.0, 1.0);
            if self.hud_timer <= 0.01 {
                self.hud_vol_bar.value = vc;
            }
            self.hud_vol_bar.target = vc;
        } else if matches!(kind, HudKind::Like(true)) {
            self.hud_burst = 1.0;
        } else if matches!(kind, HudKind::Like(false)) {
            self.hud_burst = 1.0;
            self.unlike_burst = 1.0;
        }
        self.hud_kind = Some(kind);
        self.hud_timer = 1.45;
        self.hud_t.target = 1.0;
        self.media_scale.impulse(1.5);
    }

    pub fn trigger_like_anim(&mut self, will_like: bool) {
        if will_like {
            self.btn_like_scale.impulse(5.8);
            self.like_burst = 1.0;
            self.unlike_burst = 0.0;
        } else {
            self.btn_like_scale.impulse(-4.4);
            self.unlike_burst = 1.0;
            self.like_burst = 0.0;
        }
    }

    pub fn trigger_press_bounce(&mut self, zone: HitZone) {
        match zone {
            HitZone::Prev => self.btn_prev_scale.impulse(-4.2),
            HitZone::PlayPause => self.btn_play_scale.impulse(-4.8),
            HitZone::Next => self.btn_next_scale.impulse(-4.2),
            HitZone::Settings => self.btn_gear_scale.impulse(-4.0),
            HitZone::Vpn => {
                self.vpn_scale.impulse(-3.0);
                self.vpn_busy_timer = 2.8;
            }
            HitZone::CoverArt | HitZone::OpenPlayer => self.media_scale.impulse(-1.8),
            HitZone::Like => self.btn_like_scale.impulse(-4.2),
            HitZone::None => {}
        }
    }

    unsafe fn draw_capsule_background(
        rt: &ID2D1RenderTarget,
        rect: D2D_RECT_F,
        radius: f32,
        cfg: &AppConfig,
        acc: [f32; 3],
        sec: [f32; 3],
        has_media: bool,
        hovered: bool,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        let base_a = cfg.opacity.clamp(0.35, 1.0);

        let lk = look::now();
        let is_black = cfg.theme == crate::config::AppTheme::Black || (lk.from_host && lk.theme.is_black());

        if is_black {
            if let Ok(bg) = rt.CreateSolidColorBrush(&color(0.0, 0.0, 0.0, base_a), None) {
                rt.FillRoundedRectangle(&rr, &bg);
            }
        } else if cfg.light_theme {
            // Crisp Light Theme surface for ALL presets (#F5F5F7 base with subtle preset character)
            let bg_c = match cfg.style {
                VisualStyle::ImmersiveGlow => color(
                    0.92 + acc[0] * 0.06,
                    0.92 + acc[1] * 0.06,
                    0.94 + acc[2] * 0.05,
                    base_a,
                ),
                VisualStyle::MacOsDynamic => color(0.975, 0.975, 0.985, base_a),
                _ => color(0.961, 0.961, 0.969, base_a),
            };
            if let Ok(bg) = rt.CreateSolidColorBrush(&bg_c, None) {
                rt.FillRoundedRectangle(&rr, &bg);
            }
        } else {
        match cfg.style {
            VisualStyle::WindhawkClassic | VisualStyle::MacOsDynamic => {
                // Clean deep matte obsidian (#141519) matching Windhawk Screenshot 1 & macOS Dynamic Island
                let bg_c = if cfg.style == VisualStyle::MacOsDynamic {
                    color(0.055, 0.058, 0.072, base_a)
                } else {
                    color(0.082, 0.086, 0.104, base_a)
                };
                if let Ok(bg) = rt.CreateSolidColorBrush(&bg_c, None) {
                    rt.FillRoundedRectangle(&rr, &bg);
                }
            }
            VisualStyle::RustyDock | VisualStyle::VinylCard | VisualStyle::UsagiSignature => {
                // Exact RustyFiles palette: #1C1C1E (dark) / #F5F5F7 (light)
                let bg_c = if cfg.light_theme {
                    color(0.961, 0.961, 0.969, base_a)
                } else {
                    color(0.110, 0.110, 0.118, base_a)
                };
                if let Ok(bg) = rt.CreateSolidColorBrush(&bg_c, None) {
                    rt.FillRoundedRectangle(&rr, &bg);
                }
            }
            VisualStyle::ImmersiveGlow => {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: color(
                            sec[0] * 0.72 + acc[0] * 0.28,
                            sec[1] * 0.72 + acc[1] * 0.28,
                            sec[2] * 0.72 + acc[2] * 0.28,
                            base_a,
                        ),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: color(0.075, 0.080, 0.105, base_a),
                    },
                ];
                if let Ok(gs) =
                    rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                {
                    let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: D2D_POINT_2F {
                            x: rect.left,
                            y: rect.top,
                        },
                        endPoint: D2D_POINT_2F {
                            x: rect.right,
                            y: rect.bottom,
                        },
                    };
                    if let Ok(grad) = rt.CreateLinearGradientBrush(&lp, None, &gs) {
                        rt.FillRoundedRectangle(&rr, &grad);
                    }
                }
            }
            VisualStyle::LiquidPill => {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: color(
                            0.15 + acc[0] * 0.14,
                            0.16 + acc[1] * 0.14,
                            0.21 + acc[2] * 0.14,
                            (base_a * 0.92).clamp(0.35, 0.96),
                        ),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: color(0.075, 0.080, 0.105, base_a),
                    },
                ];
                if let Ok(gs) =
                    rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                {
                    let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: D2D_POINT_2F {
                            x: rect.left,
                            y: rect.top,
                        },
                        endPoint: D2D_POINT_2F {
                            x: rect.left,
                            y: rect.bottom,
                        },
                    };
                    if let Ok(grad) = rt.CreateLinearGradientBrush(&lp, None, &gs) {
                        rt.FillRoundedRectangle(&rr, &grad);
                    }
                }
            }
        }
        }

        // Ambient radial cover glow on the left of the media capsule
        if has_media && cfg.dynamic_cover_tint && cfg.cover_glow_strength > 0.01 {
            let glow_a = (cfg.cover_glow_strength * 0.42 * base_a).clamp(0.0, 0.55);
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: color(acc[0], acc[1], acc[2], glow_a),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: color(acc[0], acc[1], acc[2], 0.0),
                },
            ];
            if let Ok(gs) =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: D2D_POINT_2F {
                        x: rect.left + 26.0,
                        y: (rect.top + rect.bottom) * 0.5,
                    },
                    gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                    radiusX: (rect.right - rect.left) * 0.52,
                    radiusY: (rect.bottom - rect.top) * 1.4,
                };
                if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                    rt.FillRoundedRectangle(&rr, &rb);
                }
            }
        }

        // Crisp 1px glass border (strictly hidden when show_border == false!)
        if cfg.show_border && cfg.border_opacity > 0.005 {
            let br_a = (cfg.border_opacity + if hovered { 0.05 } else { 0.0 }).clamp(0.0, 0.60);
            if let Ok(rim) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, br_a), None) {
                rt.DrawRoundedRectangle(&rr, &rim, 1.0, None);
            }
        }
    }

    pub fn render(
        &mut self,
        hwnd: HWND,
        dt: f32,
        scale: f32,
        cfg: &AppConfig,
        media: &MediaState,
        bars: &[f32; NUM_BARS],
        vpn_connected: bool,
        hover: HitZone,
        window_hovered: bool,
    ) {
        let total_dip_w = cfg.total_window_dip_width() as f32;
        let total_dip_h = cfg.total_window_dip_height() as f32;
        let phys_w = (total_dip_w * scale).round() as i32;
        let phys_h = (total_dip_h * scale).round() as i32;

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
            self.cover_fade = (self.cover_fade + dt * 3.6).min(1.0);
            if self.cover_fade >= 1.0 {
                self.prev_cover_bitmap = None;
            }
        }

        // Detect track change -> trigger macOS Dynamic Island bounce & vertical text glide!
        let sig = format!("{}|{}", media.title, media.artist);
        if sig != self.last_track_sig {
            if !self.last_track_sig.is_empty() && media.has_session {
                self.track_slide.snap(7.0);
                self.media_scale.impulse(0.65);
            }
            self.last_track_sig = sig.clone();
        }
        self.marquee.reset_if_changed(&sig);

        // Step macOS Springs
        let prof = cfg.anim_profile;
        let spd = cfg.anim_speed;
        let bnc = cfg.anim_bounce;

        let media_hovered = window_hovered && hover != HitZone::Vpn;
        let vpn_hovered = window_hovered && hover == HitZone::Vpn;

        self.media_scale.target = if cfg.hover_expand && media_hovered {
            1.022
        } else {
            1.0
        };
        self.vpn_scale.target = if cfg.hover_expand && vpn_hovered {
            1.036
        } else {
            1.0
        };
        self.controls_reveal.target = if !cfg.hover_controls || media_hovered {
            1.0
        } else {
            0.0
        };
        self.track_slide.target = 0.0;

        self.btn_prev_scale.target = if hover == HitZone::Prev { 1.14 } else { 1.0 };
        self.btn_play_scale.target = if hover == HitZone::PlayPause { 1.15 } else { 1.0 };
        self.btn_next_scale.target = if hover == HitZone::Next { 1.14 } else { 1.0 };
        self.btn_like_scale.target = if hover == HitZone::Like { 1.15 } else { 1.0 };
        self.btn_gear_scale.target = if hover == HitZone::Settings { 1.14 } else { 1.0 };

        self.last_liked = media.liked;
        if self.like_burst > 0.0 {
            self.like_burst = (self.like_burst - dt * 2.4).max(0.0);
        }
        if self.unlike_burst > 0.0 {
            self.unlike_burst = (self.unlike_burst - dt * 2.6).max(0.0);
        }
        self.like_t = lerp(
            self.like_t,
            if media.liked { 1.0 } else { 0.0 },
            (dt * 10.0).clamp(0.04, 0.35),
        );
        if self.hud_timer > 0.0 {
            self.hud_timer = (self.hud_timer - dt).max(0.0);
        }
        self.hud_t.target = if self.hud_timer > 0.0 { 1.0 } else { 0.0 };
        self.hud_t.step(dt, prof, spd * 1.15, bnc * 0.85);
        self.hud_vol_bar.step(dt, prof, spd * 1.35, 0.75);
        if self.hud_burst > 0.0 {
            self.hud_burst = (self.hud_burst - dt * 2.2).max(0.0);
        }

        self.media_scale.step(dt, prof, spd, bnc);
        self.vpn_scale.step(dt, prof, spd, bnc);
        if vpn_connected != self.last_vpn_connected {
            self.last_vpn_connected = vpn_connected;
            self.vpn_busy_timer = 0.0;
            self.vpn_scale.impulse(2.4);
        }
        if self.vpn_busy_timer > 0.0 {
            self.vpn_busy_timer = (self.vpn_busy_timer - dt).max(0.0);
        }
        self.vpn_phase = (self.vpn_phase + dt * 3.2) % std::f32::consts::TAU;
        self.vpn_on_t.target = if vpn_connected { 1.0 } else { 0.0 };
        self.vpn_on_t.step(dt, prof, spd * 0.9, 1.0);
        self.controls_reveal.step(dt, prof, spd, bnc);
        self.track_slide.step(dt, prof, spd, bnc);
        self.btn_prev_scale.step(dt, prof, spd * 1.2, bnc);
        self.btn_play_scale.step(dt, prof, spd * 1.2, bnc);
        self.btn_next_scale.step(dt, prof, spd * 1.2, bnc);
        self.btn_like_scale.step(dt, prof, spd * 1.2, bnc);
        self.btn_gear_scale.step(dt, prof, spd * 1.2, bnc);

        let target_acc = if cfg.dynamic_cover_tint && media.has_session {
            if self.cover_bitmap.is_some() {
                media.accent_rgb
            } else {
                [0.52, 0.72, 0.88]
            }
        } else {
            let lk = look::now();
            if lk.from_host {
                lk.accent.rgb_f32()
            } else {
                [0.88, 0.72, 0.65]
            }
        };
        let target_sec = if cfg.dynamic_cover_tint && media.has_session {
            if self.cover_bitmap.is_some() {
                media.secondary_rgb
            } else {
                [0.10, 0.14, 0.19]
            }
        } else {
            [0.14, 0.16, 0.22]
        };
        let color_rate = (dt * 6.0).clamp(0.02, 0.35);
        for i in 0..3 {
            self.smooth_accent[i] = lerp(self.smooth_accent[i], target_acc[i], color_rate);
            self.smooth_secondary[i] = lerp(self.smooth_secondary[i], target_sec[i], color_rate);
        }
        if media.is_playing {
            self.vinyl_angle = (self.vinyl_angle + dt * 52.0) % 360.0;
        }
        let pm_target = if media.is_playing { 1.0 } else { 0.0 };
        self.play_morph = lerp(self.play_morph, pm_target, (dt * 14.0).clamp(0.08, 0.45));

        if !self.surface.begin(phys_w, phys_h, scale) {
            return;
        }

        // Clip rendering strictly to the current monitor's physical bounds so
        // AroundCover glow / visualizers never bleed onto an adjacent monitor,
        // while staying completely unclipped when moved away from the screen edge.
        let mut monitor_clipped = false;
        unsafe {
            let mut wr = windows::Win32::Foundation::RECT::default();
            if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut wr).is_ok() {
                let hmon = windows::Win32::Graphics::Gdi::MonitorFromWindow(
                    hwnd,
                    windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                );
                let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO {
                    cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
                    ..Default::default()
                };
                if windows::Win32::Graphics::Gdi::GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    let mr = mi.rcMonitor;
                    let clip_rc = D2D_RECT_F {
                        left: (mr.left - wr.left) as f32 / scale,
                        top: (mr.top - wr.top) as f32 / scale,
                        right: (mr.right - wr.left) as f32 / scale,
                        bottom: (mr.bottom - wr.top) as f32 / scale,
                    };
                    self.surface.rt.PushAxisAlignedClip(
                        &clip_rc,
                        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    );
                    monitor_clipped = true;
                }
            }
        }

        let acc = self.smooth_accent;
        let sec = self.smooth_secondary;
        let pad_x = 12.0f32;
        let pad_y = 4.0f32;
        let bar_h = cfg.height as f32;
        let radius = match cfg.style {
            VisualStyle::LiquidPill | VisualStyle::VinylCard | VisualStyle::MacOsDynamic => {
                (cfg.corner_radius).min(bar_h * 0.5)
            }
            _ => cfg.corner_radius.min(bar_h * 0.5),
        };

        let show_media = cfg.enable_media && !(cfg.hide_when_no_media && !media.has_session);
        let is_split =
            cfg.enable_vpn && (cfg.capsule_layout == CapsuleLayout::Split || !show_media);
        let split_vpn_w = if is_split {
            match cfg.vpn_badge_style {
                VpnBadgeStyle::FullBadge => 100.0,
                VpnBadgeStyle::IconText => 88.0,
                VpnBadgeStyle::TextOnly => 70.0,
                VpnBadgeStyle::IconOnly => (cfg.height.max(38)) as f32,
            }
        } else {
            0.0
        };
        let media_base_w = if show_media {
            cfg.width as f32
        } else {
            0.0
        };
        let gap = if show_media && is_split {
            cfg.capsule_gap as f32
        } else {
            0.0
        };

        // Compute Media Capsule & Split VPN Capsule rects
        let (media_raw_rect, vpn_raw_rect) = if !cfg.enable_media && is_split {
            (
                D2D_RECT_F::default(),
                D2D_RECT_F {
                    left: pad_x,
                    top: pad_y,
                    right: pad_x + split_vpn_w,
                    bottom: pad_y + bar_h,
                },
            )
        } else if is_split && cfg.swap_order {
            let vr = D2D_RECT_F {
                left: pad_x,
                top: pad_y,
                right: pad_x + split_vpn_w,
                bottom: pad_y + bar_h,
            };
            let mr = D2D_RECT_F {
                left: vr.right + gap,
                top: pad_y,
                right: vr.right + gap + media_base_w,
                bottom: pad_y + bar_h,
            };
            (mr, vr)
        } else if is_split {
            let mr = D2D_RECT_F {
                left: pad_x,
                top: pad_y,
                right: pad_x + media_base_w,
                bottom: pad_y + bar_h,
            };
            let vr = D2D_RECT_F {
                left: mr.right + gap,
                top: pad_y,
                right: mr.right + gap + split_vpn_w,
                bottom: pad_y + bar_h,
            };
            (mr, vr)
        } else {
            (
                D2D_RECT_F {
                    left: pad_x,
                    top: pad_y,
                    right: pad_x + media_base_w.max(48.0),
                    bottom: pad_y + bar_h,
                },
                D2D_RECT_F::default(),
            )
        };

        let mut zones = LayoutZones::default();

        unsafe {
            let rt = &self.surface.rt;
            let factory = &self.surface.d2d_factory;
            let icons = &self.surface.icons;

            // ==================== A. SEPARATE SPLIT VPN CAPSULE ====================
            if is_split {
                let vr = scale_rect_about_center(vpn_raw_rect, self.vpn_scale.value);
                zones.vpn = vr;
                Self::draw_capsule_background(
                    rt,
                    vr,
                    radius,
                    cfg,
                    if vpn_connected && cfg.vpn_green_bg {
                        [0.18, 0.86, 0.50]
                    } else {
                        acc
                    },
                    sec,
                    vpn_connected && cfg.vpn_green_bg,
                    vpn_hovered,
                );

                let vh = vr.bottom - vr.top;
                let vt = self.vpn_on_t.value.clamp(0.0, 1.0);
                let busy = self.vpn_busy_timer > 0.0;
                let pulse = 0.5 + 0.5 * self.vpn_phase.sin();

                // Smooth animated emerald glow when connected, or amber/cyan shimmer sweep while connecting!
                if busy {
                    with_rounded_clip(factory, rt, vr, radius, || {
                        let sweep_x = vr.left + (vr.right - vr.left) * ((self.vpn_phase / std::f32::consts::TAU));
                        let sw_stops = [
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: color(0.98, 0.72, 0.24, 0.26),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: color(0.98, 0.72, 0.24, 0.0),
                            },
                        ];
                        if let Ok(gs) = rt.CreateGradientStopCollection(
                            &sw_stops,
                            D2D1_GAMMA_2_2,
                            D2D1_EXTEND_MODE_CLAMP,
                        ) {
                            let rp = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                                center: D2D_POINT_2F {
                                    x: sweep_x,
                                    y: vr.top + vh * 0.5,
                                },
                                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                                radiusX: (vr.right - vr.left) * 0.55,
                                radiusY: vh * 0.95,
                            };
                            if let Ok(rb) = rt.CreateRadialGradientBrush(&rp, None, &gs) {
                                rt.FillRectangle(&vr, &rb);
                            }
                        }
                    });
                } else if vt > 0.02 && cfg.vpn_green_bg {
                    let g_col = if cfg.light_theme {
                        color(0.08, 0.68, 0.34, (0.24 + 0.04 * pulse) * vt)
                    } else {
                        color(0.14, 0.86, 0.48, (0.14 + 0.04 * pulse) * vt)
                    };
                    if let Ok(eb) = rt.CreateSolidColorBrush(&g_col, None) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: vr,
                                radiusX: radius,
                                radiusY: radius,
                            },
                            &eb,
                        );
                    }
                }

                let shield_col = if busy {
                    if cfg.light_theme {
                        color(0.76, 0.50, 0.06, 0.78 + 0.22 * pulse)
                    } else {
                        color(0.98, 0.76, 0.28, 0.70 + 0.30 * pulse)
                    }
                } else if cfg.light_theme {
                    color(
                        lerp(0.12, 0.04, vt),
                        lerp(0.14, 0.48, vt),
                        lerp(0.18, 0.24, vt),
                        lerp(0.92, 1.0, vt),
                    )
                } else {
                    color(
                        lerp(0.92, 0.24, vt),
                        lerp(0.94, 0.94, vt),
                        lerp(0.98, 0.56, vt),
                        lerp(0.92, 1.0, vt),
                    )
                };

                let txt = if busy {
                    if vpn_connected { "VPN..." } else { "VPN..." }
                } else if vpn_connected {
                    "VPN ON"
                } else {
                    "VPN OFF"
                };
                let txt_w: Vec<u16> = txt.encode_utf16().collect();
                let txt_col = if busy {
                    if cfg.light_theme {
                        color(0.72, 0.46, 0.04, 0.85 + 0.15 * pulse)
                    } else {
                        color(0.98, 0.82, 0.42, 0.78 + 0.22 * pulse)
                    }
                } else if cfg.light_theme {
                    color(
                        lerp(0.10, 0.03, vt),
                        lerp(0.11, 0.36, vt),
                        lerp(0.14, 0.18, vt),
                        lerp(0.94, 1.0, vt),
                    )
                } else {
                    color(
                        lerp(0.92, 0.88, vt),
                        lerp(0.94, 1.0, vt),
                        lerp(0.97, 0.93, vt),
                        lerp(0.92, 0.98, vt),
                    )
                };

                match cfg.vpn_badge_style {
                    VpnBadgeStyle::FullBadge => {
                        // Tight, crisp `[ 🛡 VPN OFF ● ]` (100px total width)
                        let sh_box = D2D_RECT_F {
                            left: vr.left + 8.0,
                            top: vr.top,
                            right: vr.left + 25.0,
                            bottom: vr.bottom,
                        };
                        icons.draw_shield(factory, rt, sh_box, 16.0, vpn_connected, shield_col);

                        if let Ok(tb) = rt.CreateSolidColorBrush(&txt_col, None) {
                            rt.DrawText(
                                &txt_w,
                                &self.vpn_fmt,
                                &D2D_RECT_F {
                                    left: vr.left + 29.0,
                                    top: vr.top,
                                    right: vr.right - 16.0,
                                    bottom: vr.bottom,
                                },
                                &tb,
                                Default::default(),
                                Default::default(),
                            );
                        }

                        let dot_col = if busy {
                            color(0.98, 0.74, 0.24, 0.65 + 0.35 * pulse)
                        } else if cfg.light_theme {
                            color(
                                lerp(0.45, 0.04, vt),
                                lerp(0.48, 0.48, vt),
                                lerp(0.55, 0.24, vt),
                                lerp(0.88, 1.0, vt),
                            )
                        } else {
                            color(
                                lerp(0.45, 0.20, vt),
                                lerp(0.48, 0.92, vt),
                                lerp(0.55, 0.52, vt),
                                lerp(0.88, 1.0, vt),
                            )
                        };
                        let dot_pt = D2D_POINT_2F {
                            x: vr.right - 11.0,
                            y: vr.top + vh * 0.5,
                        };
                        if busy || vt > 0.05 {
                            let halo_r = if busy {
                                4.0 + 4.5 * pulse
                            } else {
                                4.0 + 3.2 * pulse * vt
                            };
                            let halo_col = if busy {
                                color(0.98, 0.74, 0.24, 0.36 * (1.0 - pulse * 0.5))
                            } else if cfg.light_theme {
                                color(0.04, 0.48, 0.24, 0.24 * vt * (1.0 - pulse * 0.45))
                            } else {
                                color(0.20, 0.92, 0.52, 0.28 * vt * (1.0 - pulse * 0.45))
                            };
                            if let Ok(hb) = rt.CreateSolidColorBrush(&halo_col, None) {
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: dot_pt,
                                        radiusX: halo_r,
                                        radiusY: halo_r,
                                    },
                                    &hb,
                                );
                            }
                        }
                        if let Ok(db) = rt.CreateSolidColorBrush(&dot_col, None) {
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F {
                                        x: vr.right - 11.0,
                                        y: vr.top + vh * 0.5,
                                    },
                                    radiusX: 3.3,
                                    radiusY: 3.3,
                                },
                                &db,
                            );
                        }
                    }
                    VpnBadgeStyle::IconText => {
                        let sh_box = D2D_RECT_F {
                            left: vr.left + 9.0,
                            top: vr.top,
                            right: vr.left + 26.0,
                            bottom: vr.bottom,
                        };
                        icons.draw_shield(factory, rt, sh_box, 16.0, vpn_connected, shield_col);
                        if let Ok(tb) = rt.CreateSolidColorBrush(&txt_col, None) {
                            rt.DrawText(
                                &txt_w,
                                &self.vpn_fmt,
                                &D2D_RECT_F {
                                    left: vr.left + 30.0,
                                    top: vr.top,
                                    right: vr.right - 6.0,
                                    bottom: vr.bottom,
                                },
                                &tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                    VpnBadgeStyle::TextOnly => {
                        if let Ok(tb) = rt.CreateSolidColorBrush(&txt_col, None) {
                            let tw = self.surface.measure_text_width(txt, &self.vpn_fmt);
                            let lx = vr.left + ((vr.right - vr.left) - tw).max(4.0) * 0.5;
                            rt.DrawText(
                                &txt_w,
                                &self.vpn_fmt,
                                &D2D_RECT_F {
                                    left: lx,
                                    top: vr.top,
                                    right: vr.right - 4.0,
                                    bottom: vr.bottom,
                                },
                                &tb,
                                Default::default(),
                                Default::default(),
                            );
                        }
                    }
                    VpnBadgeStyle::IconOnly => {
                        icons.draw_shield(factory, rt, vr, 17.5, vpn_connected, shield_col);
                    }
                }
            }

            // ==================== B. MEDIA CAPSULE ====================
            if show_media {
                let mr = scale_rect_about_center(media_raw_rect, self.media_scale.value);
                let mh = mr.bottom - mr.top;
                let mw = mr.right - mr.left;

                Self::draw_capsule_background(
                    rt,
                    mr,
                    radius,
                    cfg,
                    acc,
                    sec,
                    media.has_session,
                    media_hovered,
                );

                // Full-capsule background visualizer (edge-to-edge, pixel-perfectly clipped to rounded capsule!)
                if cfg.visualizer_mode != VisualizerMode::Off
                    && cfg.taskbar_vis_placement == TaskbarVisPlacement::FullCapsule
                    && media.is_playing
                {
                    with_rounded_clip(factory, rt, mr, radius, || {
                        let full_vis = D2D_RECT_F {
                            left: mr.left,
                            top: mr.top + 3.0,
                            right: mr.right,
                            bottom: mr.bottom,
                        };
                        draw_visualizer(
                            factory,
                            icons,
                            rt,
                            cfg.visualizer_mode,
                            cfg.vis_direction,
                            bars,
                            full_vis,
                            acc,
                            cfg.vis_opacity * 0.44,
                            cfg.vis_sensitivity * cfg.mini_vis_gain,
                        );
                    });
                }

                // 0.5 BackgroundFill Progress Bar (strictly BEHIND cover art, text & buttons!)
                if cfg.show_progress_bar
                    && cfg.progress_bar_style == crate::config::ProgressBarStyle::BackgroundFill
                    && media.duration_secs > 0.5
                    && mw > 80.0
                {
                    let ratio = media.progress_ratio();
                    let fill_w = (mr.right - mr.left) * ratio;
                    if fill_w > 2.0 {
                        let fill_alpha = if cfg.progress_glow { 0.22 } else { 0.14 };
                        with_rounded_clip(factory, rt, mr, radius, || {
                            if let Ok(fl) = rt.CreateSolidColorBrush(
                                &color(acc[0], acc[1], acc[2], fill_alpha),
                                None,
                            ) {
                                rt.FillRectangle(
                                    &D2D_RECT_F {
                                        left: mr.left,
                                        top: mr.top,
                                        right: mr.left + fill_w,
                                        bottom: mr.bottom,
                                    },
                                    &fl,
                                );
                            }
                        });
                    }
                }

                // 1. Rounded Cover Art (with subtle Apple-Music play/pause scale lift!)
                let art_pad = 5.0f32;
                let art_base = (mh - art_pad * 2.0).clamp(22.0, 44.0);
                let art_rect_raw = D2D_RECT_F {
                    left: mr.left + art_pad + 1.0,
                    top: mr.top + (mh - art_base) * 0.5,
                    right: mr.left + art_pad + 1.0 + art_base,
                    bottom: mr.top + (mh + art_base) * 0.5,
                };
                let art_rect = if media.is_playing || !media.has_session {
                    art_rect_raw
                } else {
                    scale_rect_about_center(art_rect_raw, 0.93)
                };
                let is_vinyl = cfg.mini_vinyl;
                let art_rad = if is_vinyl {
                    art_base * 0.5
                } else {
                    (radius - 4.0).clamp(6.0, 12.0)
                };

                if cfg.taskbar_vis_placement == TaskbarVisPlacement::AroundCover
                    && media.is_playing
                {
                    let draw_around = || {
                        draw_visualizer_around_rect(
                            rt,
                            bars,
                            art_rect,
                            art_rad,
                            acc,
                            cfg.vis_opacity.max(0.95),
                            cfg.vis_sensitivity * cfg.mini_vis_gain * 1.45,
                            10.5,
                        );
                    };
                    if cfg.mini_vis_clip_capsule {
                        with_rounded_clip(factory, rt, mr, radius, draw_around);
                    } else {
                        let bleed = cfg.mini_vis_bleed_y.clamp(0.0, 14.0);
                        let clip_r = D2D_RECT_F {
                            left: 0.0,
                            top: mr.top - bleed,
                            right: total_dip_w,
                            bottom: mr.bottom + bleed,
                        };
                        rt.PushAxisAlignedClip(
                            &clip_r,
                            windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        );
                        draw_around();
                        rt.PopAxisAlignedClip();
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
                                1.0,
                            );
                        }
                    }
                    draw_rounded_bitmap(
                        rt,
                        bmp,
                        art_rect,
                        art_rad,
                        if is_vinyl { self.vinyl_angle } else { 0.0 },
                        cf,
                    );
                    if is_vinyl {
                        if let Ok(hole) =
                            rt.CreateSolidColorBrush(&color(0.07, 0.08, 0.10, 0.96), None)
                        {
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F {
                                        x: (art_rect.left + art_rect.right) * 0.5,
                                        y: (art_rect.top + art_rect.bottom) * 0.5,
                                    },
                                    radiusX: 4.0,
                                    radiusY: 4.0,
                                },
                                &hole,
                            );
                        }
                    }
                    if cfg.visualizer_mode != VisualizerMode::Off
                        && cfg.taskbar_vis_placement == TaskbarVisPlacement::InsideCover
                        && media.is_playing
                    {
                        with_rounded_clip(factory, rt, art_rect, art_rad, || {
                            let in_vis = D2D_RECT_F {
                                left: art_rect.left,
                                top: art_rect.bottom - art_base * 0.48,
                                right: art_rect.right,
                                bottom: art_rect.bottom,
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                cfg.visualizer_mode,
                                cfg.vis_direction,
                                bars,
                                in_vis,
                                [1.0, 1.0, 1.0],
                                cfg.vis_opacity * 0.85,
                                cfg.vis_sensitivity * cfg.mini_vis_gain,
                            );
                        });
                    }
                    if cfg.show_border {
                        if let Ok(ab) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.12), None)
                        {
                            rt.DrawRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: art_rect,
                                    radiusX: art_rad,
                                    radiusY: art_rad,
                                },
                                &ab,
                                0.8,
                                None,
                            );
                        }
                    }
                } else if is_vinyl {
                    // Spinning miniature black vinyl disc when no cover art is present
                    let vcx = (art_rect.left + art_rect.right) * 0.5;
                    let vcy = (art_rect.top + art_rect.bottom) * 0.5;
                    let vr = ((art_rect.right - art_rect.left) * 0.5).max(4.0);
                    if let Ok(vb) = rt.CreateSolidColorBrush(&color(0.08, 0.085, 0.10, 1.0), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: vcx, y: vcy },
                                radiusX: vr,
                                radiusY: vr,
                            },
                            &vb,
                        );
                    }
                    if let Ok(gr) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.12), None) {
                        for frac in [0.78f32, 0.58f32] {
                            rt.DrawEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F { x: vcx, y: vcy },
                                    radiusX: vr * frac,
                                    radiusY: vr * frac,
                                },
                                &gr,
                                0.7,
                                None,
                            );
                        }
                    }
                    let rad = self.vinyl_angle.to_radians();
                    if let Ok(sh) = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.28), None) {
                        for k in 0..2 {
                            let a = rad + (k as f32) * std::f32::consts::PI;
                            let p0 = D2D_POINT_2F {
                                x: vcx + a.cos() * (vr * 0.44),
                                y: vcy + a.sin() * (vr * 0.44),
                            };
                            let p1 = D2D_POINT_2F {
                                x: vcx + a.cos() * (vr * 0.88),
                                y: vcy + a.sin() * (vr * 0.88),
                            };
                            rt.DrawLine(p0, p1, &sh, 1.35, None);
                        }
                    }
                    if let Ok(lb) = rt.CreateSolidColorBrush(&color(0.93, 0.91, 0.84, 1.0), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: vcx, y: vcy },
                                radiusX: vr * 0.34,
                                radiusY: vr * 0.34,
                            },
                            &lb,
                        );
                    }
                    if let Ok(hb) = rt.CreateSolidColorBrush(&color(0.06, 0.065, 0.08, 1.0), None) {
                        rt.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: vcx, y: vcy },
                                radiusX: (vr * 0.14).max(1.8),
                                radiusY: (vr * 0.14).max(1.8),
                            },
                            &hb,
                        );
                    }
                } else {
                    let ph_col = if cfg.light_theme {
                        color(0.88, 0.89, 0.91, 1.0)
                    } else {
                        color(0.16, 0.17, 0.19, 1.0)
                    };
                    if let Ok(ph) = rt.CreateSolidColorBrush(&ph_col, None) {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: art_rect,
                                radiusX: art_rad,
                                radiusY: art_rad,
                            },
                            &ph,
                        );
                    }
                    icons.draw_music_note(
                        rt,
                        art_rect,
                        15.0,
                        if cfg.light_theme {
                            color(0.20, 0.22, 0.26, 0.88)
                        } else {
                            color(0.86, 0.89, 0.96, 0.88)
                        },
                    );
                }

                // 2. Right-side Vector Controls (no hover settings button — keeps bar super clean!)
                let mut cursor_x = mr.right - 8.0;
                let btn_sz = 26.0f32;
                let btn_y = mr.top + (mh - btn_sz) * 0.5;

                // Unified VPN button (if user chose Unified instead of Split)
                if cfg.enable_vpn && !is_split {
                    let vr = D2D_RECT_F {
                        left: cursor_x - btn_sz,
                        top: btn_y,
                        right: cursor_x,
                        bottom: btn_y + btn_sz,
                    };
                    zones.vpn = vr;
                    cursor_x -= btn_sz + 4.0;
                    if hover == HitZone::Vpn {
                        if let Ok(hb) =
                            rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.10), None)
                        {
                            rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: vr,
                                    radiusX: 8.0,
                                    radiusY: 8.0,
                                },
                                &hb,
                            );
                        }
                    }
                    icons.draw_shield(
                        factory,
                        rt,
                        vr,
                        15.5,
                        vpn_connected,
                        if vpn_connected {
                            color(0.24, 0.94, 0.56, 1.0)
                        } else {
                            color(0.88, 0.90, 0.95, 0.80)
                        },
                    );
                }

                // Vector Prev / Play-Pause / Next (+ optional Like, including always-visible pinned Like!)
                let rev = self.controls_reveal.value.clamp(0.0, 1.15);
                let show_like = media.bridge_connected
                    && cfg.mini_like_pos != crate::config::MiniLikePos::Off;
                let pin_like = show_like && cfg.hover_controls && cfg.mini_like_always_visible;
                if rev > 0.04 || pin_like {
                    let alpha_rev = if rev > 0.04 { rev.clamp(0.0, 1.0) } else { 0.0 };
                    let hud_fade = (1.0 - self.hud_t.value.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    let like_alpha = (if pin_like { 1.0 } else { alpha_rev }) * hud_fade;
                    let slide = (1.0 - alpha_rev) * 16.0;

                    let (prev_r, play_r, next_r, like_r_opt) = if show_like
                        && cfg.mini_like_pos == crate::config::MiniLikePos::Right
                    {
                        let l_slide = if pin_like { 0.0 } else { slide };
                        let lr = D2D_RECT_F {
                            left: cursor_x - btn_sz + l_slide,
                            top: btn_y,
                            right: cursor_x + l_slide,
                            bottom: btn_y + btn_sz,
                        };
                        let nr = D2D_RECT_F {
                            left: lr.left - btn_sz - 2.0 + slide,
                            top: btn_y,
                            right: lr.left - 2.0 + slide,
                            bottom: btn_y + btn_sz,
                        };
                        let plr = D2D_RECT_F {
                            left: nr.left - btn_sz - 2.0,
                            top: btn_y,
                            right: nr.left - 2.0,
                            bottom: btn_y + btn_sz,
                        };
                        let pr = D2D_RECT_F {
                            left: plr.left - btn_sz - 2.0,
                            top: btn_y,
                            right: plr.left - 2.0,
                            bottom: btn_y + btn_sz,
                        };
                        (pr, plr, nr, Some(lr))
                    } else {
                        let nr = D2D_RECT_F {
                            left: cursor_x - btn_sz + slide,
                            top: btn_y,
                            right: cursor_x + slide,
                            bottom: btn_y + btn_sz,
                        };
                        let plr = D2D_RECT_F {
                            left: nr.left - btn_sz - 2.0,
                            top: btn_y,
                            right: nr.left - 2.0,
                            bottom: btn_y + btn_sz,
                        };
                        let pr = D2D_RECT_F {
                            left: plr.left - btn_sz - 2.0,
                            top: btn_y,
                            right: plr.left - 2.0,
                            bottom: btn_y + btn_sz,
                        };
                        let lr_opt = if show_like {
                            if pin_like {
                                let shift = (btn_sz * 3.0 + 6.0) * alpha_rev;
                                Some(D2D_RECT_F {
                                    left: cursor_x - btn_sz - shift,
                                    top: btn_y,
                                    right: cursor_x - shift,
                                    bottom: btn_y + btn_sz,
                                })
                            } else {
                                Some(D2D_RECT_F {
                                    left: pr.left - btn_sz - 2.0,
                                    top: btn_y,
                                    right: pr.left - 2.0,
                                    bottom: btn_y + btn_sz,
                                })
                            }
                        } else {
                            None
                        };
                        (pr, plr, nr, lr_opt)
                    };

                    if alpha_rev > 0.5 {
                        zones.next = next_r;
                        zones.play_pause = play_r;
                        zones.prev = prev_r;
                    }
                    if like_alpha > 0.5 {
                        if let Some(lr) = like_r_opt {
                            zones.like = lr;
                        }
                    }
                    if pin_like {
                        cursor_x -= (btn_sz + 4.0) + (btn_sz * 3.0 + 6.0) * alpha_rev;
                    } else if show_like {
                        cursor_x -= (btn_sz * 4.0 + 10.0) * alpha_rev;
                    } else {
                        cursor_x -= (btn_sz * 3.0 + 8.0) * alpha_rev;
                    }

                    let hover_plate_col = if cfg.light_theme {
                        color(0.0, 0.0, 0.0, 0.08 * alpha_rev)
                    } else {
                        color(1.0, 1.0, 1.0, 0.11 * alpha_rev)
                    };
                    for (r, z, s_val) in [
                        (prev_r, HitZone::Prev, self.btn_prev_scale.value),
                        (play_r, HitZone::PlayPause, self.btn_play_scale.value),
                        (next_r, HitZone::Next, self.btn_next_scale.value),
                    ] {
                        if hover == z {
                            let sr = scale_rect_about_center(r, s_val);
                            if let Ok(hb) = rt.CreateSolidColorBrush(&hover_plate_col, None) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: sr,
                                        radiusX: 8.0,
                                        radiusY: 8.0,
                                    },
                                    &hb,
                                );
                            }
                        }
                    }
                    if let Some(lr) = like_r_opt {
                        if hover == HitZone::Like {
                            let sr = scale_rect_about_center(lr, self.btn_like_scale.value);
                            if let Ok(hb) = rt.CreateSolidColorBrush(&hover_plate_col, None) {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: sr,
                                        radiusX: 8.0,
                                        radiusY: 8.0,
                                    },
                                    &hb,
                                );
                            }
                        }
                    }

                    let prev_s = scale_rect_about_center(prev_r, self.btn_prev_scale.value);
                    let play_s = scale_rect_about_center(play_r, self.btn_play_scale.value);
                    let next_s = scale_rect_about_center(next_r, self.btn_next_scale.value);

                    let fg_i = if cfg.light_theme { 0.10 } else { 1.0 };
                    icons.draw_skip(
                        factory,
                        rt,
                        prev_s,
                        14.5 * self.btn_prev_scale.value,
                        false,
                        color(
                            fg_i,
                            fg_i,
                            fg_i,
                            (if hover == HitZone::Prev { 1.0 } else { 0.90 }) * alpha_rev,
                        ),
                    );
                    let play_col = color(fg_i, fg_i, fg_i, 0.98 * alpha_rev);
                    icons.draw_play_pause_morph(
                        factory,
                        rt,
                        play_s,
                        15.5 * self.btn_play_scale.value,
                        self.play_morph,
                        play_col,
                    );
                    icons.draw_skip(
                        factory,
                        rt,
                        next_s,
                        14.5 * self.btn_next_scale.value,
                        true,
                        color(
                            fg_i,
                            fg_i,
                            fg_i,
                            (if hover == HitZone::Next { 1.0 } else { 0.90 }) * alpha_rev,
                        ),
                    );
                    if let Some(lr) = like_r_opt {
                        let lcx = (lr.left + lr.right) * 0.5;
                        let lcy = (lr.top + lr.bottom) * 0.5;
                        if self.like_burst > 0.01 {
                            let p = 1.0 - self.like_burst;
                            let glow_r = 7.0 + p * 10.0;
                            if let Ok(gb) = rt.CreateSolidColorBrush(
                                &color(0.98, 0.28, 0.42, 0.34 * self.like_burst * alpha_rev),
                                None,
                            ) {
                                rt.FillEllipse(
                                    &D2D1_ELLIPSE {
                                        point: D2D_POINT_2F { x: lcx, y: lcy },
                                        radiusX: glow_r,
                                        radiusY: glow_r,
                                    },
                                    &gb,
                                );
                            }
                            if let Ok(sb) = rt.CreateSolidColorBrush(
                                &color(1.0, 0.44, 0.56, 0.92 * self.like_burst * alpha_rev),
                                None,
                            ) {
                                let dist = 6.0 + p * 10.5;
                                let dot_r = 1.8 * self.like_burst;
                                for i in 0..6 {
                                    let ang =
                                        (i as f32) * (std::f32::consts::TAU / 6.0) + 0.3;
                                    rt.FillEllipse(
                                        &D2D1_ELLIPSE {
                                            point: D2D_POINT_2F {
                                                x: lcx + ang.cos() * dist,
                                                y: lcy + ang.sin() * dist,
                                            },
                                            radiusX: dot_r,
                                            radiusY: dot_r,
                                        },
                                        &sb,
                                    );
                                }
                            }
                        }
                        let like_s = scale_rect_about_center(lr, self.btn_like_scale.value);
                        let lt = self.like_t.clamp(0.0, 1.0);
                        let lc = color(
                            lerp(fg_i, 0.98, lt),
                            lerp(fg_i, 0.28, lt),
                            lerp(fg_i, 0.40, lt),
                            lerp(if hover == HitZone::Like { 1.0 } else { 0.88 }, 0.98, lt) * like_alpha,
                        );
                        icons.draw_heart(
                            factory,
                            rt,
                            like_s,
                            15.0 * self.btn_like_scale.value,
                            media.liked,
                            lc,
                        );
                    }
                }

                // 3. Inline / Behind-Text Live Visualizer
                let text_left = art_rect_raw.right + 10.0;
                let mut text_right = (cursor_x - 4.0).max(text_left + 16.0);

                if cfg.visualizer_mode != VisualizerMode::Off && media.is_playing {
                    match cfg.taskbar_vis_placement {
                        TaskbarVisPlacement::InlineRight => {
                            let vis_w = 34.0f32;
                            if text_right - text_left > 92.0 {
                                let vis_area = D2D_RECT_F {
                                    left: text_right - vis_w,
                                    top: mr.top + (mh - 16.0) * 0.5,
                                    right: text_right,
                                    bottom: mr.top + (mh + 16.0) * 0.5,
                                };
                                draw_visualizer(
                                    factory,
                                    icons,
                                    rt,
                                    cfg.visualizer_mode,
                                    cfg.vis_direction,
                                    bars,
                                    vis_area,
                                    acc,
                                    cfg.vis_opacity,
                                    cfg.vis_sensitivity * cfg.mini_vis_gain,
                                );
                                text_right -= vis_w + 8.0;
                            }
                        }
                        TaskbarVisPlacement::BehindText => {
                            let vis_area = D2D_RECT_F {
                                left: text_left,
                                top: mr.top + 5.0,
                                right: text_right,
                                bottom: mr.bottom - 3.0,
                            };
                            draw_visualizer(
                                factory,
                                icons,
                                rt,
                                cfg.visualizer_mode,
                                cfg.vis_direction,
                                bars,
                                vis_area,
                                acc,
                                cfg.vis_opacity * 0.45,
                                cfg.vis_sensitivity * cfg.mini_vis_gain,
                            );
                        }
                        _ => {}
                    }
                }

                zones.cover_art = art_rect_raw;
                zones.open_player = D2D_RECT_F {
                    left: mr.left,
                    top: mr.top,
                    right: (text_right + 4.0).min(mr.right),
                    bottom: mr.bottom,
                };

                // 4. Title (with Smooth Marquee Clip!) & Artist (with macOS Track-Change Glide!)
                let title_str = if media.has_session && !media.title.is_empty() {
                    media.title.as_str()
                } else {
                    "Usagi Island"
                };
                let artist_str = if media.has_session && !media.artist.is_empty() {
                    media.artist.as_str()
                } else if media.has_session {
                    tr("На паузе", "Paused")
                } else {
                    tr("Ожидание медиа", "Waiting for media")
                };

                let avail_w = (text_right - text_left).max(10.0);
                let measured_w = self.surface.measure_text_width(title_str, &self.title_fmt);
                let overflow = (measured_w - avail_w).max(0.0);
                self.marquee.step(dt, overflow, cfg.marquee_titles);

                let slide_y = self.track_slide.value;
                let hud_alpha = self.hud_t.value.clamp(0.0, 1.0);
                let text_alpha =
                    (1.0 - (slide_y.abs() / 10.0)).clamp(0.25, 1.0) * (1.0 - hud_alpha);

                let title_clip = D2D_RECT_F {
                    left: text_left,
                    top: mr.top + 4.0,
                    right: text_right,
                    bottom: mr.top + mh * 0.54,
                };
                rt.PushAxisAlignedClip(&title_clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                let title_col = if cfg.light_theme {
                    color(0.08, 0.08, 0.10, text_alpha)
                } else {
                    color(0.98, 0.99, 1.0, text_alpha)
                };
                if let Ok(tb) = rt.CreateSolidColorBrush(&title_col, None)
                {
                    let tw: Vec<u16> = title_str.encode_utf16().collect();
                    let draw_rc = D2D_RECT_F {
                        left: text_left - self.marquee.offset,
                        top: title_clip.top + slide_y,
                        right: text_left - self.marquee.offset + measured_w.max(avail_w) + 8.0,
                        bottom: title_clip.bottom + slide_y,
                    };
                    rt.DrawText(
                        &tw,
                        &self.title_fmt,
                        &draw_rc,
                        &tb,
                        Default::default(),
                        Default::default(),
                    );
                }
                rt.PopAxisAlignedClip();

                let artist_col = if cfg.light_theme {
                    color(0.32, 0.34, 0.38, 0.88 * text_alpha)
                } else {
                    color(0.70, 0.73, 0.80, 0.84 * text_alpha)
                };
                if let Ok(ab) = rt.CreateSolidColorBrush(&artist_col, None)
                {
                    let aw: Vec<u16> = artist_str.encode_utf16().collect();
                    let ar = D2D_RECT_F {
                        left: text_left,
                        top: mr.top + mh * 0.49 + slide_y * 0.7,
                        right: text_right,
                        bottom: mr.bottom - 4.0 + slide_y * 0.7,
                    };
                    rt.DrawText(
                        &aw,
                        &self.artist_fmt,
                        &ar,
                        &ab,
                        Default::default(),
                        Default::default(),
                    );
                }

                // 5. macOS Dynamic Island Live HUD Overlay (Hotkey / Volume / Like / Shuffle / Repeat)
                if hud_alpha > 0.02 {
                    if let Some(ref hk) = self.hud_kind {
                        let hud_slide = (1.0 - hud_alpha) * 7.0;
                        let hud_cy = mr.top + mh * 0.5 + hud_slide;
                        let hud_l = text_left;
                        let hud_r = (text_right + 4.0).min(mr.right - 10.0);
                        let fg_h = if cfg.light_theme { 0.10 } else { 1.0 };
                        let icon_r = D2D_RECT_F {
                            left: hud_l,
                            top: hud_cy - 10.0,
                            right: hud_l + 20.0,
                            bottom: hud_cy + 10.0,
                        };
                        match *hk {
                            HudKind::Volume(v) => {
                                let muted = v <= 0.005;
                                let ic = if muted {
                                    color(0.96, 0.34, 0.40, hud_alpha)
                                } else {
                                    color(fg_h, fg_h, fg_h, 0.96 * hud_alpha)
                                };
                                icons.draw_speaker(factory, rt, icon_r, 15.0, ic);

                                let pct_w = 34.0f32;
                                let bar_l = icon_r.right + 6.0;
                                let bar_r = (hud_r - pct_w - 6.0).max(bar_l + 24.0);
                                let bar_h = 5.0f32;
                                let track_c = if cfg.light_theme {
                                    color(0.0, 0.0, 0.0, 0.14 * hud_alpha)
                                } else {
                                    color(1.0, 1.0, 1.0, 0.16 * hud_alpha)
                                };
                                if let Ok(tr_b) = rt.CreateSolidColorBrush(&track_c, None) {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: bar_l,
                                                top: hud_cy - bar_h * 0.5,
                                                right: bar_r,
                                                bottom: hud_cy + bar_h * 0.5,
                                            },
                                            radiusX: bar_h * 0.5,
                                            radiusY: bar_h * 0.5,
                                        },
                                        &tr_b,
                                    );
                                }
                                let fill_v = self.hud_vol_bar.value.clamp(0.0, 1.0);
                                let fw = (bar_r - bar_l) * fill_v;
                                if fw > 1.0 {
                                    if let Ok(fl_b) = rt.CreateSolidColorBrush(
                                        &color(acc[0], acc[1], acc[2], 0.96 * hud_alpha),
                                        None,
                                    ) {
                                        rt.FillRoundedRectangle(
                                            &D2D1_ROUNDED_RECT {
                                                rect: D2D_RECT_F {
                                                    left: bar_l,
                                                    top: hud_cy - bar_h * 0.5,
                                                    right: bar_l + fw,
                                                    bottom: hud_cy + bar_h * 0.5,
                                                },
                                                radiusX: bar_h * 0.5,
                                                radiusY: bar_h * 0.5,
                                            },
                                            &fl_b,
                                        );
                                    }
                                }
                                let pct_txt = if muted {
                                    tr("Выкл", "Mute").to_string()
                                } else {
                                    format!("{}%", (v * 100.0).round() as i32)
                                };
                                let pw: Vec<u16> = pct_txt.encode_utf16().collect();
                                if let Ok(pb) = rt.CreateSolidColorBrush(
                                    &color(fg_h, fg_h, fg_h, 0.94 * hud_alpha),
                                    None,
                                ) {
                                    rt.DrawText(
                                        &pw,
                                        &self.title_fmt,
                                        &D2D_RECT_F {
                                            left: bar_r + 6.0,
                                            top: hud_cy - 8.5,
                                            right: hud_r + 4.0,
                                            bottom: hud_cy + 9.5,
                                        },
                                        &pb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                            }
                            HudKind::Like(liked) => {
                                let lcx = (icon_r.left + icon_r.right) * 0.5;
                                if liked && self.hud_burst > 0.01 {
                                    let p = 1.0 - self.hud_burst;
                                    if let Ok(gb) = rt.CreateSolidColorBrush(
                                        &color(0.98, 0.28, 0.42, 0.32 * self.hud_burst * hud_alpha),
                                        None,
                                    ) {
                                        rt.FillEllipse(
                                            &D2D1_ELLIPSE {
                                                point: D2D_POINT_2F { x: lcx, y: hud_cy },
                                                radiusX: 7.0 + p * 9.0,
                                                radiusY: 7.0 + p * 9.0,
                                            },
                                            &gb,
                                        );
                                    }
                                    if let Ok(sb) = rt.CreateSolidColorBrush(
                                        &color(1.0, 0.44, 0.56, 0.92 * self.hud_burst * hud_alpha),
                                        None,
                                    ) {
                                        let dist = 6.0 + p * 9.5;
                                        let dr = 1.7 * self.hud_burst;
                                        for i in 0..6 {
                                            let ang =
                                                (i as f32) * (std::f32::consts::TAU / 6.0) + 0.25;
                                            rt.FillEllipse(
                                                &D2D1_ELLIPSE {
                                                    point: D2D_POINT_2F {
                                                        x: lcx + ang.cos() * dist,
                                                        y: hud_cy + ang.sin() * dist,
                                                    },
                                                    radiusX: dr,
                                                    radiusY: dr,
                                                },
                                                &sb,
                                            );
                                        }
                                    }
                                }
                                let hc = if liked {
                                    color(0.98, 0.28, 0.40, hud_alpha)
                                } else {
                                    color(fg_h, fg_h, fg_h, 0.85 * hud_alpha)
                                };
                                let hsz = 15.0 + if liked { self.hud_burst * 3.0 } else { 0.0 };
                                icons.draw_heart(factory, rt, icon_r, hsz, liked, hc);
                                let lbl = if liked {
                                    tr("В избранном", "Liked")
                                } else {
                                    tr("Убрано", "Unliked")
                                };
                                let lw: Vec<u16> = lbl.encode_utf16().collect();
                                if let Ok(tb) = rt.CreateSolidColorBrush(
                                    &color(fg_h, fg_h, fg_h, 0.96 * hud_alpha),
                                    None,
                                ) {
                                    rt.DrawText(
                                        &lw,
                                        &self.title_fmt,
                                        &D2D_RECT_F {
                                            left: icon_r.right + 6.0,
                                            top: hud_cy - 8.5,
                                            right: hud_r,
                                            bottom: hud_cy + 9.5,
                                        },
                                        &tb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                            }
                            HudKind::Shuffle(on) => {
                                let sc = if on {
                                    color(acc[0], acc[1], acc[2], hud_alpha)
                                } else {
                                    color(fg_h, fg_h, fg_h, 0.78 * hud_alpha)
                                };
                                icons.draw_shuffle(factory, rt, icon_r, 15.0, sc);
                                let lbl = if on {
                                    tr("Перемешивание: Вкл", "Shuffle: On")
                                } else {
                                    tr("Перемешивание: Выкл", "Shuffle: Off")
                                };
                                let lw: Vec<u16> = lbl.encode_utf16().collect();
                                if let Ok(tb) = rt.CreateSolidColorBrush(
                                    &color(fg_h, fg_h, fg_h, 0.96 * hud_alpha),
                                    None,
                                ) {
                                    rt.DrawText(
                                        &lw,
                                        &self.title_fmt,
                                        &D2D_RECT_F {
                                            left: icon_r.right + 6.0,
                                            top: hud_cy - 8.5,
                                            right: hud_r,
                                            bottom: hud_cy + 9.5,
                                        },
                                        &tb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                            }
                            HudKind::Repeat(mode) => {
                                let rc = if mode > 0 {
                                    color(acc[0], acc[1], acc[2], hud_alpha)
                                } else {
                                    color(fg_h, fg_h, fg_h, 0.78 * hud_alpha)
                                };
                                icons.draw_repeat(factory, rt, icon_r, 15.0, rc);
                                let lbl = match mode {
                                    1 => tr("Повтор: Плейлист", "Repeat: All"),
                                    2 => tr("Повтор: Трек", "Repeat: Track"),
                                    _ => tr("Повтор: Выкл", "Repeat: Off"),
                                };
                                let lw: Vec<u16> = lbl.encode_utf16().collect();
                                if let Ok(tb) = rt.CreateSolidColorBrush(
                                    &color(fg_h, fg_h, fg_h, 0.96 * hud_alpha),
                                    None,
                                ) {
                                    rt.DrawText(
                                        &lw,
                                        &self.title_fmt,
                                        &D2D_RECT_F {
                                            left: icon_r.right + 6.0,
                                            top: hud_cy - 8.5,
                                            right: hud_r,
                                            bottom: hud_cy + 9.5,
                                        },
                                        &tb,
                                        Default::default(),
                                        Default::default(),
                                    );
                                }
                            }
                        }
                    }
                }

                // 5. Optional Sleek Progress Bar (BottomLine, TopLine, BackgroundFill, Off)
                let pb_style = if !cfg.show_progress_bar {
                    crate::config::ProgressBarStyle::Off
                } else {
                    cfg.progress_bar_style
                };
                if pb_style != crate::config::ProgressBarStyle::Off
                    && media.duration_secs > 0.5
                    && mw > 80.0
                {
                    let ratio = media.progress_ratio();
                    match pb_style {
                        crate::config::ProgressBarStyle::BottomLine
                        | crate::config::ProgressBarStyle::TopLine => {
                            let inset = radius.max(10.0);
                            let bl = mr.left + inset;
                            let br = (mr.right - inset).max(bl + 10.0);
                            let by = if pb_style == crate::config::ProgressBarStyle::TopLine {
                                mr.top + 0.6
                            } else {
                                mr.bottom - 2.2
                            };
                            if let Ok(trk) =
                                rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.08), None)
                            {
                                rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F {
                                            left: bl,
                                            top: by,
                                            right: br,
                                            bottom: by + 1.8,
                                        },
                                        radiusX: 1.0,
                                        radiusY: 1.0,
                                    },
                                    &trk,
                                );
                            }
                            let fr = bl + (br - bl) * ratio;
                            if fr > bl + 1.0 {
                                if cfg.progress_glow {
                                    if let Ok(gb) = rt.CreateSolidColorBrush(
                                        &color(acc[0], acc[1], acc[2], 0.32),
                                        None,
                                    ) {
                                        rt.FillRoundedRectangle(
                                            &D2D1_ROUNDED_RECT {
                                                rect: D2D_RECT_F {
                                                    left: bl - 1.0,
                                                    top: by - 2.0,
                                                    right: fr + 1.0,
                                                    bottom: by + 3.8,
                                                },
                                                radiusX: 3.0,
                                                radiusY: 3.0,
                                            },
                                            &gb,
                                        );
                                    }
                                }
                                if let Ok(fl) = rt.CreateSolidColorBrush(
                                    &color(acc[0], acc[1], acc[2], 0.95),
                                    None,
                                ) {
                                    rt.FillRoundedRectangle(
                                        &D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: bl,
                                                top: by,
                                                right: fr,
                                                bottom: by + 1.8,
                                            },
                                            radiusX: 1.0,
                                            radiusY: 1.0,
                                        },
                                        &fl,
                                    );
                                }
                            }
                        }
                        crate::config::ProgressBarStyle::BackgroundFill
                        | crate::config::ProgressBarStyle::Off => {}
                    }
                }
            }
        }

        if monitor_clipped {
            unsafe {
                self.surface.rt.PopAxisAlignedClip();
            }
        }
        self.zones = zones;
        self.surface.end_and_present(hwnd);
    }
}
