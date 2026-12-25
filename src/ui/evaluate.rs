//! Evaluate: a table of every niche, or one niche run through the frameworks.
use super::dialogs::{Dialog, Founder};
use super::theme::{Palette, strong};
use super::{App, Job, Mode, cells, charts, check, heading, notice, page, panel, primary, small, tile};
use crate::db::MarketNode;
use crate::evaluate::{self as evaluation, FRAMEWORKS, FrameworkResult};
use crate::tree::{self, Band, SCORED_COUNT};
use eframe::egui::{self, Align, Button, DragValue, Label, Layout, Margin, RichText, TextEdit, Ui, vec2};
use egui_phosphor::regular as ph;
use serde_json::{Value, json};
use std::ops::RangeInclusive;

/// The open framework, and its answer while the user changes it.
pub struct Analysis {
    pub framework: String,
    pub data: Option<Value>,
    changed: bool,
    /// Not stored, and not tried again until the next change.
    failed: bool,
}

impl Default for Analysis {
    fn default() -> Self {
        Self { framework: FRAMEWORKS[0].id.clone(), data: None, changed: false, failed: false }
    }
}

impl App {
    pub(super) fn evaluate_page(&mut self, ui: &mut Ui) {
        page(ui, "evaluate", 1060.0, |ui| {
            let p = Palette::of(ui.visuals());
            if self.founder.is_none() {
                notice(ui, p.amber, |ui| {
                    let width = ui.available_width() - 150.0;
                    cells(ui, &[width, 140.0], |ui, i| {
                        if i == 0 {
                            let text = "Tell the app who you are first. The score measures how well a niche fits you, \
                                        so without your profile the AI assumes a founder with no special advantages.";
                            ui.add(Label::new(text).wrap());
                        } else if ui.add(primary("Fill in your profile")).clicked() {
                            self.ask_founder();
                        }
                    });
                });
                ui.add_space(10.0);
            }
            match self.selected_node() {
                Some(node) => self.evaluate_niche(ui, &node),
                None => self.niche_table(ui),
            }
        });
    }

    pub(super) fn ask_founder(&mut self) {
        self.dialog = Dialog::Founder(Founder::read(self.founder.as_ref()));
    }

