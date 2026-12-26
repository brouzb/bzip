use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, ID2D1StrokeStyle, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub fn draw_sun(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let ellipse = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: 3.6, radiusY: 3.6 };
        rt.DrawEllipse(&ellipse, &brush, 1.5, style);
        for i in 0..8 {
            let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
            let (s, c) = angle.sin_cos();
            rt.DrawLine(pt(cx + c * 5.8, cy + s * 5.8), pt(cx + c * 7.6, cy + s * 7.6), &brush, 1.4, style);
        }
    }
}

pub fn draw_moon(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, color: D2D1_COLOR_F, bg: D2D1_COLOR_F) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let Ok(cut) = rt.CreateSolidColorBrush(&bg, None) else { return };
        rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: 6.2, radiusY: 6.2 }, &brush);
        rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cx + 2.7, cy - 2.1), radiusX: 5.2, radiusY: 5.2 }, &cut);
    }
}

pub fn draw_folder(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let tab = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 1.0, top: y + 2.0, right: x + 7.5, bottom: y + 5.5 },
            radiusX: 1.2, radiusY: 1.2,
        };
        let body = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 1.0, top: y + 4.5, right: x + 15.0, bottom: y + 14.0 },
            radiusX: 1.6, radiusY: 1.6,
        };
        rt.FillRoundedRectangle(&tab, &brush);
        rt.DrawRoundedRectangle(&body, &brush, 1.4, style);
    }
}

pub fn draw_file(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let body = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 2.5, top: y + 1.5, right: x + 13.5, bottom: y + 14.5 },
            radiusX: 1.4, radiusY: 1.4,
        };
        rt.DrawRoundedRectangle(&body, &brush, 1.3, style);
        rt.DrawLine(pt(x + 5.0, y + 6.0), pt(x + 11.0, y + 6.0), &brush, 1.1, style);
        rt.DrawLine(pt(x + 5.0, y + 9.2), pt(x + 11.0, y + 9.2), &brush, 1.1, style);
    }
}

pub fn draw_lock(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let body = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 2.5, top: y + 6.5, right: x + 11.5, bottom: y + 13.0 },
            radiusX: 1.4, radiusY: 1.4,
        };
        let shackle = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 4.2, top: y + 2.2, right: x + 9.8, bottom: y + 7.2 },
            radiusX: 2.6, radiusY: 2.6,
        };
        rt.DrawRoundedRectangle(&shackle, &brush, 1.3, style);
        rt.FillRoundedRectangle(&body, &brush);
    }
}

pub fn draw_key(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let head = D2D1_ELLIPSE { point: pt(x + 4.2, y + 7.5), radiusX: 3.0, radiusY: 3.0 };
        rt.DrawEllipse(&head, &brush, 1.4, style);
        rt.DrawLine(pt(x + 7.2, y + 7.5), pt(x + 14.0, y + 7.5), &brush, 1.4, style);
        rt.DrawLine(pt(x + 11.2, y + 7.5), pt(x + 11.2, y + 10.2), &brush, 1.4, style);
        rt.DrawLine(pt(x + 13.6, y + 7.5), pt(x + 13.6, y + 10.2), &brush, 1.4, style);
    }
}

pub fn draw_trash(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        rt.DrawLine(pt(x + 2.0, y + 4.0), pt(x + 13.0, y + 4.0), &brush, 1.4, style);
        rt.DrawLine(pt(x + 5.5, y + 2.2), pt(x + 9.5, y + 2.2), &brush, 1.4, style);
        let can = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 3.4, top: y + 4.2, right: x + 11.6, bottom: y + 13.5 },
            radiusX: 1.2, radiusY: 1.2,
        };
        rt.DrawRoundedRectangle(&can, &brush, 1.3, style);
        rt.DrawLine(pt(x + 6.2, y + 6.5), pt(x + 6.2, y + 11.2), &brush, 1.1, style);
        rt.DrawLine(pt(x + 8.8, y + 6.5), pt(x + 8.8, y + 11.2), &brush, 1.1, style);
    }
}

pub fn draw_extract(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        rt.DrawLine(pt(x + 7.5, y + 2.0), pt(x + 7.5, y + 10.0), &brush, 1.5, style);
        rt.DrawLine(pt(x + 4.5, y + 7.0), pt(x + 7.5, y + 10.2), &brush, 1.5, style);
        rt.DrawLine(pt(x + 10.5, y + 7.0), pt(x + 7.5, y + 10.2), &brush, 1.5, style);
        rt.DrawLine(pt(x + 2.5, y + 12.8), pt(x + 12.5, y + 12.8), &brush, 1.5, style);
    }
}

pub fn draw_arrow_up(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        rt.DrawLine(pt(x + 7.0, y + 12.0), pt(x + 7.0, y + 3.5), &brush, 1.5, style);
        rt.DrawLine(pt(x + 3.8, y + 6.7), pt(x + 7.0, y + 3.4), &brush, 1.5, style);
        rt.DrawLine(pt(x + 10.2, y + 6.7), pt(x + 7.0, y + 3.4), &brush, 1.5, style);
    }
}
pub fn draw_compress(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, color: D2D1_COLOR_F, style: Option<&ID2D1StrokeStyle>) {
    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else { return };
        let box_r = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x + 2.0, top: y + 2.0, right: x + 13.0, bottom: y + 13.0 },
            radiusX: 2.0, radiusY: 2.0,
        };
        rt.DrawRoundedRectangle(&box_r, &brush, 1.3, style);
        rt.DrawLine(pt(x + 7.5, y + 4.8), pt(x + 7.5, y + 10.2), &brush, 1.4, style);
        rt.DrawLine(pt(x + 4.8, y + 7.5), pt(x + 10.2, y + 7.5), &brush, 1.4, style);
    }
}