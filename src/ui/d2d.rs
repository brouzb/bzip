use crate::core::error::{BzipError, BzipResult};
use windows::core::w;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINE_JOIN_ROUND, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_WORD_WRAPPING_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub struct D2dContext {
    factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub rt: Option<ID2D1HwndRenderTarget>,
    pub round_stroke: Option<ID2D1StrokeStyle>,
    pub font_ui: IDWriteTextFormat,
    pub font_ui_med: IDWriteTextFormat,
    pub font_ui_center: IDWriteTextFormat,
    pub font_small: IDWriteTextFormat,
    pub font_small_right: IDWriteTextFormat,
    pub font_mono: IDWriteTextFormat,
    pub font_title: IDWriteTextFormat,
    pub font_small_wrap: IDWriteTextFormat,
}

impl D2dContext {
    pub fn new() -> BzipResult<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| BzipError::EngineLoad(format!("D2D1CreateFactory: {e}")))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| BzipError::EngineLoad(format!("DWriteCreateFactory: {e}")))?;

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let round_stroke = factory.CreateStrokeStyle(&stroke_props, None).ok();

            let font_ui = make_format(&dwrite, "Segoe UI", 13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let font_ui_med = make_format(&dwrite, "Segoe UI", 12.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let font_ui_center = make_format(&dwrite, "Segoe UI", 12.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let font_small = make_format(&dwrite, "Segoe UI", 11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let font_small_right = make_format(&dwrite, "Segoe UI", 11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)?;
            let font_mono = make_format(&dwrite, "Consolas", 12.0, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let font_title = make_format(&dwrite, "Segoe UI", 16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let font_small_wrap = make_wrapped_format(&dwrite, "Segoe UI", 12.0)?;

            Ok(Self {
                factory, dwrite, rt: None, round_stroke,
                font_ui, font_ui_med, font_ui_center, font_small, font_small_right, font_mono, font_title, font_small_wrap,
            })
        }
    }

    pub fn ensure_target(&mut self, hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> BzipResult<()> {
        if self.rt.is_some() {
            return Ok(());
        }
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: dpi,
            dpiY: dpi,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U { width: width_px.max(1), height: height_px.max(1) },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let target = unsafe {
            self.factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| BzipError::EngineLoad(format!("CreateHwndRenderTarget: {e}")))?
        };
        self.rt = Some(target);
        Ok(())
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) {
        if let Some(ref rt) = self.rt {
            unsafe {
                rt.SetDpi(dpi, dpi);
                if rt.Resize(&D2D_SIZE_U { width: width_px.max(1), height: height_px.max(1) }).is_err() {
                    self.rt = None;
                }
            }
        }
    }

    pub fn end_draw(&mut self) {
        if let Some(ref rt) = self.rt {
            let res = unsafe { rt.EndDraw(None, None) };
            if let Err(err) = res {
                if err.code() == D2DERR_RECREATE_TARGET {
                    self.rt = None;
                }
            }
        }
    }

    pub fn measure_text_width(&self, text: &str, format: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, format, 600.0, 32.0) else {
                return (text.chars().count() as f32) * 7.2;
            };
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace.ceil()
            } else {
                (text.chars().count() as f32) * 7.2
            }
        }
    }

    pub fn fill_rect(rt: &ID2D1HwndRenderTarget, rect: D2D_RECT_F, color: D2D1_COLOR_F) {
        unsafe {
            if let Ok(b) = rt.CreateSolidColorBrush(&color, None) {
                rt.FillRectangle(&rect, &b);
            }
        }
    }

    pub fn fill_round_rect(rt: &ID2D1HwndRenderTarget, rect: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, border: Option<D2D1_COLOR_F>) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
            if let Ok(b) = rt.CreateSolidColorBrush(&fill, None) {
                rt.FillRoundedRectangle(&rr, &b);
            }
            if let Some(bc) = border {
                if let Ok(bb) = rt.CreateSolidColorBrush(&bc, None) {
                    rt.DrawRoundedRectangle(&rr, &bb, 1.0, None);
                }
            }
        }
    }

    pub fn draw_hline(rt: &ID2D1HwndRenderTarget, x0: f32, x1: f32, y: f32, color: D2D1_COLOR_F) {
        unsafe {
            if let Ok(b) = rt.CreateSolidColorBrush(&color, None) {
                rt.DrawLine(D2D_POINT_2F { x: x0, y }, D2D_POINT_2F { x: x1, y }, &b, 1.0, None);
            }
        }
    }

    pub fn draw_text(rt: &ID2D1HwndRenderTarget, text: &str, format: &IDWriteTextFormat, rect: D2D_RECT_F, color: D2D1_COLOR_F) {
        if text.is_empty() { return; }
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            if let Ok(b) = rt.CreateSolidColorBrush(&color, None) {
                rt.DrawText(&wide, format, &rect, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
        }
    }
}

unsafe fn make_format(
    dwrite: &IDWriteFactory,
    family: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
) -> BzipResult<IDWriteTextFormat> {
    let fam_w: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    let fmt = dwrite
        .CreateTextFormat(
            windows::core::PCWSTR(fam_w.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )
        .map_err(|e| BzipError::EngineLoad(format!("CreateTextFormat({family}): {e}")))?;
    let _ = fmt.SetTextAlignment(align);
    let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    if let Ok(ellipsis) = dwrite.CreateEllipsisTrimmingSign(&fmt) {
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        let _ = fmt.SetTrimming(&trimming, Some(&ellipsis));
    }
    Ok(fmt)
}
unsafe fn make_wrapped_format(dwrite: &IDWriteFactory, family: &str, size: f32) -> BzipResult<IDWriteTextFormat> {
    let fam_w: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    let fmt = dwrite
        .CreateTextFormat(
            windows::core::PCWSTR(fam_w.as_ptr()), None,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
            size, w!(""),
        )
        .map_err(|e| BzipError::EngineLoad(format!("CreateTextFormat(wrap): {e}")))?;
    let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
    let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_CHARACTER);
    Ok(fmt)
}