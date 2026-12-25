//! Charts, drawn by hand. The numbers are always listed next to them too.
//! `violet` is you and `teal` the industry. The pair was checked for colour-blind separation in both themes.
use super::small;
use super::theme::{Palette, strong};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::Value;

/// A picture still needs words, for screen readers.
fn describe(response: &egui::Response, text: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, text));
}

pub fn meter(ui: &mut Ui, width: f32, value: f64, max: f64, name: &str, color: Color32) {
    let p = Palette::of(ui.visuals());
    let (area, response) = ui.allocate_exact_size(vec2(width.max(10.0), 16.0), Sense::hover());
    let bar = Rect::from_center_size(area.center(), vec2(area.width(), 7.0));
    ui.painter().rect_filled(bar, 3.5, p.border);
    let part = (value / max).clamp(0.0, 1.0) as f32;
    if part > 0.0 {
        let full = Rect::from_min_size(bar.min, vec2((bar.width() * part).max(4.0), bar.height()));
        ui.painter().rect_filled(full, 3.5, color);
    }
    let shown = (value * 100.0).round() / 100.0;
    let text = format!("{name}: {shown} of {max}");
    describe(&response, &text);
    response.on_hover_text(text);
}

fn text(ui: &Ui, at: Pos2, align: Align2, text: &str, color: Color32) {
    ui.painter().text(at, align, text, FontId::proportional(11.5), color);
}

pub fn radar(ui: &mut Ui, items: &[(String, f64)]) {
    let p = Palette::of(ui.visuals());
    let (area, response) = ui.allocate_exact_size(vec2(330.0, 264.0), Sense::hover());
    describe(&response, "Radar chart of the forces");
    let (center, radius) = (area.center(), 92.0);
    let at = |i: usize, value: f64| {
        let angle = (i as f32 / items.len() as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        center + vec2(angle.cos(), angle.sin()) * (value as f32 / 10.0 * radius)
    };
    let ring = |values: &dyn Fn(usize) -> f64| (0..items.len()).map(|i| at(i, values(i))).collect::<Vec<_>>();
    for value in [2.5, 5.0, 7.5, 10.0] {
        ui.painter().add(Shape::closed_line(ring(&|_| value), Stroke::new(1.0, p.border)));
    }
    let own = ring(&|i| items[i].1.clamp(0.0, 10.0));
    // The shape can be hollow, so it is filled as triangles from the middle.
    for i in 0..own.len() {
        let corners = vec![center, own[i], own[(i + 1) % own.len()]];
        ui.painter().add(Shape::convex_polygon(corners, p.violet.gamma_multiply(0.18), Stroke::NONE));
    }
    ui.painter().add(Shape::closed_line(own.clone(), Stroke::new(2.0, p.violet)));
    for (i, (name, value)) in items.iter().enumerate() {
        ui.painter().circle(own[i], 4.5, p.violet, Stroke::new(2.0, p.card));
        let label = at(i, 11.3);
        let side = label.x - center.x;
        let align = match side {
            s if s > 8.0 => Align2::LEFT_CENTER,
            s if s < -8.0 => Align2::RIGHT_CENTER,
            _ => Align2::CENTER_BOTTOM,
        };
        // Side labels start above or below their corner, so the longer ones stay inside.
        let shift = if side.abs() > 8.0 {
            vec2(-side.signum() * 14.0, 9.0 * (label.y - center.y).signum())
        } else {
            vec2(0.0, 0.0)
        };
        text(ui, label + shift, align, name, p.muted);
        let hit = Rect::from_center_size(own[i], vec2(28.0, 28.0));
        ui.interact(hit, response.id.with(i), Sense::hover()).on_hover_text(format!("{name}: {value}/10"));
    }
}

/// Blue Ocean's strategy canvas: what rivals offer against what you would.
pub fn strategy(ui: &mut Ui, factors: &[(String, f64, f64)]) {
    let p = Palette::of(ui.visuals());
    let width = ui.available_width().min(900.0);
    let step = (width - 40.0) / factors.len().max(1) as f32;
    let hover = ui.id().with("strategy hover");
    let shown: Option<usize> = ui.data(|d| d.get_temp(hover));
    ui.horizontal(|ui| {
        for (name, color) in [("You", p.violet), ("Industry today", p.teal)] {
            let (key, _) = ui.allocate_exact_size(vec2(18.0, 14.0), Sense::hover());
            ui.painter().hline(key.x_range(), key.center().y, Stroke::new(2.5, color));
            ui.label(small(name).weak());
        }
        if let Some((name, industry, you)) = shown.and_then(|i| factors.get(i)) {
            ui.label(small(format!("{name}: you {you}, industry {industry}")));
        }
    });
    let (area, response) = ui.allocate_exact_size(vec2(width, 268.0), Sense::hover());
    describe(&response, "Strategy canvas: you against the industry");
    let x = |i: usize| area.left() + 28.0 + step * (i as f32 + 0.5);
    let y = |value: f64| area.top() + 12.0 + (1.0 - value.clamp(0.0, 10.0) as f32 / 10.0) * 196.0;
    for value in [0.0, 5.0, 10.0] {
        ui.painter().hline(area.left() + 28.0..=area.right() - 12.0, y(value), Stroke::new(1.0, p.border));
        text(ui, pos2(area.left() + 20.0, y(value)), Align2::RIGHT_CENTER, &value.to_string(), p.muted);
    }
    let pointer = response.hover_pos().map(|at| ((at.x - area.left() - 28.0) / step) as usize);
    let now = pointer.filter(|i| *i < factors.len());
    if now != shown {
        ui.data_mut(|d| match now {
            Some(i) => drop(d.insert_temp(hover, i)),
            None => d.remove::<usize>(hover),
        });
        ui.ctx().request_repaint();
    }
    if let Some(i) = now {
        ui.painter().vline(x(i), y(10.0)..=y(0.0), Stroke::new(1.0, p.muted.gamma_multiply(0.6)));
    }
    for (color, of) in [(p.teal, 0), (p.violet, 1)] {
        let value = |f: &(String, f64, f64)| if of == 0 { f.1 } else { f.2 };
        let points: Vec<Pos2> = factors.iter().enumerate().map(|(i, f)| pos2(x(i), y(value(f)))).collect();
        ui.painter().add(Shape::line(points.clone(), Stroke::new(2.0, color)));
        for point in points {
            ui.painter().circle(point, 5.0, color, Stroke::new(2.0, p.card));
        }
    }
    for (i, (name, ..)) in factors.iter().enumerate() {
        let mut job =
            egui::text::LayoutJob::simple(name.clone(), FontId::proportional(11.0), p.muted, (step - 6.0).max(20.0));
        job.wrap.max_rows = 3;
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(x(i), y(0.0) + 8.0), galley, p.muted);
    }
}

