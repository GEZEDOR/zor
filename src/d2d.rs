use crate::config::{OverlayAnchor, OverlayStyle};
use crate::theme::ThemePalette;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{HSTRING, PCWSTR};

pub struct D2dEngine {
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub round_stroke: ID2D1StrokeStyle,
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn rect_f(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

pub fn pt_f(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

impl D2dEngine {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory: {e}"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory: {e}"))?;

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 4.0,
                ..Default::default()
            };
            let round_stroke = factory
                .CreateStrokeStyle(&stroke_props, None)
                .map_err(|e| format!("CreateStrokeStyle: {e}"))?;

            Ok(Self {
                factory,
                dwrite,
                round_stroke,
            })
        }
    }

    pub fn create_hwnd_target(
        &self,
        hwnd: isize,
        pixel_w: u32,
        pixel_h: u32,
    ) -> Result<ID2D1HwndRenderTarget, String> {
        unsafe {
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 0.0,
                dpiY: 0.0,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: HWND(hwnd),
                pixelSize: D2D_SIZE_U {
                    width: pixel_w.max(1),
                    height: pixel_h.max(1),
                },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self
                .factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("CreateHwndRenderTarget: {e}"))?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
            Ok(rt)
        }
    }

    pub fn text_format(
        &self,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        center_h: bool,
        center_v: bool,
        wrap: bool,
    ) -> Result<IDWriteTextFormat, String> {
        unsafe {
            let family = HSTRING::from("Segoe UI");
            let locale = HSTRING::from("ru-RU");
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
                .map_err(|e| format!("CreateTextFormat: {e}"))?;
            let _ = fmt.SetTextAlignment(if center_h {
                DWRITE_TEXT_ALIGNMENT_CENTER
            } else {
                DWRITE_TEXT_ALIGNMENT_LEADING
            });
            let _ = fmt.SetParagraphAlignment(if center_v {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            Ok(fmt)
        }
    }

    pub fn measure_text(&self, text: &str, fmt: &IDWriteTextFormat, max_w: f32, max_h: f32) -> (f32, f32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            if let Ok(layout) = self
                .dwrite
                .CreateTextLayout(&wide, fmt, max_w.max(10.0), max_h.max(10.0))
            {
                let mut metrics = Default::default();
                if layout.GetMetrics(&mut metrics).is_ok() {
                    return (metrics.widthIncludingTrailingWhitespace, metrics.height);
                }
            }
        }
        (0.0, 20.0)
    }
}

pub fn brush(rt: &ID2D1HwndRenderTarget, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
    unsafe { rt.CreateSolidColorBrush(&color, None).ok() }
}

pub fn fill_round_rect(
    rt: &ID2D1HwndRenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            rt.FillRoundedRectangle(&rr, &b);
        }
    }
}

pub fn stroke_round_rect(
    rt: &ID2D1HwndRenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    stroke_w: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            rt.DrawRoundedRectangle(&rr, &b, stroke_w, None);
        }
    }
}

pub fn draw_text(
    rt: &ID2D1HwndRenderTarget,
    text: &str,
    fmt: &IDWriteTextFormat,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    if let Some(b) = brush(rt, color) {
        unsafe {
            rt.DrawText(
                &wide,
                fmt,
                &rect,
                &b,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}


pub fn draw_icon_pause(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let dx = r * 0.42;
        let dy = r * 0.72;
        unsafe {
            rt.DrawLine(pt_f(cx - dx, cy - dy), pt_f(cx - dx, cy + dy), &b, 1.8, stroke);
            rt.DrawLine(pt_f(cx + dx, cy - dy), pt_f(cx + dx, cy + dy), &b, 1.8, stroke);
        }
    }
}

pub fn draw_icon_play(
    rt: &ID2D1HwndRenderTarget,
    factory: &ID2D1Factory,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        unsafe {
            if let Ok(geo) = factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    let x0 = cx - r * 0.42;
                    let x1 = cx + r * 0.68;
                    let dy = r * 0.72;
                    sink.BeginFigure(pt_f(x0, cy - dy), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(pt_f(x1, cy));
                    sink.AddLine(pt_f(x0, cy + dy));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    rt.FillGeometry(&geo, &b, None);
                }
            }
        }
    }
}

pub fn draw_icon_check(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let p0 = pt_f(cx - r * 0.72, cy + r * 0.05);
        let p1 = pt_f(cx - r * 0.18, cy + r * 0.62);
        let p2 = pt_f(cx + r * 0.78, cy - r * 0.52);
        unsafe {
            rt.DrawLine(p0, p1, &b, 1.85, stroke);
            rt.DrawLine(p1, p2, &b, 1.85, stroke);
        }
    }
}

