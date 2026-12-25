//! The window: toolbar, tree on the left, the open mode in the middle, details on the right.
//! `App` holds what is on screen. Every change goes to the database first and then shows here.
mod charts;
mod dialogs;
pub use dialogs::Replace;
mod evaluate;
mod execute;
mod frame;
mod map;
mod note;
mod research;
mod sidebar;
pub mod theme;

use crate::ai::models::*;
use crate::ai::{embeddings, research as ai_research, service};
use crate::db::{self, CreateNodeInput, MarketEdge, MarketNode, UpdateNodeInput};
use crate::evaluate::{self as evaluation, Evaluation, StepResult};
use crate::tree;
use dialogs::Dialog;
use eframe::egui::{
    self, Align, Align2, Button, Color32, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, Stroke, TextEdit,
    Theme, Ui, vec2,
};
use egui_phosphor::regular as ph;
use map::{Drag, View};
use rusqlite::Connection;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use theme::{Palette, strong};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Explore,
    Evaluate,
    Execute,
}

/// What the panel next to the map shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Note,
    Research,
    Stats,
}

/// Work for the AI. It runs next to the window, which stays usable.
#[derive(Clone, PartialEq, Debug)]
pub enum Job {
    /// Niche, and EXPAND, PAIN_POINTS or VALIDATE.
    Research(String, &'static str),
    Framework(String, String),
    Step(String, i64),
    Index,
    Similar(String),
}

/// Id and `created_at` of a niche, and the step.
type DraftKey = (String, i64, i64);

enum Done {
    Stored,
    // With the `created_at` of the niche they are for.
    Draft(String, i64),
    Similar(Vec<(String, f64)>, i64),
}

/// What is stored about the selected niche next to its card.
#[derive(Default)]
pub struct Detail {
    pub evaluation: Evaluation,
    pub steps: Vec<StepResult>,
    suggestions: Vec<SubNicheSuggestion>,
    pains: Vec<PainPointResult>,
    validation: Option<ValidationResult>,
}

pub struct App {
    db: Arc<Mutex<Connection>>,
    pub nodes: Vec<MarketNode>,
    pub edges: Vec<MarketEdge>,
    pub selected: Option<String>,
    /// Everything selected on the map, the selected niche included.
    pub marked: HashSet<String>,
    pub detail: Detail,
    /// Why the map or the selected niche couldn't be read. What is in memory can be old then, and saving from it would
    /// overwrite newer work. So nothing else is shown until reading works again.
    pub unread: Option<String>,
    pub mode: Mode,
    pub side: Option<Side>,
    sidebar: bool,

    pub view: View,
    drag: Drag,
    /// Card sizes, measured once after every change.
    cards: HashMap<String, map::Card>,
    snap: bool,
    /// Where the right-click menu was opened: the niche under it and the place on the map.
    menu: (Option<String>, egui::Pos2),

    filter: String,
    open: HashSet<String>,
    /// Bring the selected niche into view in the sidebar.
    reveal: bool,
    search: String,
    /// Id, name and path of what the search found.
    found: Vec<(String, String, String)>,

    pub note: note::Draft,
    /// Show the text of a note instead of the finished page, where both don't fit.
    writing: bool,
    research_tab: &'static str,
    founder: Option<Value>,
    analysis: evaluate::Analysis,
    /// "Run all": the framework that is running, and those still to run.
    queue: Option<(Job, Vec<String>)>,
    pub step: execute::Draft,
    /// AI drafts the user hasn't decided about yet.
    drafts: HashMap<DraftKey, String>,
    /// Similar niches that were found while another dialog was open.
    similar: Option<Dialog>,
    /// How many niches the AI can find by meaning.
    indexed: usize,

