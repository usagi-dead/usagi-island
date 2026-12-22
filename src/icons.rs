use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, ID2D1Factory, ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE,
    D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};

/// Pure vector icon renderer using Direct2D `ID2D1PathGeometry` & round-capped strokes.
/// Zero reliance on icon fonts — crisp at every DPI and scale, matching the Windhawk vector aesthetic.
pub struct VectorIcons {
    round_stroke: ID2D1StrokeStyle,
}

impl VectorIcons {
    pub fn new(factory: &ID2D1Factory) -> windows::core::Result<Self> {
        unsafe {
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 2.0,
                ..Default::default()
            };
            let round_stroke = factory.CreateStrokeStyle(&props, None)?;
            Ok(Self { round_stroke })
        }
    }

    pub fn stroke_style(&self) -> &ID2D1StrokeStyle {
        &self.round_stroke
    }

    /// Maps normalized 24x24 coordinates into `bounds` centered square of size `icon_size`.
    #[inline]
    fn map(bounds: D2D_RECT_F, icon_size: f32, nx: f32, ny: f32) -> D2D_POINT_2F {
        let cx = (bounds.left + bounds.right) * 0.5;
        let cy = (bounds.top + bounds.bottom) * 0.5;
        let ox = cx - icon_size * 0.5;
        let oy = cy - icon_size * 0.5;
        let s = icon_size / 24.0;
        D2D_POINT_2F {
            x: ox + nx * s,
            y: oy + ny * s,
        }
    }

    /// Crisp vector Heart icon (hollow outline or filled when liked)
    pub unsafe fn draw_heart(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        filled: bool,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let Ok(path) = factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else { return };

        let bottom = Self::map(bounds, size, 12.0, 19.6);
        let left_mid = Self::map(bounds, size, 3.4, 10.4);
        let top_mid = Self::map(bounds, size, 12.0, 6.2);
        let right_mid = Self::map(bounds, size, 20.6, 10.4);

        sink.BeginFigure(bottom, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 5.2, 15.2),
            point2: Self::map(bounds, size, 3.0, 12.8),
            point3: left_mid,
        });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 3.4, 5.2),
            point2: Self::map(bounds, size, 9.2, 3.4),
            point3: top_mid,
        });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 14.8, 3.4),
            point2: Self::map(bounds, size, 20.6, 5.2),
            point3: right_mid,
        });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 21.0, 12.8),
            point2: Self::map(bounds, size, 18.8, 15.2),
            point3: bottom,
        });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();

        if filled {
            rt.FillGeometry(&path, &brush, None);
        }
        rt.DrawGeometry(
            &path,
            &brush,
            ((size / 24.0) * 2.25).max(1.55),
            &self.round_stroke,
        );
    }

    /// Crisp bold filled Play triangle matching Windhawk Screenshot 2
    pub unsafe fn draw_play(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let Ok(path) = factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else { return };

        let p0 = Self::map(bounds, size, 6.8, 3.8);
        let p1 = Self::map(bounds, size, 20.4, 12.0);
        let p2 = Self::map(bounds, size, 6.8, 20.2);

        sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(p1);
        sink.AddLine(p2);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();

        rt.FillGeometry(&path, &brush, None);
        rt.DrawGeometry(&path, &brush, (size / 24.0) * 1.4, &self.round_stroke);
    }

    /// Crisp bold solid two-bar Pause icon matching Windhawk Screenshot 2
    pub unsafe fn draw_pause(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let p_tl1 = Self::map(bounds, size, 5.8, 4.2);
        let p_br1 = Self::map(bounds, size, 10.2, 19.8);
        let p_tl2 = Self::map(bounds, size, 13.8, 4.2);
        let p_br2 = Self::map(bounds, size, 18.2, 19.8);
        let rx = 1.4 * s;

        for (tl, br) in [(p_tl1, p_br1), (p_tl2, p_br2)] {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: tl.x,
                        top: tl.y,
                        right: br.x,
                        bottom: br.y,
                    },
                    radiusX: rx,
                    radiusY: rx,
                },
                &brush,
            );
        }
    }

    /// Smoothly morphs between Play (morph_t = 0.0) and Pause (morph_t = 1.0)
    /// using a single continuous rounded-join geometry so corners stay identically
    /// soft and seamless from start to finish (zero snap at t = 0 or t = 1!).
    pub unsafe fn draw_play_pause_morph(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        morph_t: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let t = morph_t.clamp(0.0, 1.0);
        // Smoothstep easing for silky organic morph
        let e = t * t * (3.0 - 2.0 * t);
        let mix = |a: f32, b: f32| a + (b - a) * e;

        // Inset coordinates so a constant 2.4px round-join stroke produces soft
        // Apple-style rounded corners on BOTH Play (t=0) and Pause (t=1) with zero pop!
        // Left half: left trapezoid of Play -> left Pause bar
        let l_pts = [
            Self::map(bounds, size, mix(7.6, 7.0), mix(5.0, 5.4)),
            Self::map(bounds, size, mix(13.6, 9.0), mix(8.5, 5.4)),
            Self::map(bounds, size, mix(13.6, 9.0), mix(15.5, 18.6)),
            Self::map(bounds, size, mix(7.6, 7.0), mix(19.0, 18.6)),
        ];
        // Right half: right tip of Play -> right Pause bar
        let r_pts = [
            Self::map(bounds, size, mix(13.4, 15.0), mix(8.4, 5.4)),
            Self::map(bounds, size, mix(19.2, 17.0), mix(12.0, 5.4)),
            Self::map(bounds, size, mix(19.2, 17.0), mix(12.0, 18.6)),
            Self::map(bounds, size, mix(13.4, 15.0), mix(15.6, 18.6)),
        ];

        let stroke_w = (size / 24.0) * 2.4;
        for quad in [l_pts, r_pts] {
            if let Ok(path) = factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(quad[0], D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(quad[1]);
                    sink.AddLine(quad[2]);
                    sink.AddLine(quad[3]);
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    if sink.Close().is_ok() {
                        rt.FillGeometry(&path, &brush, None);
                        rt.DrawGeometry(&path, &brush, stroke_w, &self.round_stroke);
                    }
                }
            }
        }
    }

    /// Crisp bold Previous (`|◀`) or Next (`▶|`) icon matching Windhawk Screenshot 2
    pub unsafe fn draw_skip(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        is_next: bool,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;

        let (bx0, bx1) = if is_next { (17.2, 20.2) } else { (3.8, 6.8) };
        let b_tl = Self::map(bounds, size, bx0, 4.5);
        let b_br = Self::map(bounds, size, bx1, 19.5);
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: b_tl.x,
                    top: b_tl.y,
                    right: b_br.x,
                    bottom: b_br.y,
                },
                radiusX: 1.1 * s,
                radiusY: 1.1 * s,
            },
            &brush,
        );

        let Ok(path) = factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else { return };
        let (t0, t1, t2) = if is_next {
            (
                Self::map(bounds, size, 4.4, 4.8),
                Self::map(bounds, size, 16.2, 12.0),
                Self::map(bounds, size, 4.4, 19.2),
            )
        } else {
            (
                Self::map(bounds, size, 19.6, 4.8),
                Self::map(bounds, size, 7.8, 12.0),
                Self::map(bounds, size, 19.6, 19.2),
            )
        };
        sink.BeginFigure(t0, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(t1);
        sink.AddLine(t2);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();

        rt.FillGeometry(&path, &brush, None);
        rt.DrawGeometry(&path, &brush, 1.1 * s, &self.round_stroke);
    }

    /// Crisp Sliders Settings icon (two horizontal lines with circular knobs, exactly like Windhawk Screenshot 1!)
    pub unsafe fn draw_sliders(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.85 * s).max(1.2);

        // Top slider track (split around knob at x=15.5)
        rt.DrawLine(
            Self::map(bounds, size, 4.0, 8.0),
            Self::map(bounds, size, 13.0, 8.0),
            &brush,
            sw,
            &self.round_stroke,
        );
        rt.DrawLine(
            Self::map(bounds, size, 18.0, 8.0),
            Self::map(bounds, size, 20.0, 8.0),
            &brush,
            sw,
            &self.round_stroke,
        );
        let k1 = Self::map(bounds, size, 15.5, 8.0);
        rt.DrawEllipse(
            &D2D1_ELLIPSE {
                point: k1,
                radiusX: 2.3 * s,
                radiusY: 2.3 * s,
            },
            &brush,
            sw,
            &self.round_stroke,
        );

        // Bottom slider track (split around knob at x=8.5)
        rt.DrawLine(
            Self::map(bounds, size, 4.0, 16.0),
            Self::map(bounds, size, 6.0, 16.0),
            &brush,
            sw,
            &self.round_stroke,
        );
        rt.DrawLine(
            Self::map(bounds, size, 11.0, 16.0),
            Self::map(bounds, size, 20.0, 16.0),
            &brush,
            sw,
            &self.round_stroke,
        );
        let k2 = Self::map(bounds, size, 8.5, 16.0);
        rt.DrawEllipse(
            &D2D1_ELLIPSE {
                point: k2,
                radiusX: 2.3 * s,
                radiusY: 2.3 * s,
            },
            &brush,
            sw,
            &self.round_stroke,
        );
    }

    /// Vector Shield icon for WireGuard VPN (smooth Bezier shield + optional inner check when connected)
    pub unsafe fn draw_shield(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        connected: bool,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.85 * s).max(1.25);

        let Ok(path) = factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else { return };

        let top = Self::map(bounds, size, 12.0, 3.0);
        let r_top = Self::map(bounds, size, 19.2, 5.8);
        let r_mid = Self::map(bounds, size, 19.2, 11.4);
        let bot = Self::map(bounds, size, 12.0, 21.0);
        let l_mid = Self::map(bounds, size, 4.8, 11.4);
        let l_top = Self::map(bounds, size, 4.8, 5.8);

        sink.BeginFigure(top, D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLine(r_top);
        sink.AddLine(r_mid);
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 19.2, 16.2),
            point2: Self::map(bounds, size, 16.0, 19.6),
            point3: bot,
        });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: Self::map(bounds, size, 8.0, 19.6),
            point2: Self::map(bounds, size, 4.8, 16.2),
            point3: l_mid,
        });
        sink.AddLine(l_top);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();

        rt.DrawGeometry(&path, &brush, sw, &self.round_stroke);

        if connected {
            // Crisp inner checkmark
            let c0 = Self::map(bounds, size, 9.0, 12.2);
            let c1 = Self::map(bounds, size, 11.2, 14.5);
            let c2 = Self::map(bounds, size, 15.4, 9.8);
            rt.DrawLine(c0, c1, &brush, sw * 0.95, &self.round_stroke);
            rt.DrawLine(c1, c2, &brush, sw * 0.95, &self.round_stroke);
        }
    }

    /// Minimalist vector speaker icon (with subtle sound waves) for the volume slider
    pub unsafe fn draw_speaker(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.6 * s).max(1.1);

        if let Ok(path) = factory.CreatePathGeometry() {
            if let Ok(sink) = path.Open() {
                sink.BeginFigure(Self::map(bounds, size, 4.0, 9.5), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(Self::map(bounds, size, 8.2, 9.5));
                sink.AddLine(Self::map(bounds, size, 12.8, 5.5));
                sink.AddLine(Self::map(bounds, size, 12.8, 18.5));
                sink.AddLine(Self::map(bounds, size, 8.2, 14.5));
                sink.AddLine(Self::map(bounds, size, 4.0, 14.5));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = sink.Close();
                rt.DrawGeometry(&path, &brush, sw, &self.round_stroke);
            }
        }
        // Two gentle sound waves
        for (ox, dy) in [(16.0, 3.0), (19.0, 5.5)] {
            if let Ok(path) = factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(
                        Self::map(bounds, size, ox, 12.0 - dy),
                        D2D1_FIGURE_BEGIN_HOLLOW,
                    );
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: Self::map(bounds, size, ox + 1.8, 12.0 - dy * 0.4),
                        point2: Self::map(bounds, size, ox + 1.8, 12.0 + dy * 0.4),
                        point3: Self::map(bounds, size, ox, 12.0 + dy),
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&path, &brush, sw * 0.9, &self.round_stroke);
                }
            }
        }
    }

    /// Crisp vector source icon (SoundCloud cloud / generic music note) for the source switcher pill
    pub unsafe fn draw_source_icon(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        source_name: &str,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        if source_name.eq_ignore_ascii_case("SoundCloud") {
            // Iconic SoundCloud cloud silhouette (bars on left + rounded cloud on right)
            for (x, h) in [(3.5, 4.5), (6.0, 7.5), (8.5, 9.5)] {
                let p0 = Self::map(bounds, size, x, 16.5 - h);
                let p1 = Self::map(bounds, size, x, 16.5);
                rt.DrawLine(p0, p1, &brush, (1.5 * s).max(1.1), &self.round_stroke);
            }
            // Right cloud body
            let c_rc = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: Self::map(bounds, size, 10.5, 10.5).x,
                    top: Self::map(bounds, size, 10.5, 10.5).y,
                    right: Self::map(bounds, size, 21.5, 17.0).x,
                    bottom: Self::map(bounds, size, 21.5, 17.0).y,
                },
                radiusX: 3.2 * s,
                radiusY: 3.2 * s,
            };
            rt.FillRoundedRectangle(&c_rc, &brush);
            rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Self::map(bounds, size, 14.5, 11.2),
                    radiusX: 4.0 * s,
                    radiusY: 4.0 * s,
                },
                &brush,
            );
        } else {
            self.draw_music_note(rt, bounds, size * 0.85, col);
        }
    }

    /// Vector Expand / Shrink Fullscreen arrows
    pub unsafe fn draw_fullscreen_toggle(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        is_fullscreen: bool,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.8 * s).max(1.2);

        if !is_fullscreen {
            // Top-right & bottom-left outward corners
            let tr = Self::map(bounds, size, 19.0, 5.0);
            rt.DrawLine(
                Self::map(bounds, size, 14.0, 5.0),
                tr,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 19.0, 10.0),
                tr,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 13.5, 10.5),
                tr,
                &brush,
                sw,
                &self.round_stroke,
            );

            let bl = Self::map(bounds, size, 5.0, 19.0);
            rt.DrawLine(
                Self::map(bounds, size, 10.0, 19.0),
                bl,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 5.0, 14.0),
                bl,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 10.5, 13.5),
                bl,
                &brush,
                sw,
                &self.round_stroke,
            );
        } else {
            // Inward corners
            let tr_in = Self::map(bounds, size, 14.0, 10.0);
            rt.DrawLine(
                Self::map(bounds, size, 19.0, 10.0),
                tr_in,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 14.0, 5.0),
                tr_in,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 19.5, 4.5),
                tr_in,
                &brush,
                sw,
                &self.round_stroke,
            );

            let bl_in = Self::map(bounds, size, 10.0, 14.0);
            rt.DrawLine(
                Self::map(bounds, size, 5.0, 14.0),
                bl_in,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 10.0, 19.0),
                bl_in,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 4.5, 19.5),
                bl_in,
                &brush,
                sw,
                &self.round_stroke,
            );
        }
    }

    /// Crisp Close (`✕`) icon
    pub unsafe fn draw_close(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let sw = ((size / 24.0) * 1.9).max(1.3);
        rt.DrawLine(
            Self::map(bounds, size, 6.5, 6.5),
            Self::map(bounds, size, 17.5, 17.5),
            &brush,
            sw,
            &self.round_stroke,
        );
        rt.DrawLine(
            Self::map(bounds, size, 17.5, 6.5),
            Self::map(bounds, size, 6.5, 17.5),
            &brush,
            sw,
            &self.round_stroke,
        );
    }

    /// Vector Music Note icon (placeholder when no album cover)
    pub unsafe fn draw_music_note(
        &self,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.55 * s).max(1.15);
        let beam_h = (3.1 * s).max(2.2);
        let rx = 2.65 * s;
        let ry = 2.05 * s;

        // Centers of the two note heads
        let c1 = Self::map(bounds, size, 7.2, 18.0);
        let c2 = Self::map(bounds, size, 16.4, 16.1);

        // Stems flush onto the right edge of each oval head
        let stem_x1 = c1.x + rx - sw;
        let stem_x2 = c2.x + rx - sw;
        let top_y1 = Self::map(bounds, size, 0.0, 6.2).y;
        let top_y2 = Self::map(bounds, size, 0.0, 4.2).y;

        // Crisp vertical stems (no bulbous round caps!)
        rt.FillRectangle(
            &D2D_RECT_F {
                left: stem_x1,
                top: top_y1,
                right: stem_x1 + sw,
                bottom: c1.y,
            },
            &brush,
        );
        rt.FillRectangle(
            &D2D_RECT_F {
                left: stem_x2,
                top: top_y2,
                right: stem_x2 + sw,
                bottom: c2.y,
            },
            &brush,
        );

        // Clean filled angled parallelogram for the top beam (exact match to classic vinyl note!)
        if let Ok(factory) = rt.GetFactory() {
            if let Ok(geo) = factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    sink.BeginFigure(
                        D2D_POINT_2F { x: stem_x1, y: top_y1 },
                        D2D1_FIGURE_BEGIN_FILLED,
                    );
                    sink.AddLine(D2D_POINT_2F { x: stem_x2 + sw, y: top_y2 });
                    sink.AddLine(D2D_POINT_2F { x: stem_x2 + sw, y: top_y2 + beam_h });
                    sink.AddLine(D2D_POINT_2F { x: stem_x1, y: top_y1 + beam_h });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    if sink.Close().is_ok() {
                        rt.FillGeometry(&geo, &brush, None);
                    }
                }
            }
        }

        // Clean oval note heads
        rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: c1,
                radiusX: rx,
                radiusY: ry,
            },
            &brush,
        );
        rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: c2,
                radiusX: rx,
                radiusY: ry,
            },
            &brush,
        );
    }

    /// Crisp Repeat loop icon (`🔁`) matching Windhawk Screenshot 1
    pub unsafe fn draw_repeat(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.75 * s).max(1.2);

        if let Ok(path) = factory.CreatePathGeometry() {
            if let Ok(sink) = path.Open() {
                // Top arc: left-up -> right -> arrow
                sink.BeginFigure(
                    Self::map(bounds, size, 5.0, 11.0),
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddLine(Self::map(bounds, size, 5.0, 8.0));
                sink.AddLine(Self::map(bounds, size, 18.5, 8.0));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);

                // Bottom arc: right-down -> left -> arrow
                sink.BeginFigure(
                    Self::map(bounds, size, 19.0, 13.0),
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddLine(Self::map(bounds, size, 19.0, 16.0));
                sink.AddLine(Self::map(bounds, size, 5.5, 16.0));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                rt.DrawGeometry(&path, &brush, sw, &self.round_stroke);
            }
        }
        // Arrowheads
        let a_r = Self::map(bounds, size, 19.0, 8.0);
        rt.DrawLine(
            Self::map(bounds, size, 16.3, 5.5),
            a_r,
            &brush,
            sw,
            &self.round_stroke,
        );
        rt.DrawLine(
            Self::map(bounds, size, 16.3, 10.5),
            a_r,
            &brush,
            sw,
            &self.round_stroke,
        );

        let a_l = Self::map(bounds, size, 5.0, 16.0);
        rt.DrawLine(
            Self::map(bounds, size, 7.7, 13.5),
            a_l,
            &brush,
            sw,
            &self.round_stroke,
        );
        rt.DrawLine(
            Self::map(bounds, size, 7.7, 18.5),
            a_l,
            &brush,
            sw,
            &self.round_stroke,
        );
    }

    /// Crisp Shuffle crossed arrows (`🔀`) matching Windhawk Screenshot 1
    pub unsafe fn draw_shuffle(
        &self,
        factory: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        bounds: D2D_RECT_F,
        size: f32,
        col: D2D1_COLOR_F,
    ) {
        let Ok(brush) = rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let s = size / 24.0;
        let sw = (1.75 * s).max(1.2);

        if let Ok(path) = factory.CreatePathGeometry() {
            if let Ok(sink) = path.Open() {
                sink.BeginFigure(
                    Self::map(bounds, size, 4.5, 7.5),
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Self::map(bounds, size, 10.0, 7.5),
                    point2: Self::map(bounds, size, 13.0, 16.5),
                    point3: Self::map(bounds, size, 19.0, 16.5),
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);

                sink.BeginFigure(
                    Self::map(bounds, size, 4.5, 16.5),
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Self::map(bounds, size, 10.0, 16.5),
                    point2: Self::map(bounds, size, 13.0, 7.5),
                    point3: Self::map(bounds, size, 19.0, 7.5),
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                rt.DrawGeometry(&path, &brush, sw, &self.round_stroke);
            }
        }
        for tip_y in [7.5f32, 16.5f32] {
            let tip = Self::map(bounds, size, 19.3, tip_y);
            rt.DrawLine(
                Self::map(bounds, size, 16.8, tip_y - 2.3),
                tip,
                &brush,
                sw,
                &self.round_stroke,
            );
            rt.DrawLine(
                Self::map(bounds, size, 16.8, tip_y + 2.3),
                tip,
                &brush,
                sw,
                &self.round_stroke,
            );
        }
    }
}
