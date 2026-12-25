//! The window has no title bar from the system: the top bar moves it, and draws minimize, maximize and close itself.
use super::theme::Palette;
use eframe::egui::{
    self, Color32, CursorIcon, Id, Order, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Ui, ViewportCommand, pos2,
    vec2,
};

/// Height of the top bar.
pub const BAR: f32 = 50.0;
/// The room the three buttons need at the right end of the top bar.
pub const BUTTONS: f32 = 3.0 * WIDTH;
const WIDTH: f32 = 46.0;
/// How far from the edge the window can be resized. Corners reach a little further.
const EDGE: f32 = 5.0;
const CORNER: f32 = 10.0;

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// The top bar moves the window. Not `click_and_drag()`: that also takes the keyboard's focus, with nothing to show.
/// Call it before anything else in the bar, so buttons and fields there stay on top.
pub fn move_by(ui: &Ui) {
    let ctx = ui.ctx();
    let window = ctx.content_rect();
    let bar = Rect::from_min_size(window.min, vec2(window.width(), BAR));
    let response = ui.interact(bar, Id::new("move window").with(ui.layer_id()), Sense::CLICK | Sense::DRAG);
    if response.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// The buttons and the edges. They are above everything, so an open dialog can't keep the window from being moved or
/// closed. `alone`: the top bar can't be reached now, so this moves the window too.
pub fn show(ctx: &egui::Context, alone: bool) {
    let window = ctx.content_rect();
    let width = if alone { window.width() } else { BUTTONS };
    let area = egui::Area::new(Id::new(("window buttons", alone))).order(Order::Tooltip).constrain(false);
    area.fixed_pos(pos2(window.right() - width, window.top())).show(ctx, |ui| {
        ui.set_clip_rect(window);
        if alone {
            move_by(ui);
        }
        let big = maximized(ctx);
        for (i, name) in ["Minimize", if big { "Restore" } else { "Maximize" }, "Close window"].into_iter().enumerate()
        {
            let left = window.right() - BUTTONS + i as f32 * WIDTH;
            let rect = Rect::from_min_size(pos2(left, window.top()), vec2(WIDTH, BAR));
            let response = ui.allocate_rect(rect, Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            let p = Palette::of(ui.visuals());
            let on = response.hovered() || response.has_focus();
            let mut color = if on || alone { p.text } else { p.muted };
            if on {
                let red = Color32::from_rgb(0xC4, 0x2B, 0x1C);
                let mut fill = if i == 2 { red } else { p.text.gamma_multiply(0.09) };
                if response.is_pointer_button_down_on() {
                    fill = fill.gamma_multiply(0.75);
                }
                ui.painter().rect_filled(rect, 0.0, fill);
                if i == 2 {
                    color = Color32::WHITE;
                }
            }
            mark(ui, i, big, rect, Stroke::new(1.0, color));
            if response.clicked() {
                ctx.send_viewport_cmd(match i {
                    0 => ViewportCommand::Minimized(true),
                    1 => ViewportCommand::Maximized(!big),
                    _ => ViewportCommand::Close,
                });
            }
        }
    });
    if !maximized(ctx) {
        edges(ctx, window);
    }
}

/// Drawn, not letters from a font, so the lines are as thin as the system's own.
fn mark(ui: &Ui, button: usize, big: bool, rect: Rect, stroke: Stroke) {
    let square = Rect::from_center_size(rect.center(), vec2(10.0, 10.0));
    let painter = ui.painter();
    match button {
        0 => {
            painter.line_segment([square.left_center(), square.right_center()], stroke);
        }
        1 if big => {
            let front = Rect::from_min_max(square.min + vec2(0.0, 2.0), square.max - vec2(2.0, 0.0));
            painter.rect_stroke(front, 1.0, stroke, StrokeKind::Middle);
            let (top, right) = (square.top(), square.right());
            painter.line(
                vec![pos2(square.left() + 2.5, top), pos2(right, top), pos2(right, square.bottom() - 2.5)],
                stroke,
            );
        }
        1 => {
            painter.rect_stroke(square, 1.0, stroke, StrokeKind::Middle);
        }
        _ => {
            painter.line_segment([square.left_top(), square.right_bottom()], stroke);
            painter.line_segment([square.right_top(), square.left_bottom()], stroke);
        }
    }
}

fn edges(ctx: &egui::Context, w: Rect) {
    use ResizeDirection::*;
    let (l, t, r, b) = (w.left(), w.top(), w.right(), w.bottom());
    let at = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    for (name, direction, cursor, rect) in [
        ("n", North, CursorIcon::ResizeVertical, at(l + CORNER, t, r - CORNER, t + EDGE)),
        ("s", South, CursorIcon::ResizeVertical, at(l + CORNER, b - EDGE, r - CORNER, b)),
        ("w", West, CursorIcon::ResizeHorizontal, at(l, t + CORNER, l + EDGE, b - CORNER)),
        ("e", East, CursorIcon::ResizeHorizontal, at(r - EDGE, t + CORNER, r, b - CORNER)),
        ("nw", NorthWest, CursorIcon::ResizeNwSe, at(l, t, l + CORNER, t + CORNER)),
        ("se", SouthEast, CursorIcon::ResizeNwSe, at(r - CORNER, b - CORNER, r, b)),
        ("ne", NorthEast, CursorIcon::ResizeNeSw, at(r - CORNER, t, r, t + CORNER)),
        ("sw", SouthWest, CursorIcon::ResizeNeSw, at(l, b - CORNER, l + CORNER, b)),
    ] {
        let area = egui::Area::new(Id::new(("window edge", name))).order(Order::Debug).constrain(false);
        let response = area.fixed_pos(rect.min).show(ctx, |ui| ui.allocate_rect(rect, Sense::DRAG)).inner;
        if response.on_hover_cursor(cursor).is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
    // Windows draws a line and a shadow around the window, Linux doesn't.
    if cfg!(not(windows)) {
        let line = Stroke::new(1.0, Palette::of(&ctx.global_style().visuals).border);
        let layer = egui::LayerId::new(Order::Debug, Id::new("window line"));
        ctx.layer_painter(layer).rect_stroke(w, 0.0, line, StrokeKind::Inside);
    }
}