    pub running: Vec<Job>,
    sender: Sender<(Job, Result<Done, String>)>,
    receiver: Receiver<(Job, Result<Done, String>)>,
    pub dialog: Dialog,
    toasts: Vec<Toast>,
    markdown: egui_commonmark::CommonMarkCache,
    /// The Obsidian vault used last.
    vault: String,
}

struct Toast {
    text: String,
    error: bool,
    until: Instant,
}

/// Room inside text fields.
const FIELD: Margin = Margin::symmetric(10, 7);
/// How long after the last keystroke text is saved.
const PAUSE: Duration = Duration::from_millis(500);

/// A button with only an icon still needs a name, for screen readers and as a tooltip.
fn icon_button(ui: &mut Ui, on: bool, mark: &str, name: &str) -> bool {
    let button =
        Button::selectable(on, RichText::new(mark).size(16.0)).frame_when_inactive(false).min_size(vec2(30.0, 28.0));
    let response = ui.add(button);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, name));
    response.on_hover_text(name).clicked()
}

/// The one button in a row that moves things forward.
fn primary(text: impl Into<String>) -> Button<'static> {
    let accent = Palette::of(&egui::Visuals::dark()).accent;
    Button::new(RichText::new(text).color(Color32::WHITE)).fill(accent).stroke(Stroke::NONE)
}

/// Button corners would turn a small checkbox into a circle.
fn check(ui: &mut Ui, on: &mut bool, text: &str, name: &str) -> egui::Response {
    let p = Palette::of(ui.visuals());
    let response = ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.corner_radius = 4.into();
            state.bg_fill = if *on { p.accent } else { p.field };
            state.bg_stroke.color = p.muted;
            if *on {
                state.fg_stroke.color = Color32::WHITE;
            }
        }
        ui.checkbox(on, RichText::new(text).color(p.text))
    });
    let response = response.inner;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, name));
    response
}

fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.0)
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(strong(13.0)));
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(strong(21.0))).wrap());
}

/// A bordered block.
fn panel(p: &Palette) -> Frame {
    Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.border)).corner_radius(10).inner_margin(14)
}

/// A bordered block that fills a column. Columns stretch the words of a line that wraps, so it has its own layout.
fn tile(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    panel(Palette::of(ui.visuals())).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    });
}

fn notice(ui: &mut Ui, color: Color32, add: impl FnOnce(&mut Ui)) {
    let frame = Frame::new().fill(color.gamma_multiply(0.1)).stroke(Stroke::new(1.0, color.gamma_multiply(0.5)));
    frame.corner_radius(9).inner_margin(Margin::symmetric(12, 10)).show(ui, add);
}

/// Cells next to each other with fixed widths, so long text wraps instead of widening the page.
fn cells(ui: &mut Ui, widths: &[f32], mut add: impl FnMut(&mut Ui, usize)) {
    ui.horizontal_top(|ui| {
        for (i, width) in widths.iter().enumerate() {
            ui.allocate_ui_with_layout(vec2(*width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(*width);
                add(ui, i);
            });
        }
    });
}

/// A page in the middle of the window with a readable width.
fn page(ui: &mut Ui, id: &str, width: f32, add: impl FnOnce(&mut Ui)) {
    // Measured out here, so the page doesn't move when the scroll bar appears. Not a margin: those stop at 127.
    let room = ui.available_width() - 10.0;
    let side = ((room - width) / 2.0).max(26.0);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
        ui.add_space(24.0);
        ui.horizontal_top(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(room - 2.0 * side);
                add(ui);
                ui.add_space(24.0);
            });
        });
    });
}

impl App {
    pub fn new(ctx: &egui::Context, conn: Connection, storage: Option<&dyn eframe::Storage>) -> Result<Self, String> {
        theme::apply(ctx);
        egui_extras::install_image_loaders(ctx);
        let founder = evaluation::founder(&conn)?;
        let (sender, receiver) = channel();
        let mut app = Self {
            db: Arc::new(Mutex::new(conn)),
            nodes: vec![],
            edges: vec![],
            selected: None,
            marked: HashSet::new(),
            detail: Detail::default(),
            unread: None,
            mode: Mode::Explore,
            side: Some(Side::Note),
            sidebar: true,
            view: View::default(),
            drag: Drag::None,
            cards: HashMap::new(),
            snap: true,
            menu: (None, egui::Pos2::ZERO),
            filter: String::new(),
            open: HashSet::new(),
            reveal: false,
            search: String::new(),
            found: vec![],
            note: Default::default(),
            writing: false,
            research_tab: "EXPAND",
            founder,
            analysis: Default::default(),
            queue: None,
            step: Default::default(),
            drafts: HashMap::new(),
            similar: None,
            indexed: 0,
            running: vec![],
            sender,
            receiver,
            dialog: Dialog::None,
            toasts: vec![],
            markdown: Default::default(),
            vault: storage.and_then(|s| s.get_string("vault")).unwrap_or_default(),
        };
        app.reload();
        // The first two levels start open.
        let top = tree::roots(&app.nodes);
        let second = app.nodes.iter().filter(|n| top.iter().any(|t| Some(&t.id) == n.parent_id.as_ref()));
        let ids = top.iter().copied().chain(second).map(|n| n.id.clone()).collect();
        app.open = ids;
        Ok(app)
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toasts.push(Toast { text: text.into(), error, until: Instant::now() + Duration::from_secs(8) });
    }

