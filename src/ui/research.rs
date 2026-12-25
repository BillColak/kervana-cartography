//! AI research on one niche: ideas for sub-niches, pain points and a first validation.
use super::theme::{Palette, strong};
use super::{App, Job, charts, panel, primary, small};
use crate::ai::models::SubNicheSuggestion;
use crate::db::{MarketNode, UpdateNodeInput};
use eframe::egui::{self, Align, Label, Layout, RichText, ScrollArea, Ui, vec2};
use egui_phosphor::regular as ph;

const KINDS: [(&str, &str, &str); 3] = [
    ("EXPAND", "Sub-niches", "Suggest sub-niches"),
    ("PAIN_POINTS", "Pain points", "Find pain points"),
    ("VALIDATE", "Validation", "Validate niche"),
];

impl App {
    pub(super) fn research_panel(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("AI research").font(strong(17.0)));
        let Some(node) = self.selected_node() else {
            ui.label(RichText::new("Select a niche on the map to research it.").weak());
            return;
        };
        ui.add(Label::new(&node.label).wrap());
        let note = "The AI's own estimates. It can't look things up, so check before you rely on them.";
        ui.label(small(note).weak());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (kind, name, _) in KINDS {
                ui.selectable_value(&mut self.research_tab, kind, name);
            }
        });
        let running = self.researching(&node.id);
        let (kind, _, action) = KINDS.into_iter().find(|k| k.0 == self.research_tab).unwrap_or(KINDS[0]);
        ui.horizontal(|ui| {
            let text = if running == Some(kind) { "Researching…" } else { action };
            let button = egui::Button::new(format!("{}  {text}", ph::SPARKLE));
            if ui.add_enabled(running.is_none(), button).clicked() {
                self.start(&ui.ctx().clone(), Job::Research(node.id.clone(), kind));
            }
            if running.is_some() {
                ui.add(egui::Spinner::new());
            }
        });
        ui.add_space(4.0);
        ScrollArea::vertical().id_salt((kind, &node.id)).auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            match kind {
                "EXPAND" => self.suggestions(ui, &node),
                "PAIN_POINTS" => self.pains(ui),
                _ => self.validation(ui),
            }
        });
    }

    fn suggestions(&mut self, ui: &mut Ui, node: &MarketNode) {
        let p = Palette::of(ui.visuals());
        let here = |label: &str| {
            let mut children = self.nodes.iter().filter(|n| n.parent_id.as_ref() == Some(&node.id));
            children.any(|n| n.label.to_lowercase() == label.to_lowercase())
        };
        let missing: Vec<SubNicheSuggestion> =
            self.detail.suggestions.iter().filter(|s| !here(&s.label)).cloned().collect();
        let mut add = vec![];
        if missing.len() > 1 && ui.add(primary(format!("Add all {} to the map", missing.len()))).clicked() {
            add = missing;
        }
        for s in &self.detail.suggestions {
            panel(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let width = ui.available_width() - 90.0;
                    ui.allocate_ui(vec2(width, 0.0), |ui| {
                        ui.set_width(width);
                        ui.add(Label::new(RichText::new(&s.label).font(strong(13.5))).wrap());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if here(&s.label) {
                            ui.label(small(format!("{} On the map", ph::CHECK)).weak());
                            return;
                        }
                        let button = ui.button("Add");
                        let name = format!("Add {}", s.label);
                        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
                        if button.clicked() {
                            add.push(s.clone());
                        }
                    });
                });
                ui.add(Label::new(small(&s.description)).wrap());
                let mut facts: Vec<String> = s.keywords.iter().take(3).cloned().collect();
                if !s.competition_level.is_empty() {
                    facts.insert(0, format!("{} competition", s.competition_level));
                }
                ui.add(Label::new(small(facts.join("  ·  ")).color(p.violet)).wrap());
                if let Some(pain) = s.pain_points.first() {
                    ui.add(Label::new(small(format!("{} {pain}", ph::WARNING_CIRCLE)).weak()).wrap());
                }
            });
        }
        for s in add {
            let competition = s.competition_level.to_lowercase();
            let details = UpdateNodeInput {
                markdown: Some(s.description),
                tags: Some(s.keywords),
                pain_points: Some(s.pain_points),
                audiences: Some(s.audiences),
                competition: ["low", "medium", "high"].contains(&competition.as_str()).then_some(competition),
                ..Default::default()
            };
            self.add_under(node, s.label, details);
        }
    }

    fn pains(&self, ui: &mut Ui) {
        let p = Palette::of(ui.visuals());
        for pain in &self.detail.pains {
            panel(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(Label::new(RichText::new(&pain.frustration).font(strong(13.5))).wrap());
                let color = if pain.severity >= 7.0 { p.red } else { p.muted };
                ui.label(small(format!("Severity {:.0}/10", pain.severity)).color(color));
                if !pain.user_quote.is_empty() {
                    ui.add(Label::new(small(format!("Might sound like: “{}”", pain.user_quote)).italics()).wrap());
                }
                ui.add(Label::new(small(&pain.why_solutions_fail).weak()).wrap());
            });
        }
    }

    fn validation(&self, ui: &mut Ui) {
        let p = Palette::of(ui.visuals());
        let Some(v) = &self.detail.validation else {
            return;
        };
        panel(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let score = v.final_score.clamp(0.0, 100.0).round();
                ui.label(RichText::new(score.to_string()).font(strong(28.0)).color(p.score(score)));
                ui.label(RichText::new("/100").weak());
            });
            for (name, value) in [
                ("Market depth", v.market_depth),
                ("Competition (lower is better)", v.competition_intensity),
                ("Pain severity", v.pain_severity),
                ("Making money from it", v.monetization_potential),
            ] {
                ui.horizontal(|ui| {
                    ui.label(small(name).weak());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(small(format!("{:.1}/10", value * 10.0)));
                    });
                });
                charts::meter(ui, ui.available_width(), value, 1.0, name, p.violet);
            }
            ui.add_space(4.0);
            ui.add(Label::new(small(&v.summary)).wrap());
        });
    }
}
