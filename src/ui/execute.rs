//! Execute: the plan in 24 steps.
use super::theme::{Palette, strong};
use super::{App, DraftKey, Job, Mode, PAUSE, charts, heading, notice, page, panel, primary, small, title};
use crate::evaluate::{self as evaluation, STEP_COUNT, STEPS, StepResult};
use crate::tree;
use eframe::egui::{
    self, Align, Button, Frame, Id, Label, Layout, Margin, Panel, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use egui_phosphor::regular as ph;
use std::time::Instant;

/// The open step as it is on screen. Stored half a second after the last keystroke.
#[derive(Default)]
pub struct Draft {
    pub step: i64,
    pub notes: String,
    pub content: String,
    changed: bool,
    pub(super) due: Option<Instant>,
}

impl App {
    fn stored(&self, step: i64) -> Option<&StepResult> {
        self.detail.steps.iter().find(|s| s.step == step)
    }

    /// Opens a step, or the first one that isn't settled.
    pub(super) fn load_step(&mut self, step: Option<i64>) {
        let settled = |step: i64| self.stored(step).is_some_and(|s| s.accepted);
        let step = step.unwrap_or_else(|| (1..=STEP_COUNT).find(|s| !settled(*s)).unwrap_or(1));
        let stored = self.stored(step).cloned().unwrap_or_default();
        self.step = Draft { step, notes: stored.notes, content: stored.content, ..Default::default() };
    }

    fn open_step(&mut self, step: i64) {
        if !self.flush() || self.unread.is_some() {
            return;
        }
        self.load_step(Some(step));
        self.read_or_write();
    }

    pub(super) fn flush_step(&mut self) -> bool {
        self.step.due = None;
        if !self.step.changed || self.selected.is_none() {
            return true;
        }
        // An edit doesn't answer "does this still hold?", so a flagged step has to be accepted again.
        let flagged = !tree::changed_since(&self.detail.steps, self.step.step).is_empty();
        let accepted = self.stored(self.step.step).is_some_and(|s| s.accepted);
        self.save_step(accepted && !flagged)
    }

    fn save_step(&mut self, accepted: bool) -> bool {
        let Some(id) = self.selected.clone() else {
            return false;
        };
        let Draft { step, notes, content, .. } = &self.step;
        let result = evaluation::write_step(&self.conn(), &id, *step, notes, content, accepted);
        let saved = self.check("Step not saved", result).is_some();
        self.step.changed = !saved;
        self.load_detail();
        saved
    }

    pub(super) fn execute_page(&mut self, ui: &mut Ui, bar: Frame) {
        let Some(node) = self.selected_node() else {
            egui::CentralPanel::default().frame(bar).show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new("Pick a niche in the sidebar to plan it in 24 steps.").weak());
                });
            });
            return;
        };
        Panel::left("steps")
            .default_size(280.0)
            .size_range(220.0..=400.0)
            .frame(bar.inner_margin(Margin { left: 12, right: 4, top: 12, bottom: 6 }))
            .show(ui, |ui| self.step_list(ui, &node.label, &tree::path_text(&self.nodes, &node.id)));
        let step = self.step.step;
        egui::CentralPanel::default().frame(bar).show(ui, |ui| {
            page(ui, &format!("step {} {step}", node.id), 1000.0, |ui| self.step_form(ui, &node.id, node.created_at));
        });
    }

    fn step_list(&mut self, ui: &mut Ui, name: &str, path: &str) {
        let p = Palette::of(ui.visuals());
        let accepted = self.detail.evaluation.accepted_steps;
        ui.add(Label::new(RichText::new(name).font(strong(15.0))).wrap());
        ui.add(Label::new(small(path).weak()).wrap());
        charts::meter(ui, ui.available_width() - 10.0, accepted as f64, STEP_COUNT as f64, "Accepted steps", p.violet);
        ui.horizontal(|ui| {
            ui.label(small(format!("{accepted} of {STEP_COUNT} accepted")).weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                if ui.link(small("Evaluation")).clicked() {
                    self.set_mode(Mode::Evaluate);
                }
            });
        });
        let mut open = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for def in STEPS.iter() {
                let stored = self.stored(def.step);
                let (mark, color, state) = match stored {
                    Some(s) if s.accepted => (ph::CHECK_CIRCLE, p.green, "accepted"),
                    Some(s) if !s.content.trim().is_empty() => (ph::CIRCLE_HALF, p.amber, "draft"),
                    _ => (ph::CIRCLE, p.muted, "not started"),
                };
                let flagged = !tree::changed_since(&self.detail.steps, def.step).is_empty();
                let name = format!("{}. {}", def.step, def.title);
                let atoms = (RichText::new(mark).color(color), name.as_str());
                let flag = RichText::new(if flagged { "check" } else { "" }).color(p.amber);
                let button = Button::selectable(self.step.step == def.step, atoms).right_text(flag).truncate();
                let button = ui.add(button.min_size(vec2(ui.available_width() - 8.0, 30.0)));
                button.widget_info(|| {
                    let on = self.step.step == def.step;
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, format!("{name}, {state}"))
                });
                if button.clicked() {
                    open = Some(def.step);
                }
            }
        });
        if let Some(step) = open {
            self.open_step(step);
        }
    }

    fn step_form(&mut self, ui: &mut Ui, id: &str, born: i64) {
        let p = Palette::of(ui.visuals());
        let step = self.step.step;
        let Some(def) = STEPS.iter().find(|s| s.step == step) else {
            return;
        };
        ui.label(small(&def.theme).weak());
        heading(ui, &format!("{step}. {}", def.title));
        ui.add(Label::new(RichText::new(&def.goal).weak()).wrap());
        ui.add_space(8.0);
        let flagged = tree::changed_since(&self.detail.steps, step);
        if !flagged.is_empty() {
            let steps = flagged.iter().map(i64::to_string).collect::<Vec<_>>().join(" and ");
            let text = format!(
                "Step {steps} changed after you accepted this one. Check that it still holds, then accept it again."
            );
            notice(ui, p.amber, |ui| drop(ui.add(Label::new(text).wrap())));
        }

        title(ui, "What you already know");
        let notes = TextEdit::multiline(&mut self.step.notes)
            .id(Id::new(("know", id, born, step)))
            .hint_text(&def.inputs)
            .desired_rows(3);
        let notes = ui.add(notes.desired_width(f32::INFINITY).margin(Margin::same(10)));
        notes.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "What you already know"));
        let mut changed = notes.changed();
        ui.add_space(6.0);

        let job = Job::Step(id.into(), step);
        let drafting = self.is_running(&job);
        ui.horizontal(|ui| {
            let text = if drafting { "Drafting…" } else { "Draft with AI" };
            if ui.add_enabled(!drafting, Button::new(format!("{}  {text}", ph::SPARKLE))).clicked() {
                self.start(&ui.ctx().clone(), job.clone());
            }
            if drafting {
                ui.spinner();
            }
            let hint = "Builds on your profile, your evaluation and the steps you accepted before this one.";
            ui.label(small(hint).weak());
        });
        self.offer(ui, (id.to_string(), born, step));
        ui.add_space(6.0);

        let mut content = self.step.content.clone();
        changed |= self.markdown_editor(
            ui,
            "Your plan",
            Id::new(("plan", id, born, step)),
            &mut content,
            "Write this step, or start from an AI draft.",
        );
        // Following a link in the preview has already opened another niche.
        if self.selected.as_deref() != Some(id) {
            return;
        }
        self.step.content = content;
        if changed {
            self.step.changed = true;
            self.step.due = Some(Instant::now() + PAUSE);
        }

        ui.add_space(10.0);
        let written = !self.step.content.trim().is_empty();
        let accepted = written && self.stored(step).is_some_and(|s| s.accepted);
        ui.horizontal(|ui| {
            if accepted && flagged.is_empty() {
                ui.label(RichText::new(format!("{}  Accepted", ph::CHECK)).color(p.green));
                if ui.button("Reopen").clicked() {
                    self.save_step(false);
                }
                if step < STEP_COUNT && ui.add(primary("Next step")).clicked() {
                    self.open_step(step + 1);
                }
                return;
            }
            let text = if flagged.is_empty() { "Accept and continue" } else { "Accept again and continue" };
            if ui.add_enabled(written, primary(text)).clicked() && self.save_step(true) {
                self.open_step((step + 1).min(STEP_COUNT));
            }
        });
    }

    /// An AI draft never replaces what is already there. It fills an empty step and is offered otherwise.
    fn offer(&mut self, ui: &mut Ui, key: DraftKey) {
        let Some(draft) = self.drafts.get(&key).cloned() else {
            return;
        };
        let use_it = |app: &mut Self, content: String| {
            app.step.content = content;
            app.step.changed = true;
            app.drafts.remove(&key);
            app.flush_step();
        };
        if self.step.content.trim().is_empty() {
            self.writing = false;
            use_it(self, draft);
            return;
        }
        let p = Palette::of(ui.visuals());
        ui.add_space(6.0);
        panel(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut discard = false;
            ui.horizontal(|ui| {
                title(ui, "New draft");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(primary("Replace mine")).clicked() {
                        use_it(self, draft.clone());
                    }
                    if ui.button("Add below mine").clicked() {
                        let mine = self.step.content.trim_end().to_string();
                        use_it(self, format!("{mine}\n\n{draft}"));
                    }
                    discard = ui.button("Discard").clicked();
                });
            });
            ScrollArea::vertical().id_salt("draft").max_height(320.0).show(ui, |ui| self.preview(ui, &draft));
            if discard {
                self.drafts.remove(&key);
            }
        });
    }
}
