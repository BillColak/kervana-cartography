//! The map: draws the niches as cards and turns pointer input into moves, links and selections.
use super::dialogs::Dialog;
use super::theme::{Palette, color, strong};
use super::{App, Job, Mode, Side, icon_button, primary, small};
use crate::db::{self, CreateNodeInput, MarketNode, UpdateNodeInput};
use crate::notes;
use crate::tree::{self, Band};
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Frame, Galley, Painter, PointerButton, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use egui_phosphor::regular as ph;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const WIDTH: f32 = 240.0;
const PAD: f32 = 14.0;
const SNAP: f64 = 20.0;

pub const COLORS: [(&str, &str); 7] = [
    ("Blue", "#3b82f6"),
    ("Cyan", "#06B6D4"),
    ("Green", "#10b981"),
    ("Yellow", "#eab308"),
    ("Purple", "#A855F7"),
    ("Red", "#EF4444"),
    ("Gray", "#6B7280"),
];

/// Where the map is looking. Screen = origin + pan + world × zoom.
pub struct View {
    pub pan: Vec2,
    pub zoom: f32,
    pub origin: Pos2,
    pub size: Vec2,
    /// Fit the whole map on the next frame.
    pub fit: bool,
    /// Bring this niche into view on the next frame.
    pub center: Option<String>,
}

impl Default for View {
    fn default() -> Self {
        Self { pan: Vec2::ZERO, zoom: 1.0, origin: Pos2::ZERO, size: Vec2::ZERO, fit: true, center: None }
    }
}

impl View {
    pub fn screen(&self, world: Pos2) -> Pos2 {
        self.origin + self.pan + world.to_vec2() * self.zoom
    }
    pub fn world(&self, screen: Pos2) -> Pos2 {
        ((screen - self.origin - self.pan) / self.zoom).to_pos2()
    }
    fn screen_rect(&self, world: Rect) -> Rect {
        Rect::from_min_max(self.screen(world.min), self.screen(world.max))
    }
    fn look_at(&mut self, area: Rect) {
        let room = self.size - vec2(70.0, 110.0);
        self.zoom = (room.x / area.width()).min(room.y / area.height()).clamp(0.05, 1.1);
        self.pan = self.size / 2.0 - area.center().to_vec2() * self.zoom;
    }
    fn zoom_by(&mut self, factor: f32, around: Pos2) {
        let world = self.world(around);
        self.zoom = (self.zoom * factor).clamp(0.05, 3.0);
        self.pan = around - self.origin - world.to_vec2() * self.zoom;
    }
}

/// How big a card is and how many lines its texts take, at full size.
#[derive(Clone, Copy)]
pub struct Card {
    pub size: Vec2,
    title: usize,
    preview: usize,
}

#[derive(Default)]
pub enum Drag {
    #[default]
    None,
    Pan,
    /// Where the pointer started, and the niches with their places at that moment.
    Cards(Pos2, Vec<(String, f64, f64)>),
    /// From this niche. The other end becomes the child when dragging from the right side, the parent from the left.
    Link(String, bool),
    Select(Pos2),
}

enum Hit {
    /// Niche, and whether it is the right-hand dot.
    Dot(String, bool),
    Fold(String),
    Card(String),
    Nothing,
}