pub fn draw_icon_close(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let d = r * 0.58;
        unsafe {
            rt.DrawLine(pt_f(cx - d, cy - d), pt_f(cx + d, cy + d), &b, 1.7, stroke);
            rt.DrawLine(pt_f(cx + d, cy - d), pt_f(cx - d, cy + d), &b, 1.7, stroke);
        }
    }
}

pub fn draw_icon_settings(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let x0 = cx - r * 0.85;
        let x1 = cx + r * 0.85;
        let rows = [
            (cy - r * 0.56, cx - r * 0.28),
            (cy, cx + r * 0.30),
            (cy + r * 0.56, cx - r * 0.12),
        ];
        unsafe {
            for (y, knob_x) in rows {
                rt.DrawLine(pt_f(x0, y), pt_f(x1, y), &b, 1.45, stroke);
                let knob = D2D1_ELLIPSE {
                    point: pt_f(knob_x, y),
                    radiusX: 1.9,
                    radiusY: 1.9,
                };
                rt.FillEllipse(&knob, &b);
            }
        }
    }
}

pub fn draw_icon_home(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let roof_top = pt_f(cx, cy - r * 0.82);
        let roof_l = pt_f(cx - r * 0.82, cy - r * 0.08);
        let roof_r = pt_f(cx + r * 0.82, cy - r * 0.08);
        let wall_l_top = pt_f(cx - r * 0.56, cy - r * 0.22);
        let wall_l_bot = pt_f(cx - r * 0.56, cy + r * 0.72);
        let wall_r_top = pt_f(cx + r * 0.56, cy - r * 0.22);
        let wall_r_bot = pt_f(cx + r * 0.56, cy + r * 0.72);
        unsafe {
            rt.DrawLine(roof_l, roof_top, &b, 1.55, stroke);
            rt.DrawLine(roof_top, roof_r, &b, 1.55, stroke);
            rt.DrawLine(wall_l_top, wall_l_bot, &b, 1.55, stroke);
            rt.DrawLine(wall_r_top, wall_r_bot, &b, 1.55, stroke);
            rt.DrawLine(wall_l_bot, wall_r_bot, &b, 1.55, stroke);
        }
    }
}

pub fn draw_icon_history(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let ring = D2D1_ELLIPSE {
            point: pt_f(cx, cy),
            radiusX: r * 0.78,
            radiusY: r * 0.78,
        };
        unsafe {
            rt.DrawEllipse(&ring, &b, 1.55, stroke);
            rt.DrawLine(pt_f(cx, cy - r * 0.44), pt_f(cx, cy), &b, 1.55, stroke);
            rt.DrawLine(pt_f(cx, cy), pt_f(cx + r * 0.34, cy + r * 0.22), &b, 1.55, stroke);
        }
    }
}

pub fn draw_icon_star(
    rt: &ID2D1HwndRenderTarget,
    factory: &ID2D1Factory,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
    filled: bool,
) {
    if let Some(b) = brush(rt, color) {
        unsafe {
            if let Ok(geo) = factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    let inner_r = r * 0.44;
                    for i in 0..10 {
                        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
                        let rad = if i % 2 == 0 { r } else { inner_r };
                        let p = pt_f(cx + rad * angle.cos(), cy + rad * angle.sin());
                        if i == 0 {
                            sink.BeginFigure(
                                p,
                                if filled {
                                    D2D1_FIGURE_BEGIN_FILLED
                                } else {
                                    windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW
                                },
                            );
                        } else {
                            sink.AddLine(p);
                        }
                    }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    if filled {
                        rt.FillGeometry(&geo, &b, None);
                    } else {
                        rt.DrawGeometry(&geo, &b, 1.35, stroke);
                    }
                }
            }
        }
    }
}

