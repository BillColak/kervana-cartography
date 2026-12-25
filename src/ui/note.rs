//! The note panel: everything that is written down about one niche.
use super::theme::{Palette, color, strong};
use super::{App, FIELD, PAUSE, icon_button, small, title};
use crate::db::{MarketNode, UpdateNodeInput};
use crate::{notes, tree};
use eframe::egui::{self, Align, Frame, Id, Key, Layout, Margin, RichText, ScrollArea, TextEdit, Ui, vec2};
use egui_commonmark::CommonMarkViewer;
use egui_phosphor::regular as ph;
use std::time::Instant;

pub const STATUS: [(&str, &str); 3] =
    [("not-started", "Not started"), ("in-progress", "In progress"), ("complete", "Complete")];
const COMPETITION: [(&str, &str); 3] = [("low", "Low"), ("medium", "Medium"), ("high", "High")];

/// What is on screen for the selected niche. It is stored half a second after the last keystroke.
#[derive(Default)]
pub struct Draft {
    pub(super) id: String,
    pub name: String,
    /// The Obsidian properties, kept out of sight and put back on save.
    properties: String,
    pub text: String,
    /// Only text the user changed is stored, so looking at a note never rewrites it.
    changed: bool,
    pub(super) due: Option<Instant>,
    failed: bool,
    /// New tag, pain point and audience.
    pub(super) adding: [String; 3],
    score: f64,
}

impl App {
    pub(super) fn load_note(&mut self) {
        let Some(node) = self.selected_node() else {
            self.note = Draft::default();
            return;
        };
        let (properties, text) = notes::split_properties(&node.markdown);
        self.note = Draft {
            properties: properties.into(),
            text: text.into(),
            score: node.validation_score.unwrap_or(0.0),
            name: node.label.clone(),
            id: node.id.clone(),
            ..Default::default()
        };
    }

    /// These return whether everything is stored. If not, the text stays on screen.
    pub(super) fn flush_note(&mut self) -> bool {
        self.note.due = None;
        let id = self.note.id.clone();
        let Some(node) = self.node(&id) else {
            return true;
        };
        let name = self.note.name.trim().to_string();
        let label = (!name.is_empty() && name != node.label).then_some(name);
        let markdown = self.note.changed.then(|| notes::join_properties(&self.note.properties, &self.note.text));
        if label.is_none() && markdown.is_none() {
            return true;
        }
        let saved = self.change(&id, UpdateNodeInput { label, markdown, ..Default::default() });
        self.note.failed = !saved;
        self.note.changed &= !saved;
        saved
    }

