//! The tree on the left, and the totals panel.
use super::dialogs::Dialog;
use super::theme::{Palette, color, strong};
use super::{App, FIELD, Mode, Side, charts, icon_button, small, tile, title};
use crate::db::MarketNode;
use crate::tree;
use eframe::egui::{self, Align, Align2, FontId, Layout, Rect, RichText, ScrollArea, Sense, TextEdit, Ui, pos2, vec2};
use egui_phosphor::regular as ph;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
struct Action {
    select: Option<String>,
    edit: Option<String>,
    toggle: Option<String>,
    add: Option<String>,
    delete: Option<String>,
}

/// What every row of the tree needs to know.
struct Rows<'a> {
    children: HashMap<&'a str, Vec<&'a MarketNode>>,
    /// While filtering: the matches and everything above them.
    shown: Option<HashSet<&'a str>>,
    /// Scroll to the selected row.
    reveal: bool,
}

impl App {
    pub(super) fn side_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (tile, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            egui::Image::new(egui::include_image!("../../assets/icon-small.png")).paint_at(ui, tile);
            ui.label(RichText::new("Kervana").font(strong(16.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, false, ph::ARROWS_IN_LINE_VERTICAL, "Close every branch") {
                    self.open.clear();
                }
                if icon_button(ui, false, ph::ARROWS_OUT_LINE_VERTICAL, "Open every branch") {
                    self.open = self.nodes.iter().map(|n| n.id.clone()).collect();
                }
            });
        });
        let filter = TextEdit::singleline(&mut self.filter).hint_text("Filter by name or tag").margin(FIELD);
        let filter = ui.add(filter.desired_width(ui.available_width() - 8.0));
        filter.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Filter"));
        let researched = self.nodes.iter().filter(|n| n.research_status == "complete").count();
        ui.label(small(format!("{} niches, {researched} researched", self.nodes.len())).weak());

        let query = self.filter.trim().to_lowercase();
        let matches = |n: &&MarketNode| {
            n.label.to_lowercase().contains(&query) || n.tags.iter().any(|t| t.to_lowercase().contains(&query))
        };
        // A match keeps everything above it, so it can still be found in its place.
        let shown = (!query.is_empty()).then(|| {
            let found = self.nodes.iter().filter(matches);
            found.flat_map(|n| tree::path_to(&self.nodes, &n.id)).map(|n| n.id.as_str()).collect::<HashSet<_>>()
        });
        let reveal = std::mem::take(&mut self.reveal);
        let rows = Rows { children: tree::children(&self.nodes), shown, reveal };
        let mut action = Action::default();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for root in tree::roots(&self.nodes) {
                self.branch(ui, root, 0, &rows, &mut action);
            }
            if rows.shown.as_ref().is_some_and(|s| s.is_empty()) {
                ui.label(RichText::new("Nothing found").weak());
            }
        });

        if let Some(id) = action.toggle
            && !self.open.remove(&id)
        {
            self.open.insert(id);
        }
        if let Some(id) = action.select.or(action.edit.clone()) {
            self.select(Some(&id));
        }
        if action.edit.is_some() {
            self.set_mode(Mode::Explore);
            self.side = Some(Side::Note);
        }
        if let Some(id) = action.add {
            self.ask_add(Some(id), None);
        }
        if let Some(id) = action.delete {
            self.dialog = Dialog::Delete(vec![id]);
        }
    }

    fn branch(&self, ui: &mut Ui, node: &MarketNode, depth: usize, rows: &Rows, action: &mut Action) {
        // Deeper than any real map: stops a loop in damaged data.
        if rows.shown.as_ref().is_some_and(|s| !s.contains(node.id.as_str())) || depth > 40 {
            return;
        }
        let p = Palette::of(ui.visuals());
        let under = rows.children.get(node.id.as_str());
        let open = rows.shown.is_some() || self.open.contains(&node.id);
        let selected = self.selected.as_ref() == Some(&node.id);
        let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 29.0), Sense::click());
        row.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, &node.label));
        if selected && rows.reveal {
            row.scroll_to_me(None);
        }
        if ui.is_rect_visible(rect) {
            self.row(ui, node, depth, rect, &row, (under.is_some(), open, selected), action, p);
        }
        if row.clicked() {
            action.select = Some(node.id.clone());
        }
        if row.double_clicked() {
            action.edit = Some(node.id.clone());
        }
        row.context_menu(|ui| row_menu(ui, node, action));
        if open {
            for child in under.into_iter().flatten() {
                self.branch(ui, child, depth + 1, rows, action);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        ui: &mut Ui,
        node: &MarketNode,
        depth: usize,
        rect: Rect,
        row: &egui::Response,
        (parent, open, selected): (bool, bool, bool),
        action: &mut Action,
        p: &Palette,
    ) {
        let painter = ui.painter().clone();
        let icon = |at, mark: &str, size, color| {
            painter.text(at, Align2::CENTER_CENTER, mark, FontId::proportional(size), color);
        };
        let hovered = row.contains_pointer();
        if selected {
            painter.rect_filled(rect, 6.0, ui.visuals().selection.bg_fill);
        } else if hovered {
            painter.rect_filled(rect, 6.0, p.border.gamma_multiply(0.5));
        }
        let middle = rect.center().y;
        let left = rect.left() + 4.0 + depth.min(12) as f32 * 13.0;
        if parent {
            let area = Rect::from_center_size(pos2(left + 7.0, middle), vec2(18.0, 24.0));
            let fold = ui.interact(area, row.id.with("fold"), Sense::click());
            let name = format!("{} the branch {}", if open { "Close" } else { "Open" }, node.label);
            fold.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
            icon(area.center(), if open { ph::CARET_DOWN } else { ph::CARET_RIGHT }, 12.0, p.muted);
            if fold.clicked() {
                action.toggle = Some(node.id.clone());
            }
        }
        painter.circle_filled(pos2(left + 22.0, middle), 4.5, color(&node.color));

        let mut right = rect.right() - 6.0;
        let menu = row.id.with("menu");
        if hovered || egui::Popup::is_id_open(ui.ctx(), menu) {
            let area = Rect::from_center_size(pos2(right - 8.0, middle), vec2(22.0, 24.0));
            let more = ui.interact(area, row.id.with("more"), Sense::click());
            let name = format!("More for {}", node.label);
            more.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
            icon(area.center(), ph::DOTS_THREE, 16.0, p.text);
            egui::Popup::menu(&more).id(menu).show(|ui| row_menu(ui, node, action));
            right -= 26.0;
        }
        if let Some(score) = node.validation_score {
            let at = pos2(right, middle);
            right = painter.text(at, Align2::RIGHT_CENTER, score, strong(11.5), p.score(score)).left() - 7.0;
        }
        if parent && !open {
            let (at, count) = (pos2(right, middle), tree::below(&self.nodes, &node.id).len());
            right = painter.text(at, Align2::RIGHT_CENTER, count, FontId::proportional(11.0), p.muted).left() - 7.0;
        }
        if node.research_status != "not-started" {
            painter.circle_filled(pos2(right - 3.0, middle), 3.0, p.status(&node.research_status));
            right -= 12.0;
        }
        let x = left + 32.0;
        let font = if depth == 0 { strong(13.5) } else { FontId::proportional(13.5) };
        let mut job = egui::text::LayoutJob::simple(node.label.clone(), font, p.text, (right - x).max(10.0));
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = painter.layout_job(job);
        painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, p.text);
    }

    pub(super) fn stats_panel(&mut self, ui: &mut Ui) {
        let p = Palette::of(ui.visuals());
        let s = tree::stats(&self.nodes);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            ui.label(RichText::new("Totals").font(strong(17.0)));
            let average = if s.scored > 0 { format!("{:.0}", s.average) } else { "–".into() };
            let tiles = [
                (self.nodes.len().to_string(), format!("niches, {} levels deep", s.depth)),
                (format!("{:.0}%", s.coverage * 100.0), "fully researched".into()),
                (average, format!("average validation, {} scored", s.scored)),
                (s.pains.to_string(), format!("pain points, {} audiences", s.audiences)),
            ];
            for pair in tiles.chunks(2) {
                ui.columns(2, |columns| {
                    for (ui, (number, text)) in columns.iter_mut().zip(pair) {
                        tile(ui, |ui| {
                            ui.label(RichText::new(number).font(strong(24.0)));
                            ui.label(small(text).weak());
                        });
                    }
                });
            }
            let count = |map: &BTreeMap<String, usize>, key: &str| map.get(key).copied().unwrap_or(0);
            let levels = tree::LEVELS.map(|l| (tree::level_name(l), count(&s.levels, l)));
            let status = super::note::STATUS.map(|(key, name)| (name, count(&s.status, key)));
            let competition = [("low", "Low"), ("medium", "Medium"), ("high", "High"), ("unknown", "Not set")];
            let competition = competition.map(|(key, name)| (name, count(&s.competition, key)));
            let groups: [(&str, &[(&str, usize)]); 3] =
                [("By level", &levels), ("Research", &status), ("Competition", &competition)];
            for (name, rows) in groups {
                ui.add_space(8.0);
                title(ui, name);
                for (name, n) in rows {
                    ui.horizontal(|ui| {
                        ui.allocate_ui(vec2(92.0, 18.0), |ui| {
                            ui.set_width(92.0);
                            ui.label(small(*name));
                        });
                        let width = ui.available_width() - 40.0;
                        charts::meter(ui, width, *n as f64, self.nodes.len().max(1) as f64, name, p.violet);
                        ui.label(small(n.to_string()));
                    });
                }
            }
            if !s.tags.is_empty() {
                ui.add_space(8.0);
                title(ui, &format!("{} tags", s.tags.len()));
                ui.horizontal_wrapped(|ui| {
                    for tag in &s.tags {
                        if ui.small_button(tag).on_hover_text("Show niches with this tag").clicked() {
                            self.filter = tag.clone();
                            self.sidebar = true;
                        }
                    }
                });
            }
        });
    }
}

fn row_menu(ui: &mut Ui, node: &MarketNode, action: &mut Action) {
    ui.set_min_width(170.0);
    if ui.button(format!("{}  Edit", ph::NOTE_PENCIL)).clicked() {
        action.edit = Some(node.id.clone());
    }
    if ui.button(format!("{}  Add a niche under it", ph::PLUS)).clicked() {
        action.add = Some(node.id.clone());
    }
    let red = Palette::of(ui.visuals()).red;
    if ui.button(RichText::new(format!("{}  Delete", ph::TRASH)).color(red)).clicked() {
        action.delete = Some(node.id.clone());
    }
}