pub fn draw_icon_mic(
    rt: &ID2D1HwndRenderTarget,
    factory: &ID2D1Factory,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let soft = brush(rt, rgba(233, 213, 255, 0.85));
        unsafe {
            // I-beam cursor
            rt.DrawLine(pt_f(cx, cy - r * 0.82), pt_f(cx, cy + r * 0.82), &b, 1.75, stroke);
            rt.DrawLine(pt_f(cx - r * 0.28, cy - r * 0.82), pt_f(cx + r * 0.28, cy - r * 0.82), &b, 1.55, stroke);
            rt.DrawLine(pt_f(cx - r * 0.28, cy + r * 0.82), pt_f(cx + r * 0.28, cy + r * 0.82), &b, 1.55, stroke);

            // Symmetrical inner & outer soundwave arcs
            let wave_brush = soft.as_ref().unwrap_or(&b);
            for (side, scale_x) in [(-1.0f32, -1.0f32), (1.0f32, 1.0f32)] {
                for &(dx, dy, bend, w_stroke) in &[
                    (0.56f32, 0.44f32, 0.20f32, 1.45f32),
                    (0.92f32, 0.68f32, 0.26f32, 1.20f32),
                ] {
                    if let Ok(geo) = factory.CreatePathGeometry() {
                        if let Ok(sink) = geo.Open() {
                            let steps = 8;
                            for i in 0..=steps {
                                let t = (i as f32 / steps as f32) * 2.0 - 1.0; // -1..1
                                let py = cy + t * dy * r;
                                let curve = (1.0 - t * t) * bend * r * scale_x;
                                let px = cx + side * dx * r + curve;
                                let p = pt_f(px, py);
                                if i == 0 {
                                    sink.BeginFigure(
                                        p,
                                        windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW,
                                    );
                                } else {
                                    sink.AddLine(p);
                                }
                            }
                            sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();
                            rt.DrawGeometry(&geo, wave_brush, w_stroke, stroke);
                        }
                    }
                }
            }
        }
    }
}

pub fn draw_icon_copy(
    rt: &ID2D1HwndRenderTarget,
    stroke: &ID2D1StrokeStyle,
    cx: f32,
    cy: f32,
    r: f32,
    color: D2D1_COLOR_F,
) {
    if let Some(b) = brush(rt, color) {
        let front = D2D1_ROUNDED_RECT {
            rect: rect_f(cx - r * 0.35, cy - r * 0.35, cx + r * 0.75, cy + r * 0.75),
            radiusX: 2.0,
            radiusY: 2.0,
        };
        unsafe {
            rt.DrawRoundedRectangle(&front, &b, 1.4, stroke);
            rt.DrawLine(
                pt_f(cx - r * 0.72, cy + r * 0.35),
                pt_f(cx - r * 0.72, cy - r * 0.72),
                &b,
                1.4,
                stroke,
            );
            rt.DrawLine(
                pt_f(cx - r * 0.72, cy - r * 0.72),
                pt_f(cx + r * 0.35, cy - r * 0.72),
                &b,
                1.4,
                stroke,
            );
        }
    }
}

pub fn draw_monitor_preview(
    rt: &ID2D1HwndRenderTarget,
    rect: D2D_RECT_F,
    anchor: OverlayAnchor,
    active: bool,
    hovered: bool,
    pal: &ThemePalette,
) {
    let card_bg = if active {
        pal.accent_soft
    } else if hovered {
        pal.surface_hover
    } else {
        pal.surface
    };
    let card_border = if active {
        pal.accent
    } else {
        pal.border
    };
    fill_round_rect(rt, rect, 10.0, card_bg);
    stroke_round_rect(rt, rect, 10.0, if active { 1.5 } else { 1.0 }, card_border);

    let pad_x = 12.0;
    let scr = rect_f(
        rect.left + pad_x,
        rect.top + 10.0,
        rect.right - pad_x,
        rect.bottom - 24.0,
    );
    fill_round_rect(rt, scr, 4.0, pal.bg);
    stroke_round_rect(rt, scr, 4.0, 1.0, pal.border);

    let sw = scr.right - scr.left;
    let sh = scr.bottom - scr.top;
    let pw = (sw * 0.44).clamp(16.0, 30.0);
    let ph = 7.0;
    let (px, py) = match anchor {
        OverlayAnchor::BottomCenter => (scr.left + (sw - pw) * 0.5, scr.bottom - ph - 5.0),
        OverlayAnchor::TopCenter => (scr.left + (sw - pw) * 0.5, scr.top + 5.0),
        OverlayAnchor::BottomLeft => (scr.left + 5.0, scr.bottom - ph - 5.0),
        OverlayAnchor::BottomRight => (scr.right - pw - 5.0, scr.bottom - ph - 5.0),
        OverlayAnchor::Center => (scr.left + (sw - pw) * 0.5, scr.top + (sh - ph) * 0.5),
    };
    let pill_col = if active { pal.accent } else { pal.text_muted };
    fill_round_rect(rt, rect_f(px, py, px + pw, py + ph), 3.0, pill_col);
}