    pub(super) fn note_panel(&mut self, ui: &mut Ui) {
        let Some(node) = self.selected_node() else {
            return;
        };
        let p = Palette::of(ui.visuals());
        ui.horizontal(|ui| {
            let width = ui.available_width() - 44.0;
            ui.allocate_ui(vec2(width, 0.0), |ui| {
                ui.set_width(width);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let path = tree::path_to(&self.nodes, &node.id);
                    let above: Vec<_> = path.iter().map(|n| (n.id.clone(), n.label.clone())).collect();
                    for (id, label) in &above[..above.len() - 1] {
                        if ui.link(small(label)).clicked() {
                            self.select(Some(id));
                        }
                        ui.label(small("/").weak());
                    }
                });
            });
            if icon_button(ui, false, ph::X, "Close the note") {
                self.side = None;
            }
        });
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(12.0, 28.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 5.5, color(&node.color));
            let name = TextEdit::multiline(&mut self.note.name).desired_rows(1).font(strong(17.0)).frame(Frame::new());
            let name = name.id(Id::new(("name", &node.id, node.created_at)));
            let name = ui.add(name.desired_width(ui.available_width() - 10.0)).on_hover_text("Rename this niche");
            name.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Name"));
            if name.changed() {
                // Long names wrap, but a name is still one line.
                self.note.name = self.note.name.replace(['\r', '\n'], "");
                self.note.due = Some(Instant::now() + PAUSE);
            }
            if name.lost_focus() && self.note.name.trim().is_empty() {
                self.note.name = node.label.clone();
            }
        });
        ui.label(small(tree::level_name(&node.level)).weak());
        ui.add_space(4.0);

        let room = ui.available_height() - 42.0;
        ScrollArea::vertical().id_salt(&node.id).max_height(room).auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            self.facts(ui, &node);
            ui.add_space(10.0);
            ui.separator();
            // A copy: following a link saves the note first, which needs the text in its place.
            let mut text = self.note.text.clone();
            let hint = "Write in Markdown. [[Name]] links to another niche.";
            let changed =
                self.markdown_editor(ui, "Note", Id::new(("note", &node.id, node.created_at)), &mut text, hint);
            // Following a link in the preview has already loaded another note.
            if self.note.id != node.id {
                return;
            }
            self.note.text = text;
            if changed {
                self.note.changed = true;
                self.note.due = Some(Instant::now() + PAUSE);
            }
            ui.add_space(10.0);
            self.links(ui, &node);
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.note.failed {
                ui.label(small("Note not saved. Change something to try again.").color(p.red));
            } else {
                ui.label(small(if self.note.due.is_some() { "Saving…" } else { "Saved" }).weak());
            }
            ui.label(small(format!("{} words", notes::count_words(&self.note.text))).weak());
        });
    }

    fn facts(&mut self, ui: &mut Ui, node: &MarketNode) {
        let lists = [
            ("Tags", "Add a tag", &node.tags),
            ("Pain points", "Add a pain point", &node.pain_points),
            ("Target audiences", "Add an audience", &node.audiences),
        ];
        for (i, (name, hint, items)) in lists.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
            }
            title(ui, name);
            let mut new = items.clone();
            // One widget each, so a row of tags wraps.
            let mut remove = |ui: &mut Ui, item: &String, button: egui::Button| {
                let button = ui.add(button);
                let name = format!("Remove {item}");
                button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
                if button.on_hover_text(name.as_str()).clicked() {
                    new.retain(|x| x != item);
                }
            };
            if i == 0 && !items.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for item in items {
                        remove(ui, item, egui::Button::new((small(item), small(ph::X).weak())));
                    }
                });
            } else {
                for item in items {
                    ui.horizontal_top(|ui| {
                        let width = ui.available_width() - 54.0;
                        ui.label("•");
                        ui.allocate_ui(vec2(width, 0.0), |ui| {
                            ui.set_width(width);
                            ui.add(egui::Label::new(item).wrap());
                        });
                        remove(ui, item, egui::Button::new(small(ph::X)).frame_when_inactive(false).small());
                    });
                }
            }
            ui.horizontal(|ui| {
                let edit = TextEdit::singleline(&mut self.note.adding[i]).hint_text(hint).margin(FIELD);
                let edit = edit.id(Id::new((hint, &node.id, node.created_at)));
                let edit = ui.add(edit.desired_width(ui.available_width() - 48.0));
                edit.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("New: {name}"))
                });
                let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if icon_button(ui, false, ph::PLUS, hint) || entered {
                    let item = std::mem::take(&mut self.note.adding[i]).trim().to_string();
                    if !item.is_empty() && !new.contains(&item) {
                        new.push(item);
                    }
                    if entered {
                        edit.request_focus();
                    }
                }
            });
            if new != *items {
                let mut input = UpdateNodeInput::default();
                *[&mut input.tags, &mut input.pain_points, &mut input.audiences][i] = Some(new);
                self.change(&node.id, input);
            }
        }

        ui.add_space(8.0);
        let (research_status, competition) = ui.columns(2, |columns| {
            let status = choice(&mut columns[0], "Research status", &STATUS, Some(&node.research_status));
            (status, choice(&mut columns[1], "Competition", &COMPETITION, node.competition.as_deref()))
        });
        if research_status.is_some() || competition.is_some() {
            self.change(&node.id, UpdateNodeInput { research_status, competition, ..Default::default() });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            title(ui, "Validation score");
            ui.label(node.validation_score.map_or("Not scored".into(), |score| format!("{score}/100")));
        });
        ui.spacing_mut().slider_width = ui.available_width() - 14.0;
        let slider = egui::Slider::new(&mut self.note.score, 0.0..=100.0).step_by(1.0).show_value(false);
        let slider = ui
            .scope(|ui| {
                // The track has no outline, so the colour of a field would hide it.
                ui.visuals_mut().widgets.inactive.bg_fill = Palette::of(ui.visuals()).border;
                ui.add(slider)
            })
            .inner;
        slider.widget_info(|| egui::WidgetInfo::slider(true, self.note.score, "Validation score"));
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            self.change(&node.id, UpdateNodeInput { validation_score: Some(self.note.score), ..Default::default() });
        } else if !slider.dragged() {
            // Follow a score the AI gave in the meantime.
            self.note.score = node.validation_score.unwrap_or(0.0);
        }
    }

    fn by_name(&self, name: &str) -> Option<&MarketNode> {
        self.nodes.iter().find(|n| n.label.to_lowercase() == name.to_lowercase())
    }

    /// Where this note's [[links]] go, and which notes link here.
    fn links(&mut self, ui: &mut Ui, node: &MarketNode) {
        let own = node.label.to_lowercase();
        let outgoing: Vec<(String, Option<String>)> = notes::wiki_links(&self.note.text)
            .into_iter()
            .map(|name| match self.by_name(&name) {
                Some(n) => (n.label.clone(), Some(n.id.clone())),
                None => (name, None),
            })
            .collect();
        let links_here = |n: &&MarketNode| {
            n.id != node.id && notes::wiki_links(&n.markdown).iter().any(|name| name.to_lowercase() == own)
        };
        let incoming: Vec<(String, String)> =
            self.nodes.iter().filter(links_here).map(|n| (n.id.clone(), n.label.clone())).collect();
        let (mut go, mut create) = (None, None);
        if !outgoing.is_empty() {
            title(ui, "Links to");
            ui.horizontal_wrapped(|ui| {
                for (name, id) in outgoing {
                    let text = if id.is_some() { small(&name) } else { small(format!("Create {name}")).weak() };
                    if ui.button(text).clicked() {
                        match id {
                            Some(id) => go = Some(id),
                            None => create = Some(name),
                        }
                    }
                }
            });
        }
        if !incoming.is_empty() {
            title(ui, "Linked from");
            ui.horizontal_wrapped(|ui| {
                for (id, name) in incoming {
                    if ui.button(small(name)).clicked() {
                        go = Some(id);
                    }
                }
            });
        }
        if let Some(name) = create {
            self.add_under(node, name, UpdateNodeInput::default());
        }
        if let Some(id) = go {
            self.select(Some(&id));
        }
    }

    /// Markdown on the left and the finished page on the right, or one of the two where there is no room for both.
    /// Returns whether the text changed. The id is different for every text, and has the niche's `created_at` in it:
    /// undo belongs to the id, so a shared one would bring back the text of another niche.
    pub(super) fn markdown_editor(&mut self, ui: &mut Ui, name: &str, id: Id, text: &mut String, hint: &str) -> bool {
        let both = ui.available_width() >= 620.0;
        ui.horizontal(|ui| {
            title(ui, name);
            if !both {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let help = "Make this panel wider to see both";
                    if ui.selectable_label(!self.writing, "Read").on_hover_text(help).clicked() {
                        self.writing = false;
                    }
                    if ui.selectable_label(self.writing, "Write").on_hover_text(help).clicked() {
                        self.writing = true;
                    }
                });
            }
        });
        let edit = |ui: &mut Ui, text: &mut String| {
            let edit = TextEdit::multiline(text).id(id).hint_text(hint).margin(Margin::same(12));
            let edit = ui.add(edit.desired_width(f32::INFINITY).desired_rows(14));
            edit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("Text of {name}")));
            edit.changed()
        };
        if both {
            ui.columns(2, |columns| {
                let changed = edit(&mut columns[0], text);
                self.preview(&mut columns[1], text);
                changed
            })
        } else if self.writing {
            edit(ui, text)
        } else {
            self.preview(ui, text);
            false
        }
    }

    pub(super) fn preview(&mut self, ui: &mut Ui, text: &str) {
        let p = Palette::of(ui.visuals());
        let frame = Frame::new().stroke(egui::Stroke::new(1.0, p.border)).corner_radius(7).inner_margin(12);
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Bold is only a stronger colour, so the rest has to step back a little.
            let w = &mut ui.visuals_mut().widgets.noninteractive;
            w.fg_stroke.color = p.text.lerp_to_gamma(p.muted, 0.45);
            if text.trim().is_empty() {
                ui.label(RichText::new("Nothing written yet").weak());
                return;
            }
            let names = notes::wiki_links(text);
            for name in &names {
                self.markdown.add_link_hook(format!("niche:{name}"));
            }
            // Text wraps, wide tables scroll.
            let width = ui.available_width();
            ScrollArea::horizontal().id_salt("preview").show(ui, |ui| {
                ui.set_max_width(width);
                CommonMarkViewer::new().show(ui, &mut self.markdown, &notes::for_preview(text));
            });
            let clicked = names.iter().find(|n| self.markdown.get_link_hook(&format!("niche:{n}")) == Some(true));
            if let Some(id) = clicked.and_then(|name| self.by_name(name)).map(|n| n.id.clone()) {
                self.select(Some(&id));
            }
        });
    }
}

fn choice(ui: &mut Ui, name: &str, options: &[(&str, &str)], now: Option<&str>) -> Option<String> {
    title(ui, name);
    let shown = options.iter().find(|o| Some(o.0) == now).map_or("Not set", |o| o.1);
    let mut chosen = None;
    let width = ui.available_width() - 4.0;
    egui::ComboBox::from_id_salt(name).width(width).selected_text(shown).show_ui(ui, |ui| {
        for (value, text) in options {
            if ui.selectable_label(Some(*value) == now, *text).clicked() {
                chosen = Some(value.to_string());
            }
        }
    });
    chosen
}