    /// Every failure reaches the user.
    fn check<T>(&mut self, what: &str, result: Result<T, String>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.toast(format!("{what}: {error}"), true);
                None
            }
        }
    }

    /// Reads the map again.
    fn reload(&mut self) {
        let read = |conn: &Connection| Ok((db::get_all_nodes(conn)?, db::get_edges(conn)?));
        let result = read(&self.conn());
        match result {
            Ok((nodes, edges)) => (self.nodes, self.edges) = (nodes, edges),
            Err(error) => self.unread = Some(error),
        }
        let (indexed, _) = embeddings::get_embedding_stats(&self.conn());
        self.indexed = indexed;
        self.cards.clear();
        let ids: HashSet<&String> = self.nodes.iter().map(|n| &n.id).collect();
        self.marked.retain(|id| ids.contains(id));
        if self.selected.as_ref().is_some_and(|id| !ids.contains(id)) {
            self.selected = None;
        }
    }

    pub fn node(&self, id: &str) -> Option<&MarketNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    fn selected_node(&self) -> Option<MarketNode> {
        self.selected.as_ref().and_then(|id| self.node(id)).cloned()
    }

    fn load_detail(&mut self) {
        let read = |conn: &Connection, id: &str| {
            let suggestions: Option<ExpandNodeResponse> = ai_research::latest(conn, id, "EXPAND")?;
            let pains: Option<PainPointsResponse> = ai_research::latest(conn, id, "PAIN_POINTS")?;
            let validation: Option<ValidateResponse> = ai_research::latest(conn, id, "VALIDATE")?;
            Ok(Detail {
                evaluation: evaluation::evaluation(conn, id)?,
                steps: evaluation::steps(conn, id)?,
                suggestions: suggestions.map(|r| r.suggestions).unwrap_or_default(),
                pains: pains.map(|r| r.pain_points).unwrap_or_default(),
                validation: validation.map(|r| r.validation),
            })
        };
        let result = match &self.selected {
            Some(id) => read(&self.conn(), id),
            None => Ok(Detail::default()),
        };
        match result {
            Ok(detail) => self.detail = detail,
            Err(error) => {
                self.unread = Some(error);
                return;
            }
        }
        // The score is stored on the niche as well.
        let (score, basis) = (self.detail.evaluation.fit_score, self.detail.evaluation.fit_basis);
        let selected = self.selected.clone();
        if let Some(node) = self.nodes.iter_mut().find(|n| Some(&n.id) == selected.as_ref()) {
            if (node.fit_score, node.fit_basis) != (score, basis) {
                self.cards.remove(&node.id);
            }
            (node.fit_score, node.fit_basis) = (score, basis);
        }
    }

    fn read_again(&mut self) {
        self.unread = None;
        self.reload();
        self.load_detail();
        // Text that isn't saved stays. Everything else comes from what was just read.
        // Saving reads as well, and can fail at that.
        if self.unread.is_none() && self.flush() && self.unread.is_none() {
            let (id, typed, step) = (self.note.id.clone(), std::mem::take(&mut self.note.adding), self.step.step);
            self.show_selected();
            // Unless it stands for another niche now, a half typed tag and the open step stay as well.
            if self.note.id == id && step > 0 {
                self.note.adding = typed;
                self.load_step(Some(step));
                self.read_or_write();
            }
        }
    }

    fn keep_open_when_unsaved(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.flush() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn unread_page(&mut self, ui: &mut Ui, error: &str) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.35);
            heading(ui, "Your map can't be read right now");
            let text = format!("What you saved is still in the database. The problem: {error}");
            ui.add(egui::Label::new(RichText::new(text).weak()).wrap());
            ui.add_space(10.0);
            if ui.add(primary("Try again")).clicked() {
                self.read_again();
            }
        });
    }

    /// Saves text that is still waiting for its pause. Returns false when that fails: then nothing may happen that
    /// takes the text off the screen, because it is the only copy.
    fn flush(&mut self) -> bool {
        let saved = [self.flush_note(), self.flush_analysis(), self.flush_step()] == [true; 3];
        if !saved && self.dialog == Dialog::None {
            self.dialog = Dialog::Unsaved;
        }
        saved
    }

    /// Select without moving the map, for a click on the map itself. Returns false when the text of the niche before it
    /// can't be saved, so that one stays selected.
    fn pick(&mut self, id: Option<&str>) -> bool {
        let id = id.map(String::from);
        let same = self.selected == id;
        if !same && !self.flush() {
            return false;
        }
        self.marked = id.iter().cloned().collect();
        if !same {
            self.selected = id;
            self.queue = None;
            self.load_selected();
        }
        true
    }

    /// Puts what is stored about the selected niche on screen. What was there before has to be saved.
    fn load_selected(&mut self) {
        self.load_detail();
        if self.unread.is_some() {
            // Texts of the niche before it must not end up in this one.
            (self.detail, self.note) = Default::default();
            (self.step, self.analysis) = Default::default();
            return;
        }
        self.show_selected();
    }

    fn show_selected(&mut self) {
        self.load_note();
        self.load_step(None);
        self.read_or_write();
        self.analysis = Default::default();
        let Some(id) = self.selected.clone() else {
            return;
        };
        let path: Vec<String> = tree::path_to(&self.nodes, &id).iter().map(|n| n.id.clone()).collect();
        self.open.extend(path.into_iter().filter(|p| *p != id));
        self.reveal = true;
    }

    /// Select from anywhere else, and bring the niche into view.
    pub fn select(&mut self, id: Option<&str>) {
        if self.pick(id) {
            self.view.center = id.map(String::from);
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        // One unsaved text at a time, so the question about it is clear.
        if self.mode == mode || self.flush() {
            self.mode = mode;
            self.read_or_write();
        }
    }

    /// An empty text is there to be written, a filled one is mostly read.
    fn read_or_write(&mut self) {
        let text = if self.mode == Mode::Execute { &self.step.content } else { &self.note.text };
        self.writing = text.trim().is_empty();
    }

    /// Only the changed fields, so two quick edits can't undo each other.
    fn change(&mut self, id: &str, input: UpdateNodeInput) -> bool {
        let result = db::update_node(&self.conn(), id, &input);
        let Some(node) = self.check("Not saved", result) else {
            return false;
        };
        self.cards.remove(id);
        if let Some(old) = self.nodes.iter_mut().find(|n| n.id == id) {
            *old = node;
        }
        true
    }

    fn add(&mut self, input: CreateNodeInput, details: UpdateNodeInput) -> Option<String> {
        let create = |conn: &Connection| {
            let node = db::create_node(conn, &input)?;
            db::update_node(conn, &node.id, &details)?;
            if let Some(parent) = &input.parent_id {
                db::create_edge(conn, parent, &node.id, &input.color)?;
            }
            Ok(node.id)
        };
        let result = create(&self.conn());
        let id = self.check("Could not add the niche", result);
        if let Some(parent) = &input.parent_id {
            self.open.insert(parent.clone());
        }
        self.reload();
        id
    }

    fn add_under(&mut self, parent: &MarketNode, label: String, details: UpdateNodeInput) -> Option<String> {
        let (x, y) = tree::spot_under(&self.nodes, parent);
        let input = CreateNodeInput {
            label,
            level: tree::child_level(&parent.level).into(),
            color: parent.color.clone(),
            parent_id: Some(parent.id.clone()),
            x: Some(x),
            y: Some(y),
        };
        self.add(input, details)
    }

    fn move_to(&mut self, places: Vec<(String, f64, f64)>) {
        let write = |conn: &Connection| {
            // All or nothing, and one write to disk instead of one per card.
            let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
            for (id, x, y) in &places {
                db::update_node(&tx, id, &UpdateNodeInput { x: Some(*x), y: Some(*y), ..Default::default() })?;
            }
            tx.commit().map_err(|e| e.to_string())
        };
        let result = write(&self.conn());
        self.check("Not saved", result);
        self.reload();
    }

    fn tidy(&mut self, ctx: &egui::Context) {
        self.measure(ctx);
        let height = |n: &MarketNode| self.cards.get(&n.id).map_or(80.0, |c| c.size.y as f64);
        let places = tree::layout(&self.nodes, height);
        self.move_to(places);
        self.view.fit = true;
    }

    pub fn is_running(&self, job: &Job) -> bool {
        self.running.contains(job)
    }

    /// The research running on a niche. One at a time, because each builds on what is known.
    fn researching(&self, id: &str) -> Option<&'static str> {
        self.running.iter().find_map(|j| match j {
            Job::Research(node, kind) if node == id => Some(*kind),
            _ => None,
        })
    }

    pub fn start(&mut self, ctx: &egui::Context, job: Job) {
        let busy = matches!(&job, Job::Research(id, _) if self.researching(id).is_some());
        if busy || self.is_running(&job) {
            return;
        }
        // The AI reads the database, so it has to hold what is on screen.
        if !self.flush() || self.unread.is_some() {
            self.queue.take_if(|(now, _)| *now == job);
            return;
        }
        let (db, sender, ctx) = (self.db.clone(), self.sender.clone(), ctx.clone());
        let notes = self.step.notes.clone();
        self.running.push(job.clone());
        std::thread::spawn(move || {
            let result = match &job {
                Job::Research(id, kind) => ai_research::start(&db, id, kind).map(|_| Done::Stored),
                Job::Framework(id, framework) => evaluation::run_framework(&db, id, framework).map(|_| Done::Stored),
                Job::Step(id, step) => {
                    evaluation::draft_step(&db, id, *step, &notes).map(|(text, born)| Done::Draft(text, born))
                }
                Job::Index => embeddings::index_all(&db).map(|_| Done::Stored),
                Job::Similar(id) => embeddings::similar(&db, id).map(|(found, born)| Done::Similar(found, born)),
            };
            // Nobody listens any more once the window is closed.
            let _ = sender.send((job, result));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((job, result)) = self.receiver.try_recv() {
            self.running.retain(|j| *j != job);
            let what = match &job {
                Job::Research(..) => "AI research",
                Job::Framework(..) => "Analysis",
                Job::Step(..) => "Draft",
                Job::Index => "Indexing",
                Job::Similar(..) => "Similar niches",
            };
            let done = self.check(what, result);
            match (&job, done) {
                (Job::Research(id, _), Some(_)) => {
                    self.reload();
                    if self.selected.as_ref() == Some(id) {
                        self.load_detail();
                    }
                }
                (Job::Framework(id, framework), done) => {
                    self.reload();
                    if self.selected.as_ref() == Some(id) {
                        self.load_detail();
                        if self.analysis.framework == *framework {
                            self.analysis.data = None;
                        }
                    }
                    // Another analysis can run at the same time, and has nothing to do with "Run all".
                    if let Some((_, mut rest)) = self.queue.take_if(|(now, _)| *now == job)
                        && done.is_some()
                        && self.unread.is_none()
                    // Stop at the first failure.
                    {
                        // One that was run by hand in the meantime can have been changed by hand as well.
                        rest.retain(|f| !self.detail.evaluation.results.iter().any(|r| r.framework == *f));
                        if rest.is_empty() {
                            continue;
                        }
                        let next = rest.remove(0);
                        self.open_framework(&next);
                        let next = Job::Framework(id.clone(), next);
                        self.queue = Some((next.clone(), rest));
                        self.start(ctx, next);
                    }
                }
                (Job::Step(id, step), Some(Done::Draft(text, born))) => {
                    let result = db::still_there(&self.conn(), id, born);
                    if self.check(what, result).is_some() {
                        self.drafts.insert((id.clone(), born, *step), text);
                    }
                }
                (Job::Index, done) => {
                    self.reload();
                    if done.is_some() {
                        self.toast("Every niche is indexed. AI answers now use related niches.", false);
                    }
                }
                (Job::Similar(id), Some(Done::Similar(found, born))) => {
                    self.reload();
                    let result = db::still_there(&self.conn(), id, born);
                    if self.check(what, result).is_some() {
                        self.similar = Some(Dialog::Similar(id.clone(), found));
                    }
                }
                _ => {}
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog != Dialog::None {
            return;
        }
        let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::COMMAND, Key::F) {
            ctx.memory_mut(|m| m.request_focus(Id::new("search")));
        }
        // The rest belongs to the text field while someone types.
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if pressed(Modifiers::COMMAND, Key::N) {
            self.ask_add(self.selected.clone(), None);
        }
        if pressed(Modifiers::COMMAND, Key::E) {
            self.toggle(Side::Note);
        }
        if pressed(Modifiers::COMMAND, Key::R) {
            self.toggle(Side::Research);
        }
        if pressed(Modifiers::COMMAND, Key::Backslash) {
            self.sidebar = !self.sidebar;
        }
        if self.mode != Mode::Explore {
            return;
        }
        if pressed(Modifiers::COMMAND, Key::L) {
            self.view.fit = true;
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.pick(None);
        }
        if pressed(Modifiers::NONE, Key::Delete) && !self.marked.is_empty() {
            self.dialog = Dialog::Delete(self.marked.iter().cloned().collect());
        }
    }

    fn toggle(&mut self, side: Side) {
        let open = self.mode == Mode::Explore && self.side == Some(side);
        self.set_mode(Mode::Explore);
        self.side = (!open).then_some(side);
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        frame::move_by(ui);
        ui.horizontal_centered(|ui| {
            if icon_button(ui, self.sidebar, ph::SIDEBAR_SIMPLE, "Show or hide the sidebar (Ctrl+\\)") {
                self.sidebar = !self.sidebar;
            }
            ui.separator();
            for (mode, name, mark, hint) in [
                (Mode::Explore, "Explore", ph::COMPASS, "Map markets and find niches"),
                (Mode::Evaluate, "Evaluate", ph::SCALES, "Check whether a niche suits you"),
                (Mode::Execute, "Execute", ph::LIST_CHECKS, "Plan the business in 24 steps"),
            ] {
                let button = Button::selectable(self.mode == mode, format!("{mark}  {name}"));
                if ui.add(button).on_hover_text(hint).clicked() {
                    self.set_mode(mode);
                }
            }
            ui.separator();
            // In a small window the search field needs the room more.
            let add = if ui.ctx().content_rect().width() < 1120.0 {
                icon_button(ui, false, ph::PLUS, "Add niche (Ctrl+N)")
            } else {
                ui.button(format!("{}  Add niche", ph::PLUS)).on_hover_text("Ctrl+N").clicked()
            };
            if add {
                self.ask_add(self.selected.clone(), None);
            }
            if self.mode == Mode::Explore {
                if icon_button(ui, false, ph::CORNERS_OUT, "Fit the map to the window (Ctrl+L)") {
                    self.view.fit = true;
                }
                if icon_button(ui, false, ph::TREE_STRUCTURE, "Tidy up the map") {
                    self.tidy(&ui.ctx().clone());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(frame::BUTTONS);
                let (mark, next) = match ui.visuals().dark_mode {
                    true => (ph::SUN, Theme::Light),
                    false => (ph::MOON, Theme::Dark),
                };
                if icon_button(ui, false, mark, "Light or dark") {
                    ui.ctx().set_theme(next);
                }
                let more = Button::new(RichText::new(ph::DOTS_THREE_VERTICAL).size(17.0)).frame_when_inactive(false);
                let more = ui.add(more.min_size(vec2(30.0, 28.0)));
                more.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Import and export"));
                egui::Popup::menu(&more).show(|ui| self.file_menu(ui));
                ui.separator();
                for (side, mark, name) in [
                    (Side::Stats, ph::CHART_BAR, "Totals"),
                    (Side::Research, ph::BRAIN, "AI research (Ctrl+R)"),
                    (Side::Note, ph::NOTE_PENCIL, "Note (Ctrl+E)"),
                ] {
                    let on = self.mode == Mode::Explore && self.side == Some(side);
                    if icon_button(ui, on, mark, name) {
                        self.toggle(side);
                    }
                }
                ui.separator();
                self.search_box(ui);
            });
        });
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        if ui.button(format!("{}  Import from Obsidian…", ph::DOWNLOAD_SIMPLE)).clicked() {
            self.ask_import();
        }
        if ui.button(format!("{}  Export to an Obsidian vault…", ph::FOLDER_OPEN)).clicked() {
            self.export_vault();
        }
        if ui.button(format!("{}  Export as one file…", ph::FILE_TEXT)).clicked() {
            self.export_file();
        }
        ui.separator();
        let index = format!("{}  Index niches", ph::GRAPH);
        let hint = "Lets the AI use your notes about related niches. Sends every niche to Gemini or OpenAI.";
        if ui.button(index).on_hover_text(hint).clicked() {
            self.start(&ui.ctx().clone(), Job::Index);
        }
        if ui.button(format!("{}  AI keys", ph::KEY)).clicked() {
            self.dialog = Dialog::Keys;
        }
    }

    fn search_box(&mut self, ui: &mut Ui) {
        let hint = format!("{}  Search", ph::MAGNIFYING_GLASS);
        let edit = TextEdit::singleline(&mut self.search).id(Id::new("search")).hint_text(hint);
        let response = ui.add(edit.desired_width(190.0).margin(FIELD));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search"));
        if response.changed() {
            let result = db::search_nodes(&self.conn(), &self.search);
            let found = self.check("Search", result).unwrap_or_default();
            self.found = found
                .iter()
                .take(12)
                .map(|n| (n.id.clone(), n.label.clone(), tree::path_text(&self.nodes, &n.id)))
                .collect();
        }
        if self.search.trim().is_empty() {
            return;
        }
        let mut chosen = None;
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            chosen = self.found.first().map(|f| f.0.clone());
        }
        let mut open = true;
        let popup = egui::Popup::from_response(&response).width(300.0).open_bool(&mut open);
        popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let p = Palette::of(ui.visuals());
            for (id, name, path) in &self.found {
                let mut job = egui::text::LayoutJob::default();
                job.append(name, 0.0, egui::TextFormat::simple(strong(13.5), p.text));
                if !path.is_empty() {
                    let font = egui::FontId::proportional(11.5);
                    job.append(&format!("\n{path}"), 0.0, egui::TextFormat::simple(font, p.muted));
                }
                let button = Button::new(job).wrap().frame_when_inactive(false).min_size(vec2(290.0, 30.0));
                if ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner.clicked() {
                    chosen = Some(id.clone());
                }
            }
            if self.found.is_empty() {
                ui.label(RichText::new("Nothing found").weak());
            }
        });
        if !open || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.clear();
        }
        if let Some(id) = chosen {
            self.select(Some(&id));
            self.search.clear();
        }
    }

    fn side_panel(&mut self, ui: &mut Ui, side: Side) {
        // In a frame of its own, because content that is too wide would push a panel on the right off the screen.
        let area = ui.available_rect_before_wrap();
        let inside = &mut ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(&self.selected));
        match side {
            Side::Note => self.note_panel(inside),
            Side::Research => self.research_panel(inside),
            Side::Stats => self.stats_panel(inside),
        }
        ui.advance_cursor_after_rect(area);
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let provider = service::providers().first().map(|p| p.name);
            let text = provider.map_or("AI: no key yet".to_string(), |p| format!("AI: {p}"));
            let button = Button::new(small(text).weak()).frame_when_inactive(false).small();
            if ui.add(button).on_hover_text("Where the keys go").clicked() {
                self.dialog = Dialog::Keys;
            }
            if !self.running.is_empty() {
                ui.add(egui::Spinner::new().size(13.0));
                ui.label(small(format!("{} running", self.running.len())).weak());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hidden = tree::folded_into(&self.nodes).len();
                let folded = if hidden > 0 { format!(", {hidden} folded away") } else { String::new() };
                let indexed = if self.indexed > 0 { format!(", {} indexed", self.indexed) } else { String::new() };
                ui.label(small(format!("{} niches{folded}{indexed}", self.nodes.len())).weak());
                if let Some(node) = self.selected_node() {
                    ui.add(egui::Label::new(small(format!("{}   ·  ", node.label)).weak()).truncate());
                }
            });
        });
    }

    fn show_toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|t| t.until > Instant::now());
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        let p = Palette::of(&ctx.global_style().visuals);
        let mut closed = None;
        egui::Area::new(Id::new("toasts"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -42.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (i, toast) in self.toasts.iter().enumerate() {
                    let color = if toast.error { p.red } else { p.green };
                    let frame = Frame::new().fill(p.card).stroke(Stroke::new(1.0, color)).corner_radius(10);
                    frame.inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.horizontal_top(|ui| {
                            let mark = if toast.error { ph::WARNING } else { ph::CHECK };
                            ui.label(RichText::new(mark).color(color).size(16.0));
                            ui.allocate_ui(vec2(316.0, 0.0), |ui| ui.add(egui::Label::new(&toast.text).wrap()));
                            if icon_button(ui, false, ph::X, "Close message") {
                                closed = Some(i);
                            }
                        });
                    });
                }
            });
        if let Some(i) = closed {
            self.toasts.remove(i);
        }
    }

    /// Saves text half a second after the last keystroke.
    fn save_when_due(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.note.due.is_some_and(|at| at <= now) {
            self.flush_note();
        }
        if self.step.due.is_some_and(|at| at <= now) {
            self.flush_step();
        }
        if self.note.due.is_some() || self.step.due.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        if self.dialog == Dialog::None
            && let Some(similar) = self.similar.take()
        {
            self.dialog = similar;
        }
        self.shortcuts(&ctx);
        let p = Palette::of(ui.visuals());
        let bar = Frame::new().fill(p.panel);
        if let Some(error) = self.unread.clone() {
            egui::CentralPanel::default().frame(bar).show(ui, |ui| self.unread_page(ui, &error));
            self.keep_open_when_unsaved(&ctx);
            if self.dialog == Dialog::Unsaved {
                self.dialogs(&ctx);
            }
            self.show_toasts(&ctx);
            frame::show(&ctx, true);
            return;
        }
        Panel::top("toolbar")
            .exact_size(frame::BAR)
            .frame(bar.inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| self.toolbar(ui));
        Panel::bottom("status")
            .exact_size(27.0)
            .frame(bar.inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| self.status_bar(ui));
        if self.sidebar {
            Panel::left("sidebar")
                .default_size(270.0)
                .size_range(210.0..=460.0)
                .frame(bar.inner_margin(Margin { left: 10, right: 4, top: 10, bottom: 6 }))
                .show(ui, |ui| self.side_bar(ui));
        }
        if self.mode == Mode::Explore
            && let Some(side) = self.side.filter(|s| *s != Side::Note || self.selected.is_some())
        {
            Panel::right("side")
                .default_size(400.0)
                .size_range(330.0..=900.0)
                .frame(bar.inner_margin(Margin { left: 16, right: 6, top: 12, bottom: 8 }))
                .show(ui, |ui| self.side_panel(ui, side));
        }
        match self.mode {
            // Picking a niche in the sidebar can have failed just now.
            _ if self.unread.is_some() => {}
            Mode::Explore => {
                egui::CentralPanel::no_frame().show(ui, |ui| self.map(ui));
            }
            Mode::Evaluate => {
                egui::CentralPanel::default().frame(bar).show(ui, |ui| self.evaluate_page(ui));
            }
            Mode::Execute => self.execute_page(ui, bar),
        }
        // After the text fields, which may just have been given the last letters.
        self.keep_open_when_unsaved(&ctx);
        self.dialogs(&ctx);
        self.show_toasts(&ctx);
        frame::show(&ctx, self.dialog != Dialog::None);
        self.save_when_due(&ctx);
        if self.unread.is_some() {
            ctx.request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("vault", self.vault.clone());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush();
    }
}