pub fn draw_style_preview(
    rt: &ID2D1HwndRenderTarget,
    rect: D2D_RECT_F,
    style: OverlayStyle,
    active: bool,
    hovered: bool,
    pal: &ThemePalette,
) {
    let card_bg = if active {
        pal.accent_soft
    } else if hovered {
        pal.surface_hover
    } else {
        pal.surface
    };
    let card_border = if active { pal.accent } else { pal.border };
    fill_round_rect(rt, rect, 10.0, card_bg);
    stroke_round_rect(rt, rect, 10.0, if active { 1.5 } else { 1.0 }, card_border);

    let box_rc = rect_f(
        rect.left + 14.0,
        rect.top + 12.0,
        rect.right - 14.0,
        rect.bottom - 26.0,
    );
    let accent = if active { pal.accent } else { pal.text_muted };

    match style {
        OverlayStyle::Card => {
            fill_round_rect(rt, box_rc, 6.0, pal.bg);
            stroke_round_rect(rt, box_rc, 6.0, 1.0, pal.border);
            fill_round_rect(
                rt,
                rect_f(box_rc.left + 8.0, box_rc.top + 7.0, box_rc.right - 22.0, box_rc.top + 12.0),
                2.0,
                pal.text_secondary,
            );
            fill_round_rect(
                rt,
                rect_f(box_rc.left + 8.0, box_rc.bottom - 10.0, box_rc.left + 26.0, box_rc.bottom - 5.0),
                2.0,
                accent,
            );
            fill_round_rect(
                rt,
                rect_f(box_rc.right - 28.0, box_rc.bottom - 10.0, box_rc.right - 8.0, box_rc.bottom - 5.0),
                2.0,
                pal.text_muted,
            );
        }
        OverlayStyle::Compact => {
            let cy = (box_rc.top + box_rc.bottom) * 0.5;
            let bar = rect_f(box_rc.left, cy - 9.0, box_rc.right, cy + 9.0);
            fill_round_rect(rt, bar, 8.0, pal.bg);
            stroke_round_rect(rt, bar, 8.0, 1.0, pal.border);
            fill_round_rect(
                rt,
                rect_f(bar.left + 8.0, cy - 2.5, bar.left + 14.0, cy + 2.5),
                2.5,
                accent,
            );
            fill_round_rect(
                rt,
                rect_f(bar.left + 20.0, cy - 2.5, bar.right - 26.0, cy + 2.5),
                2.0,
                pal.text_secondary,
            );
            fill_round_rect(
                rt,
                rect_f(bar.right - 20.0, cy - 2.5, bar.right - 8.0, cy + 2.5),
                2.0,
                pal.text_muted,
            );
        }
    }
}

pub fn draw_toggle_switch(rt: &ID2D1HwndRenderTarget, rect: D2D_RECT_F, on: bool, pal: &ThemePalette) {
    let h = rect.bottom - rect.top;
    let r = h * 0.5;
    let bg = if on { pal.accent } else { pal.toggle_off };
    fill_round_rect(rt, rect, r, bg);
    let knob_r = r - 3.0;
    let cx = if on { rect.right - r } else { rect.left + r };
    let cy = rect.top + r;
    if let Some(b) = brush(rt, pal.knob) {
        let e = D2D1_ELLIPSE {
            point: pt_f(cx, cy),
            radiusX: knob_r,
            radiusY: knob_r,
        };
        unsafe {
            rt.FillEllipse(&e, &b);
        }
    }
}

pub fn draw_icon_palette(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    pal: &ThemePalette,
    active: bool,
    hovered: bool,
) {
    let bg = if active {
        pal.accent_soft
    } else if hovered {
        pal.surface_hover
    } else {
        pal.surface
    };
    if let Some(b) = brush(rt, bg) {
        let e = D2D1_ELLIPSE {
            point: pt_f(cx, cy),
            radiusX: r - 2.0,
            radiusY: r - 2.0,
        };
        unsafe {
            rt.FillEllipse(&e, &b);
        }
    }
    let ring_col = if active { pal.accent } else { pal.border };
    if let Some(b) = brush(rt, ring_col) {
        let e = D2D1_ELLIPSE {
            point: pt_f(cx, cy),
            radiusX: r - 2.0,
            radiusY: r - 2.0,
        };
        unsafe {
            rt.DrawEllipse(&e, &b, if active { 2.0 } else { 1.2 }, None);
        }
    }
    let dots = [
        (rgba(139, 92, 246, 1.0), 0.0f32),
        (rgba(59, 130, 246, 1.0), 1.256),
        (rgba(16, 185, 129, 1.0), 2.513),
        (rgba(249, 115, 22, 1.0), 3.770),
        (rgba(236, 72, 153, 1.0), 5.026),
    ];
    let orbit = r * 0.42;
    for (col, ang) in dots {
        let (s, c) = ang.sin_cos();
        if let Some(b) = brush(rt, col) {
            let e = D2D1_ELLIPSE {
                point: pt_f(cx + c * orbit, cy + s * orbit),
                radiusX: 2.6,
                radiusY: 2.6,
            };
            unsafe {
                rt.FillEllipse(&e, &b);
            }
        }
    }
}

pub const WEIGHT_NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
pub const WEIGHT_MEDIUM: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_MEDIUM;
pub const WEIGHT_SEMIBOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;