fn job(text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> LayoutJob {
    let mut job = LayoutJob::simple(text.into(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job
}

/// Draws text that is cut off with … instead of running over, and returns its size.
fn label(painter: &Painter, at: Pos2, job: LayoutJob) -> Arc<Galley> {
    let galley = painter.layout_job(job);
    painter.galley(at, galley.clone(), Color32::PLACEHOLDER);
    galley
}

fn curve(from: Pos2, to: Pos2) -> [Pos2; 4] {
    let reach = ((to.x - from.x).abs() / 2.0).clamp(20.0, 160.0);
    [from, from + vec2(reach, 0.0), to - vec2(reach, 0.0), to]
}

/// Between two cards, along the sides that face each other.
fn link(from: Rect, to: Rect) -> [Pos2; 4] {
    if to.left() >= from.right() {
        return curve(from.right_center(), to.left_center());
    }
    if to.right() <= from.left() {
        let [a, b, c, d] = curve(to.right_center(), from.left_center());
        return [d, c, b, a];
    }
    let down = to.center().y >= from.center().y;
    let (a, b) = if down { (from.center_bottom(), to.center_top()) } else { (from.center_top(), to.center_bottom()) };
    let reach = vec2(0.0, (b.y - a.y) / 2.0);
    [a, a + reach, b - reach, b]
}

fn line(points: [Pos2; 4], stroke: Stroke) -> CubicBezierShape {
    CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke)
}

fn badges(node: &MarketNode) -> Vec<String> {
    let mut badges = vec![];
    if !node.tags.is_empty() {
        badges.push(format!("{} {}", ph::TAG, node.tags.len()));
    }
    if !node.pain_points.is_empty() {
        badges.push(format!("{} {}", ph::WARNING_CIRCLE, node.pain_points.len()));
    }
    badges.extend(node.competition.as_ref().map(|c| format!("{c} competition")));
    badges
}

impl App {
    /// Works out the size of cards that are new or changed.
    pub(super) fn measure(&mut self, ctx: &egui::Context) {
        for node in &self.nodes {
            if self.cards.contains_key(&node.id) {
                continue;
            }
            let rows = |text: &str, font, width| {
                let job = job(text, font, Color32::WHITE, width, 2);
                ctx.fonts_mut(|f| f.layout_job(job)).rows.len()
            };
            let title = rows(&node.label, strong(14.5), WIDTH - 2.0 * PAD - 20.0);
            let text = notes::preview(&node.markdown);
            let preview = match text.is_empty() {
                true => 0,
                false => rows(&text, FontId::proportional(11.5), WIDTH - 2.0 * PAD),
            };
            let mut height = PAD + title as f32 * 19.0 + 18.0 + PAD - 2.0;
            height += if node.validation_score.is_some() { 12.0 } else { 0.0 };
            height += if preview > 0 { 5.0 + preview as f32 * 15.0 } else { 0.0 };
            height += if badges(node).is_empty() { 0.0 } else { 26.0 };
            self.cards.insert(node.id.clone(), Card { size: vec2(WIDTH, height), title, preview });
        }
    }

    pub fn rect(&self, node: &MarketNode) -> Rect {
        let size = self.cards.get(&node.id).map_or(vec2(WIDTH, 80.0), |c| c.size);
        Rect::from_min_size(pos2(node.x as f32, node.y as f32), size)
    }

    fn hit(&self, at: Pos2, hidden: &HashMap<String, String>, parents: &HashSet<&String>) -> Hit {
        let near = 10.0 / self.view.zoom.min(1.0);
        for node in self.nodes.iter().rev().filter(|n| !hidden.contains_key(&n.id)) {
            let rect = self.rect(node);
            let id = || node.id.clone();
            if parents.contains(&node.id) && fold_button(rect).expand(3.0).contains(at) {
                return Hit::Fold(id());
            }
            for (dot, right) in [(rect.right_center(), true), (rect.left_center(), false)] {
                if dot.distance(at) < near {
                    return Hit::Dot(id(), right);
                }
            }
            if rect.contains(at) {
                return Hit::Card(id());
            }
        }
        Hit::Nothing
    }

    pub(super) fn map(&mut self, ui: &mut Ui) {
        let p = Palette::of(ui.visuals());
        self.measure(ui.ctx());
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        self.view.origin = response.rect.min;
        self.view.size = response.rect.size();
        let hidden = tree::folded_into(&self.nodes);
        self.look(&hidden);
        self.navigate(ui, &response);
        self.pointer(ui, &response, &hidden);
        self.draw(ui, &painter, response.rect, &hidden, p);
        response.context_menu(|ui| self.menu(ui));
        self.overlay(ui, p);
        if self.nodes.is_empty() {
            let area = Rect::from_center_size(response.rect.center(), vec2(320.0, 120.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("The map is empty").font(strong(17.0)));
                    ui.label(RichText::new("Start with a broad market and work down to a niche.").color(p.muted));
                    if ui.add(primary("Add your first market")).clicked() {
                        self.ask_add(None, None);
                    }
                });
            });
        }
    }

    /// Fits the map or centres a niche, when something asked for it.
    fn look(&mut self, hidden: &HashMap<String, String>) {
        if let Some(id) = self.view.center.take()
            && let Some(node) = self.node(hidden.get(&id).unwrap_or(&id))
        {
            let center = self.rect(node).center();
            self.view.zoom = self.view.zoom.max(0.8);
            self.view.pan = self.view.size / 2.0 - center.to_vec2() * self.view.zoom;
            self.view.fit = false;
        }
        if std::mem::take(&mut self.view.fit) {
            let shown = self.nodes.iter().filter(|n| !hidden.contains_key(&n.id));
            if let Some(area) = shown.map(|n| self.rect(n)).reduce(|a, b| a.union(b)) {
                self.view.look_at(area);
            }
        }
    }

    fn navigate(&mut self, ui: &Ui, response: &egui::Response) {
        let Some(at) = response.hover_pos() else {
            return;
        };
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
        if zoom != 1.0 {
            self.view.zoom_by(zoom, at);
        } else {
            self.view.pan += scroll;
        }
    }

    fn pointer(&mut self, ui: &Ui, response: &egui::Response, hidden: &HashMap<String, String>) {
        let nodes = self.nodes.clone();
        let parents: HashSet<&String> = nodes.iter().filter_map(|n| n.parent_id.as_ref()).collect();
        let (shift, space) = ui.input(|i| (i.modifiers.shift || i.modifiers.command, i.key_down(egui::Key::Space)));
        let at = ui.ctx().pointer_interact_pos().map(|p| self.view.world(p));

        if let Some(at) = at.filter(|_| response.clicked()) {
            match self.hit(at, hidden, &parents) {
                Hit::Fold(id) => self.fold(&id),
                Hit::Card(id) | Hit::Dot(id, _) if shift => {
                    if !self.marked.remove(&id) {
                        self.marked.insert(id);
                    }
                }
                Hit::Card(id) | Hit::Dot(id, _) => {
                    self.pick(Some(&id));
                }
                Hit::Nothing => {
                    self.pick(None);
                }
            }
        }
        if let Some(at) = at.filter(|_| response.double_clicked())
            && let Hit::Card(_) = self.hit(at, hidden, &parents)
        {
            self.side = Some(Side::Note);
        }
        if let Some(at) = at.filter(|_| response.secondary_clicked()) {
            let id = match self.hit(at, hidden, &parents) {
                Hit::Card(id) | Hit::Dot(id, _) | Hit::Fold(id) => Some(id),
                Hit::Nothing => None,
            };
            // Without its niche selected the menu would work on another one.
            if id.is_none() || self.pick(id.as_deref()) {
                self.menu = (id, at);
            }
        }

        if response.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin());
            let at = origin.map_or(Pos2::ZERO, |p| self.view.world(p));
            self.drag = match self.hit(at, hidden, &parents) {
                _ if space || !response.drag_started_by(PointerButton::Primary) => Drag::Pan,
                Hit::Dot(id, right) => Drag::Link(id, right),
                Hit::Card(id) | Hit::Fold(id) => {
                    if !self.marked.contains(&id) && !self.pick(Some(&id)) {
                        return;
                    }
                    // A folded niche takes its hidden branch along.
                    let moves = |n: &&MarketNode| {
                        self.marked.contains(&n.id) || hidden.get(&n.id).is_some_and(|into| self.marked.contains(into))
                    };
                    Drag::Cards(at, nodes.iter().filter(moves).map(|n| (n.id.clone(), n.x, n.y)).collect())
                }
                Hit::Nothing => Drag::Select(at),
            };
        }
        if response.dragged() {
            match (&self.drag, at) {
                (Drag::Pan, _) => self.view.pan += response.drag_delta(),
                (Drag::Cards(from, cards), Some(at)) => {
                    let by = at - *from;
                    // The first card lands on the grid and the others keep their distance to it.
                    let snap = |start: f64, by: f32| match self.snap {
                        true => ((start + by as f64) / SNAP).round() * SNAP - start,
                        false => by as f64,
                    };
                    let (x, y) = cards.first().map_or((0.0, 0.0), |c| (snap(c.1, by.x), snap(c.2, by.y)));
                    let starts: HashMap<&String, (f64, f64)> = cards.iter().map(|c| (&c.0, (c.1, c.2))).collect();
                    for node in &mut self.nodes {
                        if let Some(start) = starts.get(&node.id) {
                            (node.x, node.y) = (start.0 + x, start.1 + y);
                        }
                    }
                }
                (Drag::Select(from), Some(at)) => {
                    let area = Rect::from_two_pos(*from, at);
                    let inside = |n: &&MarketNode| !hidden.contains_key(&n.id) && area.intersects(self.rect(n));
                    self.marked = nodes.iter().filter(inside).map(|n| n.id.clone()).collect();
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            match (std::mem::take(&mut self.drag), at) {
                (Drag::Cards(_, cards), _) => {
                    let ids: HashSet<&String> = cards.iter().map(|c| &c.0).collect();
                    let moved = self.nodes.iter().filter(|n| ids.contains(&n.id));
                    self.move_to(moved.map(|n| (n.id.clone(), n.x, n.y)).collect());
                }
                (Drag::Link(id, right), Some(at)) => {
                    // Anywhere on the other card will do.
                    let other = match self.hit(at, hidden, &parents) {
                        Hit::Card(other) | Hit::Dot(other, _) | Hit::Fold(other) if other != id => other,
                        _ => return,
                    };
                    let (parent, child) = if right { (id, other) } else { (other, id) };
                    self.connect(&parent, &child);
                }
                (Drag::Select(_), _) => {
                    let only = self.marked.iter().next().cloned().filter(|_| self.marked.len() == 1);
                    let marked = self.marked.clone();
                    self.pick(only.as_deref());
                    self.marked = marked;
                }
                _ => {}
            }
        }

        let Some(at) = at.filter(|_| response.contains_pointer()) else {
            return;
        };
        let over = self.hit(at, hidden, &parents);
        ui.ctx().set_cursor_icon(match (&self.drag, &over) {
            (Drag::Pan | Drag::Cards(..), _) => CursorIcon::Grabbing,
            (Drag::Link(..), _) | (_, Hit::Dot(..)) => CursorIcon::Crosshair,
            (_, Hit::Card(_) | Hit::Fold(_)) => CursorIcon::PointingHand,
            _ => CursorIcon::Default,
        });
        if let (Drag::None, Hit::Card(id)) = (&self.drag, &over)
            && let Some(node) = self.node(id)
            && !response.context_menu_opened()
        {
            response.clone().on_hover_ui_at_pointer(|ui| tooltip(ui, node));
        }
    }

    /// Puts a niche under another one.
    fn connect(&mut self, parent: &str, child: &str) {
        let color = self.node(parent).map(|n| n.color.clone()).unwrap_or_default();
        let result = db::create_edge(&self.conn(), parent, child, &color);
        self.check("Not connected", result);
        self.reload();
    }

    fn fold(&mut self, id: &str) {
        let collapsed = self.node(id).is_some_and(|n| n.collapsed);
        self.change(id, UpdateNodeInput { collapsed: Some(!collapsed), ..Default::default() });
    }

    fn draw(&self, ui: &Ui, painter: &Painter, area: Rect, hidden: &HashMap<String, String>, p: &Palette) {
        let (view, z) = (&self.view, self.view.zoom);
        painter.rect_filled(area, 0.0, p.canvas);
        let mut step = SNAP as f32 * z;
        while step < 14.0 {
            step *= 2.0;
        }
        let mut y = area.top() + view.pan.y.rem_euclid(step);
        while y < area.bottom() {
            let mut x = area.left() + view.pan.x.rem_euclid(step);
            while x < area.right() {
                painter.rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.4)), 0.0, p.dots);
                x += step;
            }
            y += step;
        }

        let by_id: HashMap<&str, &MarketNode> = self.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        for edge in self.edges.iter().filter(|e| !hidden.contains_key(&e.target_id)) {
            if let (Some(from), Some(to)) = (by_id.get(edge.source_id.as_str()), by_id.get(edge.target_id.as_str())) {
                let ends = link(self.rect(from), self.rect(to));
                let on = self.selected.as_ref().is_some_and(|s| *s == edge.source_id || *s == edge.target_id);
                let tint = color(&edge.color).gamma_multiply(if on { 1.0 } else { 0.6 });
                painter.add(line(ends.map(|e| view.screen(e)), Stroke::new(2.0 * z.clamp(0.5, 1.3), tint)));
            }
        }
        for node in self.nodes.iter().filter(|n| !hidden.contains_key(&n.id)) {
            let rect = view.screen_rect(self.rect(node));
            if area.intersects(rect.expand(16.0)) {
                self.card(ui, painter, node, rect, hidden, p);
            }
        }
        if z < 0.3 {
            // From far away only the big markets keep a name, at a size that can be read.
            let mut taken = vec![];
            for level in ["core-market", "submarket"] {
                for node in self.nodes.iter().filter(|n| n.level == level && !hidden.contains_key(&n.id)) {
                    self.sign(painter, node, &mut taken, p);
                }
            }
        }

        let Some(at) = ui.ctx().pointer_interact_pos() else {
            return;
        };
        match &self.drag {
            Drag::Link(id, right) => {
                if let Some(node) = by_id.get(id.as_str()) {
                    let rect = view.screen_rect(self.rect(node));
                    let ends = if *right { curve(rect.right_center(), at) } else { curve(at, rect.left_center()) };
                    painter.add(line(ends, Stroke::new(2.5, p.violet)));
                    painter.circle_filled(at, 5.0, p.violet);
                }
            }
            Drag::Select(from) => {
                let area = Rect::from_two_pos(view.screen(*from), at);
                let fill = p.violet.gamma_multiply(0.12);
                painter.rect(area, 3.0, fill, Stroke::new(1.0, p.violet), StrokeKind::Inside);
            }
            _ => {}
        }
    }

    /// The name of a market next to its card, unless another name is there already.
    fn sign(&self, painter: &Painter, node: &MarketNode, taken: &mut Vec<Rect>, p: &Palette) {
        let big = node.level == "core-market";
        let font = if big { strong(15.0) } else { strong(12.0) };
        let galley = painter.layout_no_wrap(node.label.clone(), font, if big { p.text } else { p.muted });
        let rect = self.view.screen_rect(self.rect(node));
        let place = Align2::RIGHT_CENTER.anchor_size(rect.left_center() - vec2(7.0, 0.0), galley.size());
        if taken.iter().any(|t| t.intersects(place)) {
            return;
        }
        taken.push(place);
        painter.rect_filled(place.expand2(vec2(4.0, 1.0)), 4.0, p.canvas.gamma_multiply(0.85));
        painter.galley(place.min, galley, p.text);
    }

    fn card(
        &self,
        ui: &Ui,
        painter: &Painter,
        node: &MarketNode,
        rect: Rect,
        hidden: &HashMap<String, String>,
        p: &Palette,
    ) {
        let z = self.view.zoom;
        let tint = color(&node.color);
        let marked = self.marked.contains(&node.id);
        if marked {
            let glow = Stroke::new(3.0, p.violet.gamma_multiply(0.75));
            painter.rect_stroke(rect.expand(3.0), 14.0 * z, glow, StrokeKind::Outside);
        }
        painter.rect(rect, 11.0 * z, p.card, Stroke::new(1.5, tint), StrokeKind::Inside);
        // Too small to read: only the shapes are left.
        if z < 0.16 {
            painter.rect_filled(rect.shrink(4.0 * z), 8.0 * z, tint.gamma_multiply(0.35));
            return;
        }
        let card = self.cards.get(&node.id).copied().unwrap_or(Card { size: rect.size() / z, title: 1, preview: 0 });
        let left = rect.left() + PAD * z;
        let width = rect.width() - 2.0 * PAD * z;
        let mut y = rect.top() + PAD * z - 2.0 * z;

        let mark = pos2(rect.right() - PAD * z - 4.0 * z, y + 10.0 * z);
        if self.researching(&node.id).is_some() {
            egui::Spinner::new().paint_at(ui, Rect::from_center_size(mark, Vec2::splat(13.0 * z)));
        } else {
            painter.circle_filled(mark, 4.0 * z, p.status(&node.research_status));
        }
        label(painter, pos2(left, y), job(&node.label, strong(14.5 * z), p.text, width - 20.0 * z, card.title));
        y += (card.title as f32 * 19.0 + 3.0) * z;

        let tiny = FontId::proportional(10.0 * z);
        let level = tree::level_name(&node.level).to_uppercase();
        label(painter, pos2(left, y), job(&level, tiny, p.muted, width, 1));
        if let Some(fit) = node.fit_score {
            let color = p.band(Band::of(fit, node.fit_basis));
            let at = pos2(rect.right() - PAD * z, y - 1.0 * z);
            painter.text(at, Align2::RIGHT_TOP, format!("Fit {fit}"), strong(11.5 * z), color);
        }
        y += 18.0 * z;
        if let Some(score) = node.validation_score {
            let bar = Rect::from_min_size(pos2(left, y), vec2(width, 5.0 * z));
            painter.rect_filled(bar, 2.5 * z, p.border);
            let part = Rect::from_min_size(bar.min, vec2(width * (score / 100.0).clamp(0.0, 1.0) as f32, bar.height()));
            painter.rect_filled(part, 2.5 * z, p.score(score));
            y += 12.0 * z;
        }
        if card.preview > 0 {
            y += 2.0 * z;
            let text = notes::preview(&node.markdown);
            let font = FontId::proportional(11.5 * z);
            label(painter, pos2(left, y), job(&text, font, p.muted, width, card.preview));
            y += (card.preview as f32 * 15.0 + 3.0) * z;
        }
        let mut x = left;
        y += 4.0 * z;
        for text in badges(node) {
            let job = job(&text, FontId::proportional(10.5 * z), p.muted, width, 1);
            let galley = painter.layout_job(job);
            let badge = Rect::from_min_size(pos2(x, y), galley.size() + vec2(12.0, 5.0) * z);
            painter.rect_filled(badge, 5.0 * z, p.border.gamma_multiply(0.6));
            painter.galley(badge.min + vec2(6.0, 2.5) * z, galley, p.muted);
            x = badge.right() + 5.0 * z;
        }

        for at in [rect.left_center(), rect.right_center()] {
            painter.circle(at, 4.5 * z.clamp(0.6, 1.3), p.card, Stroke::new(1.5, tint));
        }
        if self.nodes.iter().any(|n| n.parent_id.as_ref() == Some(&node.id)) {
            let button = self.view.screen_rect(fold_button(self.rect(node)));
            let count = hidden.values().filter(|into| **into == node.id).count();
            let text = if node.collapsed { format!("+{count}") } else { ph::MINUS.into() };
            let (fill, ink) = if node.collapsed { (tint, Color32::WHITE) } else { (p.card, p.muted) };
            painter.rect(button, button.height() / 2.0, fill, Stroke::new(1.0, tint), StrokeKind::Inside);
            painter.text(button.center(), Align2::CENTER_CENTER, text, strong(11.0 * z), ink);
        }
    }

    /// Controls that float over the map.
    fn overlay(&mut self, ui: &mut Ui, p: &Palette) {
        let area = Rect::from_min_size(self.view.origin, self.view.size).shrink(14.0);
        let float = Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).corner_radius(10).inner_margin(4);
        let place = egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Max));
        ui.scope_builder(place, |ui| {
            float.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let middle = self.view.origin + self.view.size / 2.0;
                    if icon_button(ui, false, ph::MINUS, "Zoom out") {
                        self.view.zoom_by(0.8, middle);
                    }
                    ui.label(small(format!("{:.0}%", self.view.zoom * 100.0)));
                    if icon_button(ui, false, ph::PLUS, "Zoom in") {
                        self.view.zoom_by(1.25, middle);
                    }
                    if icon_button(ui, self.snap, ph::DOTS_NINE, "Line up cards with the grid") {
                        self.snap = !self.snap;
                    }
                });
            });
        });
    }

    fn menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(190.0);
        let ctx = ui.ctx().clone();
        let (id, at) = self.menu.clone();
        let Some(node) = id.and_then(|id| self.node(&id).cloned()) else {
            if ui.button(format!("{}  Add a niche here", ph::PLUS)).clicked() {
                self.ask_add(None, Some((at.x as f64, at.y as f64)));
            }
            if ui.button(format!("{}  Fit the map", ph::CORNERS_OUT)).clicked() {
                self.view.fit = true;
            }
            return;
        };
        let id = node.id.as_str();
        if ui.button(format!("{}  Edit", ph::NOTE_PENCIL)).clicked() {
            self.side = Some(Side::Note);
        }
        if ui.button(format!("{}  Add a niche under it", ph::PLUS)).clicked() {
            self.ask_add(Some(node.id.clone()), None);
        }
        if ui.button(format!("{}  Duplicate", ph::COPY)).clicked() {
            self.duplicate(&node);
        }
        if self.nodes.iter().any(|n| n.parent_id.as_deref() == Some(id)) {
            let name = if node.collapsed { "Unfold branch" } else { "Fold branch" };
            if ui.button(format!("{}  {name}", ph::TREE_STRUCTURE)).clicked() {
                self.fold(id);
            }
        }
        ui.separator();
        let busy = self.researching(id).is_some();
        for (kind, mark, name) in [
            ("EXPAND", ph::GIT_BRANCH, "Suggest sub-niches"),
            ("PAIN_POINTS", ph::WARNING_CIRCLE, "Find pain points"),
            ("VALIDATE", ph::CHECK_CIRCLE, "Validate niche"),
        ] {
            if ui.add_enabled(!busy, egui::Button::new(format!("{mark}  {name}"))).clicked() {
                self.research_tab = kind;
                self.side = Some(Side::Research);
                self.start(&ctx, Job::Research(id.into(), kind));
            }
        }
        if ui.button(format!("{}  Find similar niches", ph::GRAPH)).clicked() {
            self.start(&ctx, Job::Similar(id.into()));
        }
        ui.separator();
        if ui.button(format!("{}  Evaluate fit", ph::SCALES)).clicked() {
            self.set_mode(Mode::Evaluate);
        }
        if ui.button(format!("{}  Plan the 24 steps", ph::LIST_CHECKS)).clicked() {
            self.set_mode(Mode::Execute);
        }
        ui.separator();
        ui.menu_button(format!("{}  Colour", ph::PALETTE), |ui| {
            for (name, value) in COLORS {
                let dot = RichText::new(ph::SQUARE).color(color(value));
                if ui.add(egui::Button::new((dot, name))).clicked() {
                    self.change(id, UpdateNodeInput { color: Some(value.into()), ..Default::default() });
                }
            }
        });
        ui.menu_button(format!("{}  Research status", ph::FLAG), |ui| {
            for (value, name) in super::note::STATUS {
                if ui.button(name).clicked() {
                    self.change(id, UpdateNodeInput { research_status: Some(value.into()), ..Default::default() });
                }
            }
        });
        if let Some(edge) = self.edges.iter().find(|e| e.target_id == id).cloned() {
            let parent = self.node(&edge.source_id).map_or("its parent", |n| &n.label).to_string();
            let button = egui::Button::new(format!("{}  Take out of {parent}", ph::LINK_BREAK)).truncate();
            if ui.add(button).clicked() {
                let result = db::delete_edge(&self.conn(), &edge.id);
                self.check("Not changed", result);
                self.reload();
            }
        }
        ui.separator();
        let red = Palette::of(ui.visuals()).red;
        if ui.button(RichText::new(format!("{}  Delete", ph::TRASH)).color(red)).clicked() {
            self.dialog = Dialog::Delete(vec![node.id.clone()]);
        }
    }

    fn duplicate(&mut self, node: &MarketNode) {
        let input = CreateNodeInput {
            label: format!("{} (copy)", node.label),
            level: node.level.clone(),
            color: node.color.clone(),
            parent_id: node.parent_id.clone(),
            x: Some(node.x + 260.0),
            y: Some(node.y),
        };
        let details = UpdateNodeInput {
            markdown: Some(node.markdown.clone()),
            tags: Some(node.tags.clone()),
            pain_points: Some(node.pain_points.clone()),
            audiences: Some(node.audiences.clone()),
            competition: node.competition.clone(),
            validation_score: node.validation_score,
            research_status: Some(node.research_status.clone()),
            ..Default::default()
        };
        if let Some(id) = self.add(input, details) {
            self.pick(Some(&id));
        }
    }
}

/// On the bottom right edge of the card, clear of the dot where lines start.
fn fold_button(card: Rect) -> Rect {
    Rect::from_center_size(pos2(card.right() - 26.0, card.bottom()), vec2(30.0, 18.0))
}

fn tooltip(ui: &mut Ui, node: &MarketNode) {
    ui.set_max_width(280.0);
    ui.label(RichText::new(&node.label).font(strong(13.0)));
    if !node.tags.is_empty() {
        ui.label(small(node.tags.join(", ")).weak());
    }
    for (name, items, most) in [("Pain points", &node.pain_points, 3), ("Audiences", &node.audiences, 2)] {
        if !items.is_empty() {
            ui.label(small(name).font(strong(12.0)));
            for item in items.iter().take(most) {
                ui.label(small(format!("• {item}")));
            }
        }
    }
    ui.label(small("Double-click to edit. Right-click for more.").weak());
}