/// Growth against share. Share is read on a square-root scale, because newcomers all sit near zero.
pub fn bcg(ui: &mut Ui, growth: f64, share: f64) {
    let p = Palette::of(ui.visuals());
    let right = share.clamp(0.0, 1.0).sqrt() as f32;
    let up = (growth.clamp(0.0, 20.0) / 20.0) as f32;
    let names = [["Question mark", "Star"], ["Dog", "Cash cow"]];
    let (row, column) = (usize::from(growth < 10.0), usize::from(right >= 0.5));
    let (area, response) = ui.allocate_exact_size(vec2(310.0, 224.0), Sense::hover());
    let size = area.size() / 2.0;
    for (r, line) in names.iter().enumerate() {
        for (c, name) in line.iter().enumerate() {
            let cell = Rect::from_min_size(area.min + vec2(c as f32 * size.x, r as f32 * size.y), size);
            let on = (r, c) == (row, column);
            let fill = if on { p.violet.gamma_multiply(0.12) } else { Color32::TRANSPARENT };
            ui.painter().rect(cell, 0.0, fill, Stroke::new(1.0, p.border), StrokeKind::Inside);
            let font = if on { strong(12.5) } else { FontId::proportional(12.0) };
            let color = if on { p.text } else { p.muted };
            ui.painter().text(cell.min + vec2(9.0, 7.0), Align2::LEFT_TOP, *name, font, color);
        }
    }
    let inside = area.shrink(12.0);
    let dot = pos2(
        (area.left() + right * area.width()).clamp(inside.left(), inside.right()),
        (area.bottom() - up * area.height()).clamp(inside.top(), inside.bottom()),
    );
    ui.painter().circle(dot, 8.0, p.violet, Stroke::new(2.0, p.card));
    let text = format!("{}: {growth}% growth, relative share {share}", names[row][column]);
    describe(&response, &text);
    response.on_hover_text(text);
    ui.label(small("Up: market growth, 0-20% a year. Right: your share against the biggest rival.").weak());
}

/// (name, value) of every item in a list.
pub fn named(data: &Value, list: &str, key: &str) -> Vec<(String, f64)> {
    let items = data[list].as_array().into_iter().flatten();
    items.map(|i| (i["name"].as_str().unwrap_or_default().into(), i[key].as_f64().unwrap_or(0.0))).collect()
}

fn digits(value: f64) -> String {
    // Three digits say enough about an estimate: 1.23, 12.3, 123.
    let places = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    let text = format!("{value:.places$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').into() } else { text }
}

pub fn money(value: f64) -> String {
    let (size, unit) = match value.abs() {
        v if v >= 1e12 => (1e12, "T"),
        v if v >= 1e9 => (1e9, "B"),
        v if v >= 1e6 => (1e6, "M"),
        v if v >= 1e3 => (1e3, "K"),
        _ => (1.0, ""),
    };
    format!("${}{unit}", digits(value / size))
}

/// Two digits, however small the share is.
pub fn percent(part: f64, whole: f64) -> String {
    let value = part / whole * 100.0;
    if !value.is_finite() || value == 0.0 {
        return "0%".into();
    }
    let places = (1 - value.abs().log10().floor() as i32).max(0) as usize;
    let text = format!("{value:.places$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    format!("{text}%")
}

/// 1200000 as 1,200,000.
pub fn grouped(value: f64) -> String {
    let digits = format!("{value:.0}");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!([money(1.5e9), money(120e6), money(12_340.0), money(0.0)], ["$1.5B", "$120M", "$12.3K", "$0"]);
        assert_eq!([percent(1.0, 4.0), percent(1.0, 3000.0), percent(0.0, 0.0)], ["25%", "0.033%", "0%"]);
        assert_eq!([grouped(1_200_000.0), grouped(999.0), grouped(1000.0)], ["1,200,000", "999", "1,000"]);
    }
}