    /// Every niche side by side, best fit first.
    fn niche_table(&mut self, ui: &mut Ui) {
        let p = Palette::of(ui.visuals());
        let mut niches: Vec<&MarketNode> = self.nodes.iter().filter(|n| n.level != "root").collect();
        let rank = |score: Option<f64>| score.unwrap_or(-1.0);
        niches.sort_by(|a, b| {
            rank(b.fit_score)
                .total_cmp(&rank(a.fit_score))
                .then(rank(b.validation_score).total_cmp(&rank(a.validation_score)))
                .then(b.pain_points.len().cmp(&a.pain_points.len()))
                .then_with(|| a.label.cmp(&b.label))
        });
        let evaluated = niches.iter().filter(|n| n.fit_score.is_some()).count();
        let mut ask = false;
        ui.horizontal(|ui| {
            heading(ui, "Which niche suits you?");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ask = ui.button(format!("{}  Your profile", ph::USER)).clicked();
            });
        });
        ui.label(
            RichText::new(match evaluated {
                0 => "Pick a niche to run it through the frameworks. The ones you evaluate move to the top.".into(),
                n => {
                    format!(
                        "{n} evaluated, best fit first. Compare with care when scores rest on different frameworks."
                    )
                }
            })
            .weak(),
        );
        ui.add_space(10.0);
        let rest = 170.0 + 90.0 + 110.0 + 90.0 + 5.0 * 8.0;
        let widths = [(ui.available_width() - rest).max(180.0), 170.0, 90.0, 110.0, 90.0];
        cells(ui, &widths, |ui, i| {
            ui.label(small(["Niche", "Fit", "Validation", "Competition", "Pain points"][i]).weak());
        });
        ui.separator();
        let mut chosen = None;
        for n in niches {
            cells(ui, &widths, |ui, i| {
                let number = |n: Option<f64>| n.map_or("–".into(), |v| v.to_string());
                match i {
                    0 => {
                        let name = RichText::new(&n.label).font(strong(13.5)).color(p.text);
                        if ui.add(egui::Link::new(name)).clicked() {
                            chosen = Some(n.id.clone());
                        }
                        let path = tree::path_text(&self.nodes, &n.id);
                        ui.add(Label::new(small(path).weak()).truncate());
                    }
                    1 => match n.fit_score {
                        Some(fit) => {
                            let band = Band::of(fit, n.fit_basis);
                            ui.label(RichText::new(format!("{fit}  {}", band.label())).color(p.band(band)));
                            ui.label(small(format!("{} of {} frameworks", n.fit_basis, *SCORED_COUNT)).weak());
                        }
                        None => drop(ui.label("–")),
                    },
                    2 => drop(ui.label(number(n.validation_score))),
                    3 => drop(ui.label(n.competition.as_deref().unwrap_or("–"))),
                    _ => drop(ui.label(number((!n.pain_points.is_empty()).then_some(n.pain_points.len() as f64)))),
                }
            });
            ui.separator();
        }
        if ask {
            self.ask_founder();
        }
        if let Some(id) = chosen {
            self.select(Some(&id));
        }
    }

    fn result(&self, framework: &str) -> Option<&FrameworkResult> {
        self.detail.evaluation.results.iter().find(|r| r.framework == framework)
    }

    pub(super) fn open_framework(&mut self, framework: &str) {
        if self.flush() {
            self.analysis = Analysis { framework: framework.into(), ..Default::default() };
        }
    }

    pub(super) fn flush_analysis(&mut self) -> bool {
        let (Some(id), Some(data), true) = (&self.selected, &self.analysis.data, self.analysis.changed) else {
            return true;
        };
        let framework = &self.analysis.framework;
        if let Err(error) = evaluation::score(framework, data) {
            // These numbers can't be right, so the stored ones come back.
            self.check::<()>("Not saved", Err(error));
            self.analysis = Analysis { framework: self.analysis.framework.clone(), ..Default::default() };
            return true;
        }
        let result = evaluation::save_result(&self.conn(), id, framework, data, "edited");
        let saved = self.check("Not saved", result).is_some();
        (self.analysis.changed, self.analysis.failed) = (!saved, !saved);
        if saved {
            self.load_detail();
        }
        saved
    }

    fn evaluate_niche(&mut self, ui: &mut Ui, node: &MarketNode) {
        let p = Palette::of(ui.visuals());
        let ctx = ui.ctx().clone();
        let missing: Vec<String> =
            FRAMEWORKS.iter().filter(|f| self.result(&f.id).is_none()).map(|f| f.id.clone()).collect();
        let running_all = self.queue.is_some();
        let head = ui.available_width() - 250.0;
        cells(ui, &[head, 236.0], |ui, i| {
            if i == 1 {
                self.fit_card(ui, p);
                return;
            }
            if ui.link(small(format!("{} All niches", ph::ARROW_LEFT))).clicked() {
                self.select(None);
            }
            heading(ui, &node.label);
            ui.add(Label::new(RichText::new(tree::path_text(&self.nodes, &node.id)).weak()).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !missing.is_empty() {
                    let text = match missing.len() {
                        _ if running_all => "Running…".into(),
                        n if n == FRAMEWORKS.len() => format!("{}  Run all", ph::PLAY),
                        n => format!("{}  Run the other {n}", ph::PLAY),
                    };
                    if ui.add_enabled(!running_all, primary(text)).clicked() {
                        let mut rest = missing.clone();
                        let first = rest.remove(0);
                        self.open_framework(&first);
                        self.queue = Some((Job::Framework(node.id.clone(), first.clone()), rest));
                        self.start(&ctx, Job::Framework(node.id.clone(), first));
                    }
                }
                if ui.button(format!("{}  Your profile", ph::USER)).clicked() {
                    self.ask_founder();
                }
                if ui.button("Plan the 24 steps").clicked() {
                    self.set_mode(Mode::Execute);
                }
            });
        });
        ui.add_space(14.0);
        let right = ui.available_width() - 226.0;
        cells(ui, &[212.0, right], |ui, i| match i {
            0 => self.framework_list(ui, node),
            _ => self.framework(ui, node, p),
        });
    }

    fn fit_card(&self, ui: &mut Ui, p: &Palette) {
        let e = &self.detail.evaluation;
        panel(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(small("Founder-market fit").weak());
            let band = e.fit_score.map(|fit| Band::of(fit, e.fit_basis));
            let color = band.map_or(p.muted, |b| p.band(b));
            ui.horizontal(|ui| {
                let fit = e.fit_score.map_or("–".into(), |f| f.to_string());
                ui.label(RichText::new(fit).font(strong(34.0)));
                if e.fit_score.is_some() {
                    ui.label(RichText::new("/100").weak());
                }
            });
            ui.label(RichText::new(band.map_or("Not evaluated yet", Band::label)).font(strong(13.5)).color(color));
            charts::meter(ui, ui.available_width(), e.fit_score.unwrap_or(0.0), 100.0, "Fit", color);
            let text =
                format!("From {} of {} frameworks. AI estimates, not checked facts.", e.fit_basis, *SCORED_COUNT);
            ui.add(Label::new(small(text).weak()).wrap());
        });
    }

    fn framework_list(&mut self, ui: &mut Ui, node: &MarketNode) {
        ui.spacing_mut().item_spacing.y = 3.0;
        let mut open = None;
        for f in FRAMEWORKS.iter() {
            let running = self.is_running(&Job::Framework(node.id.clone(), f.id.clone()));
            let result = self.result(&f.id);
            let value = match result {
                _ if running => String::new(),
                Some(r) if f.weight > 0.0 => r.score.to_string(),
                Some(_) => "Done".into(),
                None => "–".into(),
            };
            let button = Button::selectable(self.analysis.framework == f.id, &f.name).right_text(value);
            let button = ui.add(button.min_size(vec2(ui.available_width(), 32.0)));
            if running {
                let at = egui::Rect::from_center_size(button.rect.right_center() - vec2(16.0, 0.0), vec2(14.0, 14.0));
                egui::Spinner::new().paint_at(ui, at);
            }
            if button.clicked() {
                open = Some(f.id.clone());
            }
        }
        let steps = format!("{}/24", self.detail.evaluation.accepted_steps);
        let button = Button::selectable(false, "24 Steps").right_text(steps);
        if ui.add(button.min_size(vec2(ui.available_width(), 32.0))).clicked() {
            self.set_mode(Mode::Execute);
        }
        if let Some(id) = open {
            self.open_framework(&id);
        }
    }

    fn framework(&mut self, ui: &mut Ui, node: &MarketNode, p: &Palette) {
        let Some(def) = FRAMEWORKS.iter().find(|f| f.id == self.analysis.framework) else {
            return;
        };
        let job = Job::Framework(node.id.clone(), def.id.clone());
        let running = self.is_running(&job);
        let result = self.result(&def.id).cloned();
        panel(p).inner_margin(20).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = ui.available_width() - 160.0;
            cells(ui, &[head, 150.0], |ui, i| {
                if i == 0 {
                    ui.label(RichText::new(&def.name).font(strong(17.0)));
                    let counts = match def.weight {
                        0.0 => "A worksheet, so it doesn't count towards the fit score.".into(),
                        w => format!("Counts for {w}% of the fit score."),
                    };
                    ui.add(Label::new(RichText::new(format!("{} {counts}", def.question)).weak()).wrap());
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = match (&result, running) {
                        (_, true) => "Running…",
                        (Some(_), _) => "Run again",
                        _ => "Run",
                    };
                    let button = if result.is_none() { primary(text) } else { Button::new(text) };
                    // Saved first: what was just typed is also something to ask about.
                    if ui.add_enabled(!running, button).clicked() && self.flush() {
                        if self.result(&def.id).is_some_and(|r| r.model == "edited") {
                            self.dialog = Dialog::RunAgain(job.clone());
                        } else {
                            self.start(&ui.ctx().clone(), job.clone());
                        }
                    }
                    if let Some(r) = result.as_ref().filter(|_| def.weight > 0.0) {
                        ui.label(RichText::new(r.score.to_string()).font(strong(24.0)));
                    }
                });
            });
            ui.add_space(8.0);
            let Some(result) = &result else {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    if running {
                        ui.spinner();
                    }
                    let text = if running { "This takes up to a minute." } else { "Not run yet." };
                    ui.label(RichText::new(text).weak());
                    ui.add_space(40.0);
                });
                return;
            };
            if evaluation::score(&def.id, &result.data).is_err() {
                ui.label(RichText::new("This result is damaged. Run it again.").weak());
                return;
            }
            let mut data = self.analysis.data.take().unwrap_or_else(|| result.data.clone());
            ui.add(Label::new(text(&data, "summary")).wrap());
            ui.add_space(10.0);
            // The new answer would replace whatever is changed while it runs.
            // Ids of their own for each niche, or undo would bring back the text of another one.
            let ids = ui.push_id((&node.id, node.created_at, &def.id), |ui| {
                ui.add_enabled_ui(!running, |ui| view(ui, &def.id, &mut data)).inner
            });
            if ids.inner {
                (self.analysis.changed, self.analysis.failed) = (true, false);
            }
            self.analysis.data = Some(data);
            // Stored once the number is let go of or the field is left, not on every step in between.
            let busy = ui.ctx().egui_is_using_pointer() || ui.memory(|m| m.focused().is_some());
            if self.analysis.changed && !self.analysis.failed && !busy {
                self.flush_analysis();
            }
            ui.add_space(10.0);
            let date = chrono::DateTime::from_timestamp_millis(result.updated_at).unwrap_or_default();
            let date = date.with_timezone(&chrono::Local).format("%-d %B %Y");
            let by =
                if result.model == "edited" { "Edited by you".into() } else { format!("Written by {}", result.model) };
            let hint = if def.weight > 0.0 { " Change any number and the score follows." } else { "" };
            ui.label(small(format!("{by} on {date}.{hint}")).weak());
        });
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

