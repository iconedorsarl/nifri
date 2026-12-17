//! Direct2D and DirectWrite helpers: colours, text, rounded shapes and the
//! Nifri mark. Everything is drawn in device-independent pixels (DIPs); the
//! render target's DPI maps them to the monitor.

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Interface, PCWSTR, Result, w};
use windows_numerics::Vector2 as D2D_POINT_2F;

/// A colour from 0xRRGGBB and an alpha.
pub fn rgb(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { X: x, Y: y }
}

/// The palette, light or dark (the Windows app theme).
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub surface: u32,
    pub sunken: u32,
    pub card: u32,
    pub ink: u32,
    pub ink2: u32,
    pub ink3: u32,
    pub hairline: (u32, f32),
    pub brand: u32,
    pub brand_hi: u32,
    pub brand_deep: u32,
    pub brand_text: u32,
    pub hold: u32,
    pub cutaway: u32,
    pub landed: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Palette {
                dark,
                surface: 0x1D1F26,
                sunken: 0x15171C,
                card: 0x24272F,
                ink: 0xF3F4F7,
                ink2: 0xA4A9B5,
                ink3: 0x6D7380,
                hairline: (0xFFFFFF, 0.09),
                brand: 0x7A73FF,
                brand_hi: 0x9C97FF,
                brand_deep: 0x5B53F0,
                brand_text: 0x9C97FF,
                hold: 0xFFBB2E,
                cutaway: 0xFF5577,
                landed: 0x38C98B,
            }
        } else {
            Palette {
                dark,
                surface: 0xFFFFFF,
                sunken: 0xF2F3F5,
                card: 0xF6F7F9,
                ink: 0x15171C,
                ink2: 0x5A606C,
                ink3: 0x8C919C,
                hairline: (0x15171C, 0.10),
                brand: 0x3D35E0,
                brand_hi: 0x6C66FF,
                brand_deep: 0x2A22B8,
                brand_text: 0x3D35E0,
                hold: 0xF2A600,
                cutaway: 0xE3365A,
                landed: 0x1FA971,
            }
        }
    }
}

/// The text styles of the app.
pub struct Fonts {
    pub title: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub body_strong: IDWriteTextFormat,
    pub field: IDWriteTextFormat,
    pub caption: IDWriteTextFormat,
    pub label: IDWriteTextFormat,
    pub mono: IDWriteTextFormat,
}

pub struct Kit {
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub fonts: Fonts,
}

fn format(dw: &IDWriteFactory, family: PCWSTR, weight: DWRITE_FONT_WEIGHT, size: f32) -> Result<IDWriteTextFormat> {
    // SAFETY: plain factory call with static strings.
    let f = unsafe {
        dw.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?
    };
    // SAFETY: setters on the format just made.
    unsafe {
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
    }
    Ok(f)
}

impl Kit {
    pub fn new() -> Result<Kit> {
        // SAFETY: factory creation, no arguments borrowed past the call.
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        // SAFETY: as above.
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let ui = w!("Segoe UI Variable Text");
        let display = w!("Segoe UI Variable Display");
        let fonts = Fonts {
            title: format(&dwrite, display, DWRITE_FONT_WEIGHT_SEMI_BOLD, 17.0)?,
            body: format(&dwrite, ui, DWRITE_FONT_WEIGHT_NORMAL, 13.0)?,
            body_strong: format(&dwrite, ui, DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.0)?,
            field: format(&dwrite, ui, DWRITE_FONT_WEIGHT_NORMAL, 15.0)?,
            caption: format(&dwrite, ui, DWRITE_FONT_WEIGHT_NORMAL, 11.5)?,
            label: format(&dwrite, ui, DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5)?,
            mono: format(&dwrite, w!("Cascadia Mono"), DWRITE_FONT_WEIGHT_NORMAL, 11.5)?,
        };
        Ok(Kit { d2d, dwrite, fonts })
    }

