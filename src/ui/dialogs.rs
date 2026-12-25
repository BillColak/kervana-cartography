//! Everything that asks something first: adding, deleting, the founder profile, import and export.
use super::map::COLORS;
use super::theme::{Palette, color, strong};
use super::{App, FIELD, Job, check, notice, primary, small, title};
use crate::ai::service;
use crate::db::{self, CreateNodeInput, UpdateNodeInput};
use crate::{evaluate, export, import, notes, seed, tree};
use eframe::egui::{
    self, Align, Button, ComboBox, Frame, Key, Label, Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit,
    Ui, vec2,
};
use egui_phosphor::regular as ph;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const NOT_THE_STARTER: &str = "Something was added to your map in the meantime, so “Replace everything” isn't ticked any \
                               more. Check that and import again.";

/// What an import may delete.
#[derive(Clone, Copy, PartialEq)]
pub enum Replace {
    Nothing,
    /// Only while the map is still the untouched starter map.
    StarterMap,
    Everything,
}

#[derive(PartialEq)]
pub enum Dialog {
    None,
    Add(Add),
    Delete(Vec<String>),
    Founder(Founder),
    Import(Import),
    /// The niche, and the ones like it with how alike they are (0-1).
    Similar(String, Vec<(String, f64)>),
    /// An analysis the user changed by hand.
    RunAgain(Job),
    /// Text that could not be stored, and is still on screen.
    Unsaved,
    Keys,
}

#[derive(PartialEq)]
pub struct Add {
    parent: Option<String>,
    name: String,
    level: String,
    color: String,
    at: Option<(f64, f64)>,
}

#[derive(PartialEq, Default)]
pub struct Import {
    vault: String,
    canvas: String,
    replace: bool,
    /// The app ticked `replace`, not the user.
    suggested: bool,
    done: Option<Result<String, String>>,
}

const LISTS: [(&str, &str, &str); 3] = [
    ("technicalSkills", "What can you build or do?", "One per line, e.g. TypeScript and Rust"),
    ("domainExpertise", "Which fields do you know from the inside?", "One per line, e.g. two years in a pharmacy"),
    (
        "unfairAdvantages",
        "What do you have that others can't easily get?",
        "One per line, e.g. an audience, a licence, a supplier",
    ),
];
const CHOICES: [(&str, &str, &[&str]); 3] = [
    (
        "availableCapital",
        "Money you can put in",
        &["Bootstrapped", "Under $10k", "$10k-50k", "$50k-250k", "Over $250k"],
    ),
    ("timeCommitment", "Time", &["Side project", "Part-time", "Full-time"]),
    ("riskTolerance", "Risk", &["Conservative", "Moderate", "Aggressive"]),
];

/// The founder profile while it is being filled in: one text per list, one choice per question.
#[derive(PartialEq)]
pub struct Founder {
    lists: [String; 3],
    choices: [String; 3],
    team: u32,
}

impl Founder {
    pub fn read(stored: Option<&Value>) -> Self {
        let stored = stored.unwrap_or(&Value::Null);
        let lines = |key: &str| {
            let items = stored[key].as_array().into_iter().flatten().filter_map(Value::as_str);
            items.collect::<Vec<_>>().join("\n")
        };
        let choice = |key: &str, default: &str| stored[key].as_str().unwrap_or(default).to_string();
        Self {
            lists: LISTS.map(|(key, ..)| lines(key)),
            choices: [
                choice("availableCapital", "Bootstrapped"),
                choice("timeCommitment", "Side project"),
                choice("riskTolerance", "Moderate"),
            ],
            team: stored["teamSize"].as_u64().unwrap_or(1) as u32,
        }
    }

    fn write(&self) -> Value {
        let mut out = json!({ "teamSize": self.team });
        for ((key, ..), text) in LISTS.iter().zip(&self.lists) {
            out[*key] = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        }
        for ((key, ..), choice) in CHOICES.iter().zip(&self.choices) {
            out[*key] = json!(choice);
        }
        out
    }
}

/// The folder above a file that Obsidian treats as a vault.
fn vault_of(canvas: &Path) -> Option<PathBuf> {
    canvas.ancestors().skip(1).find(|folder| folder.join(".obsidian").is_dir()).map(Path::to_path_buf)
}

/// Paths copied from Explorer come with quotes.
fn clean(path: &str) -> &str {
    path.trim().trim_matches('"')
}