fn number(ui: &mut Ui, item: &mut Value, key: &str, name: &str, range: RangeInclusive<f64>) -> bool {
    let mut value = item[key].as_f64().unwrap_or(*range.start());
    let speed = if *range.end() <= 1.0 { 0.005 } else { 0.05 };
    let field = DragValue::new(&mut value).range(range).speed(speed).max_decimals(if speed < 0.01 { 3 } else { 1 });
    let field = field.custom_formatter(|v, _| ((v * 1000.0).round() / 1000.0).to_string());
    let field = ui.add_sized(vec2(56.0, 26.0), field);
    field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    let changed = field.on_hover_text("Drag, or click to type").changed();
    if changed {
        item[key] = json!(value);
    }
    changed
}

fn wrapped(ui: &mut Ui, text: impl Into<egui::WidgetText>) {
    ui.add(Label::new(text).wrap());
}

/// Items with a rating behind them.
fn rated(ui: &mut Ui, data: &mut Value, list: &str, meters: bool) -> bool {
    let p = Palette::of(ui.visuals());
    let mut changed = false;
    for item in data[list].as_array_mut().into_iter().flatten() {
        let name = text(item, "name");
        let width = ui.available_width() - 80.0;
        cells(ui, &[width, 60.0], |ui, i| match i {
            0 => {
                ui.label(RichText::new(&name).font(strong(13.5)));
                if meters {
                    charts::meter(ui, width, item["score"].as_f64().unwrap_or(0.0), 10.0, &name, p.violet);
                }
                wrapped(ui, small(text(item, "reason")).weak());
            }
            _ => changed |= number(ui, item, "score", &name, 1.0..=10.0),
        });
        ui.add_space(4.0);
    }
    changed
}

