//! Minimal Windows-only editor for a smooth 24-hour brightness curve.
//!
//! Only the enable switch and the graph are shown. Points are edited directly on the graph; the two endpoints
//! keep their fixed times (00:00 and 24:00), while their brightness can be dragged vertically.

use super::*;
use crate::{
    brightness_curve::{brightness_at_normalized_f64, normalized_points, BrightnessPoint, MINUTES_PER_DAY},
    time_brightness,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

const MK_LBUTTON: usize = 1;

pub const ID_CURVE_GRAPH: u16 = 300;
pub const ID_CURVE_ENABLED: u16 = 301;
const GRAPH_HEIGHT: i32 = 280;

unsafe fn create_enable(parent: HWND, id: u16) -> HWND {
    unsafe {
        CreateWindowExW(
            0,
            win::wide("BUTTON").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
            0,
            0,
            10,
            10,
            parent,
            id as usize as *mut c_void,
            GetModuleHandleW(ptr::null()),
            ptr::null_mut(),
        )
    }
}

fn element(window: HWND, x: i32, dy: i32, width: i32, height: i32, right_aligned: bool) -> Element {
    Element {
        window,
        x,
        dy,
        width,
        height,
        right_aligned,
    }
}

fn push_row(window: &mut Window, page: usize, height: i32, elements: Vec<Element>, header: bool) {
    window.rows.push(RowUi {
        page,
        height,
        is_header: header,
        is_hero: false,
        section: None,
        parent_row: None,
        search_text: String::new(),
        visible_in_search: false,
        elements,
        star: None,
    });
}

fn page_window(app: &App) -> HWND {
    let Some(window) = app.window.as_ref() else {
        return ptr::null_mut();
    };
    if window.in_search() {
        window.search_page.window
    } else {
        window.pages.get(window.active).map(|page| page.window).unwrap_or(ptr::null_mut())
    }
}

fn refresh_ui_at(_app: &App, page: HWND) {
    if page.is_null() {
        return;
    }
    unsafe {
        InvalidateRect(GetDlgItem(page, ID_CURVE_ENABLED as i32), ptr::null(), 0);
        InvalidateRect(GetDlgItem(page, ID_CURVE_GRAPH as i32), ptr::null(), 0);
    }
}

fn refresh_ui(app: &App) {
    refresh_ui_at(app, page_window(app));
}

fn save_curve(app: &mut App) {
    app.settings.time_brightness_curve = app.settings.time_brightness_curve.clone().normalized();
    if app.settings.time_brightness_curve.enabled && app.settings.auto_brightness {
        app.settings.auto_brightness = false;
        crate::ambient::set_enabled(app, false);
    }
    app.save_settings();
    time_brightness::sync(app);
}

pub fn handle_command(app: &mut App, control: HWND, id: u16, notification: u32) -> bool {
    if id == ID_CURVE_ENABLED && notification == BN_CLICKED {
        app.settings.time_brightness_curve.enabled = !app.settings.time_brightness_curve.enabled;
        if let Some(window) = app.window.as_mut() {
            for entry in &mut window.controls {
                if let KindUi::Switch { button, checked, .. } = &mut entry.kind {
                    if *button == control {
                        *checked = app.settings.time_brightness_curve.enabled;
                    }
                }
            }
        }
        save_curve(app);
        refresh_ui(app);
        return true;
    }
    false
}

fn plot_rect(dpi: u32, rc: RECT) -> RECT {
    RECT {
        left: rc.left + win::scaled(54, dpi),
        top: rc.top + win::scaled(12, dpi),
        right: rc.right - win::scaled(12, dpi),
        bottom: rc.bottom - win::scaled(28, dpi),
    }
}

fn point_position(plot: RECT, point: &BrightnessPoint) -> (i32, i32) {
    sample_position(plot, point.minute, point.brightness as f64)
}

fn sample_position(plot: RECT, minute: u16, brightness: f64) -> (i32, i32) {
    let width = (plot.right - plot.left).max(1);
    let height = (plot.bottom - plot.top).max(1);
    let x = plot.left + minute as i32 * width / MINUTES_PER_DAY as i32;
    let y = plot.bottom - (brightness * height as f64 / 100.0).round() as i32;
    (x, y)
}

fn position_to_point(plot: RECT, x: i32, y: i32, fixed_minute: Option<u16>) -> BrightnessPoint {
    let width = (plot.right - plot.left).max(1);
    let height = (plot.bottom - plot.top).max(1);
    let minute = fixed_minute.unwrap_or_else(|| {
        ((x - plot.left) as i64 * MINUTES_PER_DAY as i64 / width as i64).clamp(1, MINUTES_PER_DAY as i64 - 1) as u16
    });
    let brightness = (100 - (y - plot.top) as i64 * 100 / height as i64).clamp(0, 100) as u8;
    BrightnessPoint::new(minute, brightness)
}

fn graph_coordinates(hwnd: HWND, lparam: LPARAM) -> (RECT, i32, i32) {
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    (plot_rect(win::dpi_of(hwnd), rc), x, y)
}

fn nearest_point(app: &App, hwnd: HWND, lparam: LPARAM) -> Option<usize> {
    let (plot, x, y) = graph_coordinates(hwnd, lparam);
    let threshold = win::scaled(48, win::dpi_of(hwnd)) as i64;
    app.settings
        .time_brightness_curve
        .points
        .iter()
        .enumerate()
        .filter(|(_, point)| {
            let (px, py) = point_position(plot, point);
            let dx = (px - x) as i64;
            let dy = (py - y) as i64;
            dx * dx + dy * dy <= threshold * threshold
        })
        .min_by_key(|(_, point)| {
            let (px, py) = point_position(plot, point);
            let dx = (px - x) as i64;
            let dy = (py - y) as i64;
            dx * dx + dy * dy
        })
        .map(|(index, _)| index)
}

fn update_drag_point(app: &mut App, hwnd: HWND, lparam: LPARAM) {
    let Some(index) = app.window.as_ref().and_then(|window| window.curve_drag) else {
        return;
    };
    let fixed = app.settings.time_brightness_curve.points.get(index).and_then(|point| {
        if point.minute == 0 || point.minute == MINUTES_PER_DAY {
            Some(point.minute)
        } else {
            None
        }
    });
    let (plot, x, y) = graph_coordinates(hwnd, lparam);
    let point = position_to_point(plot, x, y, fixed);
    let mut needs_redraw = false;
    if let Some(existing) = app.settings.time_brightness_curve.points.get_mut(index) {
        if existing.minute != point.minute || existing.brightness != point.brightness {
            *existing = point.clone();
            needs_redraw = true;
        }
    }
    if point.minute == 0 || point.minute == MINUTES_PER_DAY {
        let other_minute = if point.minute == 0 { MINUTES_PER_DAY } else { 0 };
        if let Some(other) = app
            .settings
            .time_brightness_curve
            .points
            .iter_mut()
            .find(|candidate| candidate.minute == other_minute)
        {
            if other.brightness != point.brightness {
                other.brightness = point.brightness;
                needs_redraw = true;
            }
        }
    }
    if !needs_redraw {
        return;
    }
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

fn finish_drag(app: &mut App, hwnd: HWND) {
    if app.window.as_ref().and_then(|window| window.curve_drag).is_none() {
        return;
    }
    if let Some(window) = app.window.as_mut() {
        window.curve_drag = None;
    }
    unsafe {
        ReleaseCapture();
    }
    save_curve(app);
    refresh_ui(app);
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

unsafe extern "system" fn curve_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let app = unsafe { app_of(hwnd) };
    if !app.is_null() {
        let app = unsafe { &mut *app };
        match msg {
            WM_LBUTTONDOWN => {
                if let Some(index) = nearest_point(app, hwnd, lparam) {
                    if let Some(window) = app.window.as_mut() {
                        window.curve_drag = Some(index);
                    }
                    update_drag_point(app, hwnd, lparam);
                    unsafe {
                        SetCapture(hwnd);
                    }
                    return 0;
                }
            }
            WM_MOUSEMOVE if wparam & MK_LBUTTON as usize != 0 => {
                update_drag_point(app, hwnd, lparam);
                return 0;
            }
            WM_LBUTTONUP => {
                update_drag_point(app, hwnd, lparam);
                finish_drag(app, hwnd);
                return 0;
            }
            WM_CAPTURECHANGED => {
                finish_drag(app, hwnd);
                return 0;
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn draw_label(hdc: HDC, font: HFONT, text: &str, x: i32, y: i32, width: i32, height: i32, color: u32) {
    let mut wide = win::wide(text);
    unsafe {
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, color);
        let old_font = SelectObject(hdc, font as _);
        DrawTextW(
            hdc,
            wide.as_mut_ptr(),
            (wide.len().saturating_sub(1)) as i32,
            &mut RECT { left: x, top: y, right: x + width, bottom: y + height },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }
}

pub fn draw_graph(window: &mut Window, item: &DRAWITEMSTRUCT) {
    let app = unsafe { app_of(window.hwnd) };
    if app.is_null() {
        return;
    }
    let app = unsafe { &*app };
    let palette = window.palette;
    let dpi = window.dpi;
    let points = normalized_points(app.settings.time_brightness_curve.points.clone());

    unsafe {
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(item.hwndItem, &mut client);
        let plot = plot_rect(dpi, client);
        let (mem_dc, buffered) = window.draw.backbuffer(item.hDC, client.right, client.bottom);
        let hdc = if buffered { mem_dc } else { item.hDC };
        if buffered {
            SelectClipRgn(mem_dc, ptr::null_mut());
        }
        FillRect(hdc, &client, window.brush_card);
        let grid_pen = window.draw.pen(palette.line, 1);
        let old_grid_pen = SelectObject(hdc, grid_pen as _);
        for hour in [0, 6, 12, 18, 24] {
            let minute = hour * 60;
            let x = plot.left + minute as i32 * (plot.right - plot.left).max(1) / MINUTES_PER_DAY as i32;
            MoveToEx(hdc, x, plot.top, ptr::null_mut());
            LineTo(hdc, x, plot.bottom);
            draw_label(hdc, window.font, &format!("{hour}:00"), x - 20, plot.bottom + 4, 60, 20, palette.muted);
        }
        for value in [0, 25, 50, 75, 100] {
            let y = plot.bottom - value as i32 * (plot.bottom - plot.top).max(1) / 100;
            MoveToEx(hdc, plot.left, y, ptr::null_mut());
            LineTo(hdc, plot.right, y);
            draw_label(hdc, window.font, &format!("{value}%"), client.left, y - 10, 50, 20, palette.muted);
        }
        SelectObject(hdc, old_grid_pen);

        let curve_pen = window.draw.pen(palette.control_active, 4);
        let old_curve_pen = SelectObject(hdc, curve_pen as _);
        let mut previous = None;
        for minute in 0..=MINUTES_PER_DAY {
            let Some(value) = brightness_at_normalized_f64(&points, minute) else {
                continue;
            };
            let (x, y) = sample_position(plot, minute, value);
            if let Some((previous_x, previous_y)) = previous {
                MoveToEx(hdc, previous_x, previous_y, ptr::null_mut());
                LineTo(hdc, x, y);
            }
            previous = Some((x, y));
        }
        SelectObject(hdc, old_curve_pen);

        for point in &points {
            let (x, y) = point_position(plot, point);
            let endpoint = point.minute == 0 || point.minute == MINUTES_PER_DAY;
            let radius = if endpoint { 14 } else { 10 };
            let brush = window.draw.brush(if endpoint { palette.control_active } else { palette.card });
            let pen = window.draw.pen(palette.control_active, 2);
            let old_brush = SelectObject(hdc, brush as _);
            let old_pen = SelectObject(hdc, pen as _);
            Ellipse(hdc, x - radius, y - radius, x + radius, y + radius);
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_brush);
        }
        if buffered {
            BitBlt(item.hDC, 0, 0, client.right, client.bottom, mem_dc, 0, 0, SRCCOPY);
        }
    }
}

pub fn build(app: &mut App, window: &mut Window, page: usize) {
    let page_window = window.pages[page].window;
    let dpi = window.dpi;
    let scale = |value: i32| win::scaled(value, dpi);
    let label_x = scale(MARGIN + CARD_PAD_X);
    let label_width = scale(LABEL_WIDTH);
    let control_x = label_x + label_width + scale(28);
    window.curve_drag = None;

    let title = create_label(window, page_window, &tr(&app.lang, "Auto Brightness"), window.bold, false);
    push_row(
        window,
        page,
        scale(HEADER_HEIGHT),
        vec![element(title, scale(MARGIN + 4), scale(12), label_width + scale(120), scale(22), false)],
        true,
    );

    let enabled_text = tr(&app.lang, "Włącz jasność według czasu");
    let enabled_label = create_label(window, page_window, &enabled_text, window.font, false);
    let enabled = unsafe { create_enable(page_window, ID_CURVE_ENABLED) };
    window.controls.push(Control {
        kind: KindUi::Switch {
            button: enabled,
            on: 1,
            off: 0,
            checked: app.settings.time_brightness_curve.enabled,
        },
        code: None,
        label: Some(enabled_label),
    });
    push_row(
        window,
        page,
        scale(ROW_HEIGHT),
        vec![
            element(enabled_label, label_x, scale(10), label_width, scale(20), false),
            element(enabled, control_x, scale(8), scale(SWITCH_WIDTH), scale(SWITCH_HEIGHT), true),
        ],
        false,
    );

    let graph = unsafe {
        let graph = CreateWindowExW(
            0,
            win::wide("BUTTON").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW,
            0,
            0,
            10,
            10,
            page_window,
            ID_CURVE_GRAPH as usize as *mut c_void,
            GetModuleHandleW(ptr::null()),
            ptr::null_mut(),
        );
        SetWindowSubclass(graph, curve_proc, 1, 0);
        graph
    };
    push_row(
        window,
        page,
        scale(GRAPH_HEIGHT + 6),
        vec![element(graph, label_x, scale(6), scale(720), scale(GRAPH_HEIGHT), false)],
        false,
    );

    refresh_ui_at(app, page_window);
}