impl App {
    pub(super) fn ask_add(&mut self, parent: Option<String>, at: Option<(f64, f64)>) {
        let above = parent.as_ref().and_then(|id| self.node(id));
        let level = above.map_or("core-market", |n| tree::child_level(&n.level)).to_string();
        let color = above.map_or("#3b82f6".into(), |n| n.color.clone());
        self.dialog = Dialog::Add(Add { parent, name: String::new(), level, color, at });
    }

    pub(super) fn ask_import(&mut self) {
        if !self.flush() {
            return;
        }
        // An untouched starter map is the one thing an import should replace without being asked.
        let result = seed::untouched(&self.conn());
        let replace = self.check("Can't read the map", result).unwrap_or(false);
        self.dialog =
            Dialog::Import(Import { vault: self.vault.clone(), replace, suggested: replace, ..Default::default() });
    }

    pub(super) fn export_vault(&mut self) {
        if !self.flush() {
            return;
        }
        let Some(vault) = rfd::FileDialog::new().set_directory(&self.vault).pick_folder() else {
            return;
        };
        let result = export::export(&self.conn(), &vault);
        if let Some(folder) = self.check("Can't export", result) {
            self.toast(format!("Saved to {folder}"), false);
        }
    }

    pub(super) fn export_file(&mut self) {
        if !self.flush() {
            return;
        }
        let dialog = rfd::FileDialog::new().add_filter("Markdown", &["md"]).set_file_name("market-map.md");
        let Some(path) = dialog.save_file() else {
            return;
        };
        let date = chrono::Local::now().format("%-d %B %Y").to_string();
        let result = std::fs::write(&path, notes::tree_as_markdown(&self.nodes, &date)).map_err(|e| e.to_string());
        if self.check("Can't export", result).is_some() {
            self.toast(format!("Saved to {}", path.display()), false);
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.dialog == Dialog::None {
            return;
        }
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut done = false;
        // An id for each kind, because a dialog keeps the size it had before.
        let modal = egui::Modal::new(egui::Id::new(("dialog", std::mem::discriminant(&dialog))))
            .frame(Frame::popup(&ctx.global_style()).inner_margin(22))
            .show(ctx, |ui| {
                ui.set_width(460.0);
                done = match &mut dialog {
                    Dialog::None => true,
                    Dialog::Add(form) => self.add_dialog(ui, form),
                    Dialog::Delete(ids) => self.delete_dialog(ui, ids),
                    Dialog::Founder(form) => self.founder_dialog(ui, form),
                    Dialog::Import(form) => self.import_dialog(ui, form),
                    Dialog::Similar(id, found) => self.similar_dialog(ui, id, found),
                    Dialog::RunAgain(job) => {
                        ui.heading("Run it again?");
                        ui.label("You changed this analysis by hand. Running it again replaces your changes.");
                        let answer = buttons(ui, "Run again", true);
                        if answer == Some(true) {
                            self.start(ctx, job.clone());
                        }
                        answer.is_some()
                    }
                    Dialog::Unsaved => {
                        ui.heading("Your last change isn't saved");
                        let text = "It is still on screen, so nothing is lost yet. Copy it somewhere safe or try again. \
                                    You can also discard it, which brings back what was saved before.";
                        ui.add(Label::new(text).wrap());
                        ui.add_space(12.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let keep = ui.add(primary("Keep it")).clicked();
                            let discard = ui.button("Discard my change").clicked();
                            if discard {
                                self.load_selected();
                            }
                            keep || discard
                        })
                        .inner
                    }
                    Dialog::Keys => keys_dialog(ui),
                };
            });
        // A dialog may have opened another one.
        if !done && !modal.should_close() && self.dialog == Dialog::None {
            self.dialog = dialog;
        }
    }