/// One finished analysis. Every rating can be changed. Returns whether one was.
fn view(ui: &mut Ui, framework: &str, data: &mut Value) -> bool {
    let p = Palette::of(ui.visuals());
    let mut changed = false;
    match framework {
        "swot" => {
            let blocks = [
                [("strengths", "Strengths (yours)"), ("weaknesses", "Weaknesses (yours)")],
                [("opportunities", "Opportunities (the market's)"), ("threats", "Threats (the market's)")],
            ];
            for row in blocks {
                ui.columns(2, |columns| {
                    for (ui, (key, name)) in columns.iter_mut().zip(row) {
                        tile(ui, |ui| {
                            ui.label(RichText::new(name).font(strong(13.5)));
                            for item in data[key].as_array_mut().into_iter().flatten() {
                                let point = text(item, "point");
                                let width = ui.available_width() - 70.0;
                                cells(ui, &[width, 58.0], |ui, i| match i {
                                    0 => wrapped(ui, &point),
                                    _ => {
                                        let name = format!("Impact of {point}");
                                        changed |= number(ui, item, "impact", &name, 1.0..=10.0);
                                    }
                                });
                            }
                        });
                    }
                });
            }
        }
        "vrio" => {
            let rest = 4.0 * 92.0;
            let widths = [ui.available_width() - rest, 84.0, 84.0, 84.0, 84.0];
            cells(ui, &widths, |ui, i| {
                wrapped(ui, small(["Resource", "Valuable", "Rare", "Hard to copy", "Ready to use"][i]).weak());
            });
            ui.separator();
            for item in data["resources"].as_array_mut().into_iter().flatten() {
                let name = text(item, "name");
                cells(ui, &widths, |ui, i| {
                    if i == 0 {
                        wrapped(ui, RichText::new(&name).font(strong(13.5)));
                        wrapped(ui, small(text(item, "note")).weak());
                        return;
                    }
                    let key = ["valuable", "rare", "inimitable", "organized"][i - 1];
                    let mut on = item[key].as_bool().unwrap_or(false);
                    if check(ui, &mut on, "", &format!("{name}: {key}")).changed() {
                        item[key] = json!(on);
                        changed = true;
                    }
                });
                ui.separator();
            }
        }
        "porters-5" => {
            let width = ui.available_width() - 346.0;
            cells(ui, &[336.0, width.max(240.0)], |ui, i| match i {
                0 => charts::radar(ui, &charts::named(data, "forces", "score")),
                _ => {
                    ui.label(small("10 = badly hurts profits").weak());
                    changed |= rated(ui, data, "forces", false);
                }
            });
        }
        "barriers" => {
            let hint = "10 = nearly impossible for you. Some barrier is good: around 3 scores best, because it also \
                        keeps others out.";
            wrapped(ui, small(hint).weak());
            changed |= rated(ui, data, "barriers", true);
        }
        "tam-sam-som" => {
            let sizes = [
                ("tam", "TAM", "Everyone who could buy", None),
                ("sam", "SAM", "The part you could serve", Some(("tam", "TAM"))),
                ("som", "SOM", "What you could win in 3 years", Some(("sam", "SAM"))),
            ];
            ui.columns(3, |columns| {
                for (ui, (key, name, meaning, of)) in columns.iter_mut().zip(sizes) {
                    tile(ui, |ui| {
                        let mut value = data[key].as_f64().unwrap_or(0.0);
                        wrapped(ui, small(format!("{name}: {meaning}")).weak());
                        ui.label(RichText::new(charts::money(value)).font(strong(23.0)));
                        let part = of.map(|(of, name)| {
                            format!(", {} of {name}", charts::percent(value, data[of].as_f64().unwrap_or(0.0)))
                        });
                        ui.label(small(format!("a year{}", part.unwrap_or_default())).weak());
                        let field = DragValue::new(&mut value)
                            .range(0.0..=1e13)
                            .speed(data[key].as_f64().unwrap_or(0.0) / 200.0 + 1.0)
                            .prefix("$")
                            .custom_formatter(|v, _| charts::grouped(v))
                            .custom_parser(|t| t.replace(['$', ',', ' '], "").parse().ok());
                        let field = ui.add_sized(vec2(ui.available_width(), 28.0), field);
                        let label = format!("{name} in dollars");
                        field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, &label));
                        if field.changed() {
                            data[key] = json!(value.round());
                            changed = true;
                        }
                    });
                }
            });
            ui.add_space(6.0);
            wrapped(ui, text(data, "method"));
            for assumption in data["assumptions"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                wrapped(ui, RichText::new(format!("•  {assumption}")).weak());
            }
        }
        "jtbd" => {
            let widths = [ui.available_width() - 3.0 * 98.0, 90.0, 90.0, 90.0];
            cells(ui, &widths, |ui, i| {
                ui.label(small(["Job", "Importance", "Served today", "Unmet"][i]).weak());
            });
            ui.separator();
            for item in data["jobs"].as_array_mut().into_iter().flatten() {
                let job = text(item, "job");
                cells(ui, &widths, |ui, i| match i {
                    0 => {
                        wrapped(ui, &job);
                        ui.label(small(text(item, "kind")).weak());
                    }
                    1 => changed |= number(ui, item, "importance", &format!("Importance of {job}"), 1.0..=10.0),
                    2 => changed |= number(ui, item, "satisfaction", &format!("How well served: {job}"), 1.0..=10.0),
                    _ => {
                        let value = |key: &str| item[key].as_f64().unwrap_or(0.0);
                        let unmet = (value("importance") - value("satisfaction")).max(0.0);
                        charts::meter(ui, 88.0, unmet, 10.0, "Unmet need", p.violet);
                    }
                });
                ui.separator();
            }
        }
        "blue-ocean" => {
            let you = charts::named(data, "factors", "you");
            let factors: Vec<_> = charts::named(data, "factors", "industry")
                .into_iter()
                .zip(you)
                .map(|((name, industry), (_, you))| (name, industry, you))
                .collect();
            charts::strategy(ui, &factors);
            let widths = [150.0, 70.0, 70.0, (ui.available_width() - 314.0).max(160.0)];
            cells(ui, &widths, |ui, i| {
                ui.label(small(["Factor", "Industry", "You", "What to do"][i]).weak());
            });
            ui.separator();
            for item in data["factors"].as_array_mut().into_iter().flatten() {
                let name = text(item, "name");
                cells(ui, &widths, |ui, i| match i {
                    0 => wrapped(ui, RichText::new(&name).font(strong(13.5))),
                    1 => changed |= number(ui, item, "industry", &format!("Industry: {name}"), 0.0..=10.0),
                    2 => changed |= number(ui, item, "you", &format!("You: {name}"), 0.0..=10.0),
                    _ => {
                        let action = text(item, "action");
                        let first = action.chars().next().map_or(0, char::len_utf8);
                        let action = action[..first].to_uppercase() + &action[first..];
                        ui.label(RichText::new(action).font(strong(13.0)));
                        wrapped(ui, RichText::new(text(item, "why")).weak());
                    }
                });
                ui.separator();
            }
        }
        "bcg" => {
            let width = (ui.available_width() - 340.0).max(220.0);
            cells(ui, &[326.0, width], |ui, i| {
                let value = |key: &str| data[key].as_f64().unwrap_or(0.0);
                if i == 0 {
                    charts::bcg(ui, value("marketGrowthPct"), value("relativeShare"));
                    return;
                }
                ui.label("Market growth, % a year");
                changed |= number(ui, data, "marketGrowthPct", "Market growth", -50.0..=500.0);
                ui.add_space(6.0);
                wrapped(ui, "Share against the biggest rival (1 = equal)");
                changed |= number(ui, data, "relativeShare", "Relative share", 0.0..=1.0);
                ui.add_space(6.0);
                wrapped(ui, RichText::new(text(data, "reason")).weak());
            });
        }
        _ => {
            let blocks = [
                [("problem", "Problem"), ("solution", "Solution"), ("uniqueValueProposition", "Unique value")],
                [("customerSegments", "Customer segments"), ("channels", "Channels"), ("keyMetrics", "Key metrics")],
                [
                    ("costStructure", "Cost structure"),
                    ("revenueStreams", "Revenue streams"),
                    ("unfairAdvantage", "Unfair advantage"),
                ],
            ];
            for row in blocks {
                ui.columns(3, |columns| {
                    for (ui, (key, name)) in columns.iter_mut().zip(row) {
                        ui.label(RichText::new(name).font(strong(13.0)));
                        let mut value = text(data, key);
                        let field = TextEdit::multiline(&mut value).desired_rows(6).hint_text("Empty");
                        let field = ui.add(field.desired_width(f32::INFINITY).margin(Margin::same(10)));
                        field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, name));
                        if field.changed() {
                            data[key] = json!(value);
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
            }
        }
    }
    changed
}