    /// The width a single line of `text` takes in `font`.
    pub fn text_width(&self, text: &str, font: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the layout only borrows `wide` for the call.
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, font, 10_000.0, 1_000.0) else {
                return 0.0;
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_err() {
                return 0.0;
            }
            m.widthIncludingTrailingWhitespace
        }
    }

    /// The mark's outline in a `size` box at (x, y): a tile 3..27 of a 28
    /// box whose top-left corner is sharp (the pointer tip, at x+3k, y+3k).
    pub fn mark(&self, x: f32, y: f32, size: f32) -> Result<ID2D1PathGeometry> {
        let k = size / 28.0;
        let p = |a: f32, b: f32| pt(x + a * k, y + b * k);
        let r = 8.3;
        let arc = |to: D2D_POINT_2F| D2D1_ARC_SEGMENT {
            point: to,
            size: D2D_SIZE_F {
                width: r * k,
                height: r * k,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        // SAFETY: a path built and closed here; nothing outlives the calls.
        unsafe {
            let g = self.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(p(3.0, 3.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(p(27.0 - r, 3.0));
            s.AddArc(&arc(p(27.0, 3.0 + r)));
            s.AddLine(p(27.0, 27.0 - r));
            s.AddArc(&arc(p(27.0 - r, 27.0)));
            s.AddLine(p(3.0 + r, 27.0));
            s.AddArc(&arc(p(3.0, 27.0 - r)));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Ok(g)
        }
    }

    /// A polyline (open) or polygon (closed) path.
    pub fn path(&self, points: &[D2D_POINT_2F], closed: bool) -> Result<ID2D1PathGeometry> {
        // SAFETY: as in `mark`.
        unsafe {
            let g = self.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(
                points[0],
                if closed {
                    D2D1_FIGURE_BEGIN_FILLED
                } else {
                    D2D1_FIGURE_BEGIN_HOLLOW
                },
            );
            for p in &points[1..] {
                s.AddLine(*p);
            }
            s.EndFigure(if closed {
                D2D1_FIGURE_END_CLOSED
            } else {
                D2D1_FIGURE_END_OPEN
            });
            s.Close()?;
            Ok(g)
        }
    }
}

/// Drawing calls on one render target, for one frame.
pub struct Pen<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub kit: &'a Kit,
}

impl Pen<'_> {
    pub fn brush(&self, hex: u32, a: f32) -> ID2D1SolidColorBrush {
        // SAFETY: a brush for this target; errors only on a lost device,
        // which the next frame recreates.
        unsafe { self.rt.CreateSolidColorBrush(&rgb(hex, a), None).expect("brush") }
    }

    pub fn fill_rect(&self, r: D2D_RECT_F, hex: u32, a: f32) {
        // SAFETY: drawing between BeginDraw and EndDraw.
        unsafe { self.rt.FillRectangle(&r, &self.brush(hex, a)) }
    }

    pub fn fill_round(&self, r: D2D_RECT_F, radius: f32, hex: u32, a: f32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: as above.
        unsafe { self.rt.FillRoundedRectangle(&rr, &self.brush(hex, a)) }
    }

    pub fn stroke_round(&self, r: D2D_RECT_F, radius: f32, hex: u32, a: f32, width: f32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: as above.
        unsafe { self.rt.DrawRoundedRectangle(&rr, &self.brush(hex, a), width, None) }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, hex: u32, a: f32) {
        let e = D2D1_ELLIPSE {
            point: pt(cx, cy),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: as above.
        unsafe { self.rt.FillEllipse(&e, &self.brush(hex, a)) }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, hex: u32, a: f32, width: f32) {
        let e = D2D1_ELLIPSE {
            point: pt(cx, cy),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: as above.
        unsafe { self.rt.DrawEllipse(&e, &self.brush(hex, a), width, None) }
    }

    pub fn stroke_path(&self, g: &ID2D1PathGeometry, hex: u32, a: f32, width: f32) {
        let style = self.round_caps();
        // SAFETY: as above.
        unsafe { self.rt.DrawGeometry(g, &self.brush(hex, a), width, style.as_ref()) }
    }

    fn round_caps(&self) -> Option<ID2D1StrokeStyle> {
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        // SAFETY: a stroke style from the factory, no borrowed data.
        unsafe { self.kit.d2d.CreateStrokeStyle(&props, None).ok() }
    }

    /// A polyline with round caps (check marks, arrows).
    pub fn line(&self, points: &[D2D_POINT_2F], hex: u32, a: f32, width: f32) {
        if let Ok(g) = self.kit.path(points, false) {
            self.stroke_path(&g, hex, a, width);
        }
    }

    pub fn text(&self, s: &str, font: &IDWriteTextFormat, r: D2D_RECT_F, hex: u32, a: f32) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        // SAFETY: as above; the string is only read during the call.
        unsafe {
            self.rt.DrawText(
                &wide,
                font,
                &r,
                &self.brush(hex, a),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        }
    }

    /// One line, cut with an ellipsis to fit `max` DIPs.
    /// `r` is the line's box: its width is the most the text may take.
    pub fn text_fit(&self, s: &str, font: &IDWriteTextFormat, r: D2D_RECT_F, (hex, a): (u32, f32)) {
        let max = r.right - r.left;
        let mut t = s.to_string();
        if self.kit.text_width(&t, font) > max {
            while !t.is_empty() && self.kit.text_width(&format!("{t}\u{2026}"), font) > max {
                t.pop();
            }
            t = format!("{}\u{2026}", t.trim_end());
        }
        self.text(&t, font, rect(r.left, r.top, max + 4.0, r.bottom - r.top), hex, a);
    }

    /// The Nifri mark: the tile in a gradient of `colors`, a white rim and
    /// the three voice bars (or `glyph`).
    pub fn mark(&self, x: f32, y: f32, size: f32, colors: [u32; 3], rim: bool, bars: bool) {
        let Ok(g) = self.kit.mark(x, y, size) else { return };
        let k = size / 28.0;
        // SAFETY: drawing between BeginDraw and EndDraw; the gradient objects
        // live for this call.
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: rgb(colors[0], 1.0),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.55,
                    color: rgb(colors[1], 1.0),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: rgb(colors[2], 1.0),
                },
            ];
            if let Ok(collection) = self
                .rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(x + 3.0 * k, y + 3.0 * k),
                    endPoint: pt(x + 25.0 * k, y + 27.0 * k),
                };
                if let Ok(b) = self.rt.CreateLinearGradientBrush(&props, None, &collection) {
                    self.rt.FillGeometry(&g, &b, None);
                }
            }
        }
        if rim {
            self.stroke_path(&g, 0xFFFFFF, 0.95, 1.6 * k);
        }
        if bars {
            self.bars(x, y, size, 0xFFFFFF, 1.0);
        }
    }

    /// The three voice bars of the mark, in its 28 box.
    pub fn bars(&self, x: f32, y: f32, size: f32, hex: u32, a: f32) {
        let k = size / 28.0;
        for (cx, h) in [(13.04, 7.38), (16.5, 12.0), (19.96, 8.77)] {
            let w = 2.77 * k;
            let r = rect(x + cx * k - w / 2.0, y + (16.4 - h / 2.0) * k, w, h * k);
            self.fill_round(r, w / 2.0, hex, a);
        }
    }
}

/// Cast helper: an HWND render target used as a plain render target.
pub fn base(rt: &ID2D1HwndRenderTarget) -> ID2D1RenderTarget {
    rt.cast().expect("an HWND render target is a render target")
}