    fn add_dialog(&mut self, ui: &mut Ui, form: &mut Add) -> bool {
        let parent = form.parent.as_ref().and_then(|id| self.node(id)).cloned();
        ui.heading("Add a niche");
        match &parent {
            Some(parent) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Under {}", parent.label)).weak());
                    if ui.link("Put it at the top instead").clicked() {
                        (form.parent, form.level) = (None, "core-market".into());
                    }
                });
            }
            None => drop(ui.label(RichText::new("At the top of the map").weak())),
        }
        ui.add_space(4.0);
        title(ui, "Name");
        let edit = TextEdit::singleline(&mut form.name).hint_text("e.g. Home fitness for over 60").margin(FIELD);
        let edit = ui.add(edit.desired_width(f32::INFINITY));
        edit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Name of the niche"));
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if form.name.is_empty() {
            edit.request_focus();
        }
        ui.add_space(4.0);
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            title(ui, "Level");
            ComboBox::from_id_salt("level").width(200.0).selected_text(tree::level_name(&form.level)).show_ui(
                ui,
                |ui| {
                    for level in tree::LEVELS {
                        ui.selectable_value(&mut form.level, level.into(), tree::level_name(level));
                    }
                },
            );
            let ui = &mut columns[1];
            title(ui, "Colour");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for (name, value) in COLORS {
                    let (area, response) = ui.allocate_exact_size(vec2(23.0, 23.0), Sense::click());
                    let on = form.color.eq_ignore_ascii_case(value);
                    ui.painter().circle_filled(area.center(), 9.0, color(value));
                    if on {
                        let ring = Stroke::new(2.0, Palette::of(ui.visuals()).text);
                        ui.painter().circle_stroke(area.center(), 11.0, ring);
                    }
                    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
                    if response.on_hover_text(name).clicked() {
                        form.color = value.into();
                    }
                }
            });
        });
        let ready = !form.name.trim().is_empty();
        let answer = if entered && ready { Some(true) } else { buttons(ui, "Add", ready) };
        if answer == Some(true) {
            let (x, y) = form.at.unwrap_or_else(|| match &parent {
                Some(parent) => tree::spot_under(&self.nodes, parent),
                // Below everything that is there.
                None => (0.0, self.nodes.iter().map(|n| n.y + 200.0).fold(0.0, f64::max)),
            });
            let input = CreateNodeInput {
                label: form.name.trim().into(),
                level: form.level.clone(),
                color: form.color.clone(),
                parent_id: form.parent.clone(),
                x: Some(x),
                y: Some(y),
            };
            if let Some(id) = self.add(input, UpdateNodeInput::default()) {
                self.select(Some(&id));
            }
        }
        answer.is_some()
    }

    fn delete_dialog(&mut self, ui: &mut Ui, ids: &[String]) -> bool {
        let mut all: std::collections::HashSet<String> = ids.iter().cloned().collect();
        for id in ids {
            all.extend(tree::below(&self.nodes, id));
        }
        let more = all.len() - ids.len();
        let what = match ids {
            [id] => format!("“{}”", self.node(id).map_or("this niche", |n| &n.label)),
            _ => format!("these {} niches", ids.len()),
        };
        let under = match more {
            0 => String::new(),
            1 => " and the niche under it".into(),
            _ => format!(" and the {more} niches under it"),
        };
        ui.heading("Delete?");
        let text = format!("This deletes {what}{under}. Notes and results go too. This can't be undone.");
        ui.add(Label::new(text).wrap());
        let answer = buttons(ui, "Delete", true);
        // What is on screen may belong to a niche that stays.
        if answer == Some(true) && self.flush() {
            let result = ids.iter().try_for_each(|id| db::delete_node(&self.conn(), id));
            self.check("Could not delete", result);
            self.reload();
            if self.selected.is_none() {
                self.queue = None;
            }
            self.load_selected();
        }
        answer.is_some()
    }

    fn founder_dialog(&mut self, ui: &mut Ui, form: &mut Founder) -> bool {
        ui.heading("Your profile");
        let text = "Used for every niche. It is stored on this computer and sent to your AI provider when you run an \
                    analysis. Analyses you already ran don't change until you run them again.";
        ui.add(Label::new(RichText::new(text).weak()).wrap());
        for ((_, name, hint), text) in LISTS.iter().zip(&mut form.lists) {
            ui.add_space(4.0);
            title(ui, name);
            let edit = TextEdit::multiline(text).hint_text(*hint).desired_rows(2).margin(Margin::same(9));
            let edit = ui.add(edit.desired_width(f32::INFINITY));
            edit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, *name));
        }
        ui.add_space(4.0);
        ui.columns(2, |columns| {
            for (i, ((key, name, options), choice)) in CHOICES.iter().zip(&mut form.choices).enumerate() {
                let ui = &mut columns[i % 2];
                title(ui, name);
                ComboBox::from_id_salt(key).width(205.0).selected_text(choice.as_str()).show_ui(ui, |ui| {
                    for option in *options {
                        ui.selectable_value(choice, option.to_string(), *option);
                    }
                });
            }
            let ui = &mut columns[1];
            title(ui, "People on the team");
            ui.add(egui::DragValue::new(&mut form.team).range(1..=1000).speed(0.05));
        });
        let answer = buttons(ui, "Save", true);
        if answer == Some(true) {
            let profile = form.write();
            let result = evaluate::save_founder(&self.conn(), &profile);
            if self.check("Profile not saved", result).is_none() {
                return false;
            }
            self.founder = Some(profile);
        }
        answer.is_some()
    }

    fn import_dialog(&mut self, ui: &mut Ui, form: &mut Import) -> bool {
        let p = Palette::of(ui.visuals());
        ui.heading("Import from Obsidian");
        let text = "Reads a canvas and the notes it links to. Nothing in your vault is changed.";
        ui.add(Label::new(RichText::new(text).weak()).wrap());
        ui.add_space(4.0);
        for (i, name) in ["Canvas file", "Vault folder"].into_iter().enumerate() {
            title(ui, name);
            ui.horizontal(|ui| {
                let path = if i == 0 { &mut form.canvas } else { &mut form.vault };
                let edit = ui.add(TextEdit::singleline(path).margin(FIELD).desired_width(340.0));
                edit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, name));
                if !ui.button("Choose…").clicked() {
                    return;
                }
                let dialog = rfd::FileDialog::new().set_directory(clean(&form.vault));
                if i == 1 {
                    if let Some(folder) = dialog.pick_folder() {
                        form.vault = folder.display().to_string();
                    }
                } else if let Some(file) = dialog.add_filter("Obsidian canvas", &["canvas"]).pick_file() {
                    form.canvas = file.display().to_string();
                    if let Some(vault) = vault_of(&file) {
                        form.vault = vault.display().to_string();
                    }
                }
            });
        }
        ui.add_space(4.0);
        if check(ui, &mut form.replace, "Replace everything in the app", "Replace everything in the app").changed() {
            form.suggested = false;
        }
        if form.replace {
            notice(ui, p.amber, |ui| {
                let text = "Niches that aren't in this canvas are deleted, with their notes, evaluations and plans. \
                            The others take over the text and place from the canvas, and keep their evaluations and plans.";
                ui.add(Label::new(text).wrap());
            });
        } else {
            let text = "Adds what is new. Niches you imported before keep the changes you made here.";
            ui.add(Label::new(small(text).weak()).wrap());
        }
        if let Some(done) = &form.done {
            let (color, text) = match done {
                Ok(text) => (p.green, text),
                Err(text) => (p.red, text),
            };
            notice(ui, color, |ui| {
                ScrollArea::vertical().max_height(150.0).show(ui, |ui| ui.add(Label::new(text).wrap()));
            });
        }
        if matches!(form.done, Some(Ok(_))) {
            ui.add_space(10.0);
            return ui.add(primary("Close")).clicked();
        }
        let ready = !clean(&form.canvas).is_empty() && !clean(&form.vault).is_empty();
        let answer = buttons(ui, "Import", ready);
        if answer == Some(true) {
            let replace = match (form.replace, form.suggested) {
                (false, _) => Replace::Nothing,
                (_, true) => Replace::StarterMap,
                _ => Replace::Everything,
            };
            let done = self.import(clean(&form.canvas), clean(&form.vault), replace, ui.ctx());
            if done.as_ref().is_err_and(|e| e == NOT_THE_STARTER) {
                (form.replace, form.suggested) = (false, false);
            }
            form.done = Some(done);
            return false;
        }
        answer.is_some()
    }

    /// Returns what happened, in words.
    pub fn import(
        &mut self,
        canvas: &str,
        vault: &str,
        replace: Replace,
        ctx: &egui::Context,
    ) -> Result<String, String> {
        if !self.flush() {
            return Err("Your last change isn't saved yet, so nothing was imported.".into());
        }
        let text = std::fs::read_to_string(canvas).map_err(|e| format!("Can't read the canvas: {e}"))?;
        let r = {
            // One lock for both: an AI answer may have come in since the window was opened, or while the file was read.
            let conn = self.conn();
            if replace == Replace::StarterMap && !seed::untouched(&conn)? {
                return Err(NOT_THE_STARTER.into());
            }
            import::import(&conn, &text, Path::new(vault), replace != Replace::Nothing)?
        };
        self.vault = vault.into();
        self.reload();
        self.load_selected();
        let top = tree::roots(&self.nodes);
        let second = self.nodes.iter().filter(|n| top.iter().any(|t| Some(&t.id) == n.parent_id.as_ref()));
        let open: Vec<String> = top.iter().copied().chain(second).map(|n| n.id.clone()).collect();
        self.open.extend(open);
        if replace != Replace::Nothing {
            // Both belong to the niches that were here before.
            self.drafts.clear();
            self.queue = None;
            // Cards are taller here than in Obsidian.
            self.tidy(ctx);
        }
        self.view.fit = true;
        let mut out = format!("{} niches and {} connections imported.", r.nodes_imported, r.edges_imported);
        if r.already_present > 0 {
            out += &format!(" {} were already here.", r.already_present);
        }
        for error in r.errors.iter().take(10) {
            out += &format!("\n{error}");
        }
        if r.errors.len() > 10 {
            out += &format!("\n…and {} more", r.errors.len() - 10);
        }
        Ok(out)
    }

    fn similar_dialog(&mut self, ui: &mut Ui, id: &str, found: &[(String, f64)]) -> bool {
        ui.heading("Similar niches");
        let name = self.node(id).map_or("this niche", |n| &n.label);
        ui.label(RichText::new(format!("Closest to {name}, by what is written about them.")).weak());
        if found.is_empty() {
            let text = "No other niche is indexed yet. Use “Index niches” in the ⋮ menu first.";
            ui.add(Label::new(text).wrap());
        }
        let mut chosen = None;
        for (other, score) in found {
            let Some(node) = self.node(other) else { continue };
            let button = Button::new(RichText::new(&node.label).font(strong(13.5)));
            let button = button.right_text(RichText::new(format!("{:.0}%", score * 100.0)).weak());
            if ui.add(button.min_size(vec2(460.0, 34.0))).clicked() {
                chosen = Some(other.clone());
            }
        }
        if let Some(id) = &chosen {
            self.select(Some(id));
        }
        ui.add_space(6.0);
        chosen.is_some() || ui.button("Close").clicked()
    }
}

/// Cancel and the action, on the right. Returns true for the action and false for cancel.
fn buttons(ui: &mut Ui, action: &str, ready: bool) -> Option<bool> {
    ui.add_space(12.0);
    let mut answer = None;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let button = primary(action);
        let button = if action == "Delete" { button.fill(egui::Color32::from_rgb(200, 38, 48)) } else { button };
        if ui.add_enabled(ready, button).clicked() {
            answer = Some(true);
        }
        if ui.button("Cancel").clicked() {
            answer = Some(false);
        }
    });
    answer
}

fn keys_dialog(ui: &mut Ui) -> bool {
    ui.heading("AI keys");
    let names: Vec<_> = service::providers().iter().map(|p| p.name).collect();
    let text = match names.split_first() {
        Some((first, [])) => format!("Using {first}."),
        Some((first, rest)) => format!("Using {first}. If its key is refused: {}.", rest.join(", then ")),
        None => "There is no key yet. Mapping and notes work without one.".into(),
    };
    ui.add(Label::new(text).wrap());
    ui.add_space(4.0);
    let folder = crate::data_folder().map(|f| f.display().to_string()).unwrap_or_default();
    let text = "Put at least one of these lines in a file named .env in the folder below, then start Kervana again.";
    ui.add(Label::new(text).wrap());
    ui.label(RichText::new("ANTHROPIC_API_KEY=…\nGEMINI_API_KEY=…\nOPENAI_API_KEY=…").monospace());
    ui.add(Label::new(RichText::new(&folder).monospace()).wrap());
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button(format!("{}  Open the folder", ph::FOLDER_OPEN)).clicked() {
            let url = format!("file:///{}", folder.replace('\\', "/").trim_start_matches('/'));
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        ui.button("Close").clicked()
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_survives_the_form() {
        let stored = json!({
            "technicalSkills": ["Rust", "Sales"], "domainExpertise": [], "unfairAdvantages": ["A licence"],
            "availableCapital": "Under $10k", "timeCommitment": "Full-time", "riskTolerance": "Aggressive", "teamSize": 2,
        });
        let mut form = Founder::read(Some(&stored));
        assert_eq!(form.write(), stored);
        form.lists[1] = "\n  Pharmacy \n\n".into();
        assert_eq!(form.write()["domainExpertise"], json!(["Pharmacy"]));
        assert_eq!(Founder::read(None).write()["timeCommitment"], "Side project");
    }
}
