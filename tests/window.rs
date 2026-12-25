//! Uses the whole window like a person would, without opening one and with a stand-in for the AI.
//! Set SHOTS to a folder to also save pictures of each step.
use eframe::egui::{
    Event, Key, Modifiers, PointerButton, Pos2, ResizeDirection, Theme, ViewportCommand, ViewportId, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kervana::ui::{App, Job, Mode, Replace, Side};
use kervana::{db, evaluate};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

const SIZE: eframe::egui::Vec2 = vec2(1400.0, 900.0);

/// A niche with this in its note gets its answers late.
const SLOW: &str = "takes a while";

/// What the stand-in answers, recognised by the question. Long texts, because real ones are.
fn answer(asked: &str) -> Value {
    let reason = "Large chains already sell this cheaply, and a newcomer without a known name has to win every \
                  single customer through referrals or paid ads.";
    let rated = |names: &[&str]| -> Vec<Value> {
        let score = |i: usize| [7, 5, 8, 4, 2, 6][i % 6];
        names.iter().enumerate().map(|(i, n)| json!({"name": n, "score": score(i), "reason": reason})).collect()
    };
    let points = |a: f64, b: f64| {
        json!([
            {"point": "Knows the daily work inside a pharmacy, including how refills are handled", "impact": a},
            {"point": "Can build the first version without hiring anyone", "impact": b},
            {"point": "Little money for advertising in the first year", "impact": 5},
        ])
    };
    let summary = "The need is real and paid for today, but the market is crowded. It only works for someone who can \
                   reach these customers without paying for ads.";
    let mut out = match asked {
        a if a.contains("suggest 3-5 sub-niches") => json!({"suggestions": [
            {"label": "Balance training after a hip replacement", "description": "Short home sessions for the months after surgery.",
             "pain_points": ["Afraid of falling again"], "audiences": ["People over 65", "Their children"],
             "competition_level": "low", "keywords": ["hip", "balance"]},
            {"label": "Strength at home without equipment", "description": "Ten minutes a day, no gear.",
             "pain_points": [], "audiences": [], "competition_level": "high", "keywords": []},
        ]}),
        a if a.contains("\"pain_points\"") => json!({"pain_points": [
            {"frustration": "Programmes assume you can get down on the floor", "user_quote": "I can't get back up again",
             "why_solutions_fail": "They were made for younger people", "severity": 8},
        ]}),
        a if a.contains("\"validation\"") => json!({"validation": {"market_depth": 0.7, "competition_intensity": 0.6,
            "pain_severity": 0.8, "monetization_potential": 0.5, "final_score": 62, "summary": summary}}),
        a if a.contains("\"strengths\"") => json!({"strengths": points(8.0, 6.0), "weaknesses": points(4.0, 7.0),
            "opportunities": points(7.0, 7.0), "threats": points(6.0, 5.0)}),
        a if a.contains("\"resources\"") => json!({"resources": [
            {"name": "Pharmacy experience", "valuable": true, "rare": true, "inimitable": false, "organized": true, "note": reason},
            {"name": "Programming", "valuable": true, "rare": false, "inimitable": false, "organized": true, "note": "Common."},
        ]}),
        a if a.contains("\"forces\"") => json!({"forces":
            rated(&["Rivalry", "New entrants", "Substitutes", "Buyer power", "Supplier power"])}),
        a if a.contains("\"barriers\"") => json!({"barriers":
            rated(&["Capital needed", "Regulation", "Brand loyalty", "Switching costs", "Distribution", "Economies of scale"])}),
        a if a.contains("\"tam\"") => json!({"tam": 4.2e9, "sam": 1.8e8, "som": 1.2e6, "method": reason,
            "assumptions": ["One in five people over 60 exercises at home", "They pay $15 a month"]}),
        a if a.contains("\"jobs\"") => json!({"jobs": [
            {"job": "When I come home after surgery, I want to know which movements are safe, so I can get strong without fear",
             "kind": "emotional", "importance": 9, "satisfaction": 3},
            {"job": "When my mother lives alone, I want to see that she trains", "kind": "social", "importance": 6, "satisfaction": 7},
        ]}),
        a if a.contains("\"factors\"") => {
            json!({"factors": ([("Price", 7, 4, "reduce"), ("Safety", 3, 9, "raise"), ("Variety", 8, 3, "reduce"), ("Live coaching", 2, 6, "create"),
             ("Equipment", 6, 0, "eliminate"), ("Family updates", 0, 8, "create"), ("Doctor referrals", 1, 7, "create")]
            .map(|(name, industry, you, action)| json!({"name": name, "industry": industry, "you": you, "action": action, "why": reason})))})
        }
        a if a.contains("marketGrowthPct") => json!({"marketGrowthPct": 12, "relativeShare": 0.05, "reason": reason}),
        _ => {
            json!({"problem": "Falls after surgery", "customerSegments": "People over 65 at home", "uniqueValueProposition": "Safe from day one",
            "solution": reason, "channels": "Physiotherapists", "revenueStreams": "$15 a month", "costStructure": "Video, support",
            "keyMetrics": "Sessions a week", "unfairAdvantage": ""})
        }
    };
    out["summary"] = json!(summary);
    out
}

fn serve(listener: TcpListener) {
    for stream in listener.incoming() {
        std::thread::spawn(move || {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut line, mut length) = (String::new(), 0);
            let mut path = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                if path.is_empty() {
                    path = line.clone();
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            // Time for the test to do something else in the meantime.
            if String::from_utf8_lossy(&body).contains(SLOW) {
                std::thread::sleep(Duration::from_millis(500));
            }
            let asked: Value = serde_json::from_slice(&body).unwrap();
            let reply = if path.contains("embeddings") {
                let text = asked["input"].as_str().unwrap();
                json!({"data": [{"embedding": [text.len() as f64, 100.0, 1.0]}]})
            } else {
                let system = asked["messages"][0]["content"].as_str().unwrap();
                let text = match asked["response_format"] {
                    Value::Null => {
                        "## Who buys first\n\n- **People over 65** who just had surgery\n- Their children\n\n\
                                    | Segment | Size |\n|---|---|\n| Hip | 400,000 |\n| Knee | 700,000 |"
                            .to_string()
                    }
                    _ => answer(system).to_string(),
                };
                json!({"choices": [{"message": {"content": text}, "finish_reason": "stop"}]})
            }
            .to_string();
            let head = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close";
            write!(stream, "{head}\r\nContent-Length: {}\r\n\r\n{reply}", reply.len()).unwrap();
        });
    }
}

/// Points the app at the stand-in, so no test can reach a real provider.
fn stand_in() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || serve(listener));
        // Safe here: every test calls this before it does anything else.
        unsafe {
            for name in ["ANTHROPIC_API_KEY", "GEMINI_API_KEY"] {
                std::env::remove_var(name);
            }
            std::env::set_var("OPENAI_API_KEY", "test");
            std::env::set_var("OPENAI_API_BASE", address);
        }
    });
}

struct Window<'a> {
    h: Harness<'a, App>,
    folder: PathBuf,
    _lock: std::fs::File,
}

impl Window<'_> {
    fn open(name: &str, theme: Theme) -> Self {
        stand_in();
        let folder = std::env::temp_dir().join(format!("kervana-{name}-{}", std::process::id()));
        // A run that was stopped leaves its folder behind, and process ids come back.
        _ = std::fs::remove_dir_all(&folder);
        let (conn, lock) = kervana::open(&folder.join("map.db"), None).unwrap();
        let mut h = Harness::builder()
            .with_size(SIZE)
            .with_max_steps(60)
            .with_theme(theme)
            .build_eframe(|cc| App::new(&cc.egui_ctx, conn, None).unwrap());
        h.run_ok();
        Self { h, folder, _lock: lock }
    }
    fn close(self) {
        let Self { h, folder, _lock } = self;
        drop((h, _lock));
        std::fs::remove_dir_all(folder).unwrap();
    }
    fn stored(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.folder.join("map.db")).unwrap()
    }
    fn shot(&mut self, name: &str) {
        self.h.run_ok();
        if let Some(folder) = std::env::var_os("SHOTS") {
            std::fs::create_dir_all(&folder).unwrap();
            self.h.render().unwrap().save(Path::new(&folder).join(format!("{name}.png"))).unwrap();
        }
    }
    fn app(&self) -> &App {
        self.h.state()
    }
    fn click(&mut self, label: &str) {
        self.h.get_by_label(label).click();
        self.h.run_ok();
    }
    fn click_with(&mut self, label: &str) {
        self.h.get_by_label_contains(label).click();
        self.h.run_ok();
    }
    fn write(&mut self, label: &str, text: &str) {
        // A heading above it can have the same text.
        self.h.get_all_by_label(label).last().expect(label).focus();
        self.h.run_ok();
        self.h.get_all_by_label(label).last().unwrap().type_text(text);
        self.h.run_ok();
    }
    fn step(&mut self, step: usize) {
        let title = &evaluate::STEPS[step - 1].title;
        self.click_with(&format!("{step}. {title}, "));
    }
    /// Long enough for text to be saved.
    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(600));
        self.h.run_ok();
    }
    fn wait_for_the_ai(&mut self) {
        let start = Instant::now();
        while !self.app().running.is_empty() {
            assert!(start.elapsed() < Duration::from_secs(30), "still running: {:?}", self.app().running);
            std::thread::sleep(Duration::from_millis(20));
            self.h.run_ok();
        }
        self.h.run_ok();
    }
    fn select(&mut self, id: &str) {
        self.h.state_mut().select(Some(id));
        self.h.run_ok();
    }
    fn undo(&mut self) {
        self.h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        self.h.run_ok();
    }
    fn start(&mut self, job: Job) {
        let ctx = self.h.ctx.clone();
        self.h.state_mut().start(&ctx, job);
    }
    fn mode(&mut self, mode: Mode) {
        self.h.state_mut().set_mode(mode);
        self.h.run_ok();
    }
    /// Where on the screen a card is.
    fn at(&self, id: &str) -> Pos2 {
        let node = self.app().node(id).unwrap();
        self.app().view.screen(Pos2::new(node.x as f32 + 30.0, node.y as f32 + 20.0))
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.h.event(Event::PointerMoved(from));
        self.h.run_ok();
        self.h.event(button(from, true));
        self.h.run_ok();
        for step in 1..=5 {
            self.h.event(Event::PointerMoved(from + (to - from) * (step as f32 / 5.0)));
            self.h.run_ok();
        }
        self.h.event(button(to, false));
        self.h.run_ok();
    }
}

#[test]
fn map_notes_and_research() {
    let mut w = Window::open("map", Theme::Dark);
    w.shot("1-first-start");
    assert_eq!(w.app().nodes.len(), 4);

    // Clicking a card selects it, dragging moves it.
    let (from, before) = (w.at("health"), w.app().node("health").unwrap().x);
    w.drag(from, from + vec2(-60.0, 90.0));
    assert!(w.app().node("health").unwrap().x < before);
    assert_eq!(w.app().selected.as_deref(), Some("health"));

    // Add one under it.
    w.click_with("Add niche");
    w.shot("2-add");
    w.write("Name of the niche", "Home fitness for people over 60 who had surgery");
    w.click("Add");
    let id = w.app().selected.clone().unwrap();
    assert_eq!(w.app().node(&id).unwrap().parent_id.as_deref(), Some("health"));
    assert_eq!(w.app().edges.iter().filter(|e| e.target_id == id).count(), 1);

    // Write a note. It is stored after a pause.
    w.write("Text of Note", "# Idea\n\nTrain **safely** at home, see [[Wealth]] and [[Physiotherapists]].");
    w.pause();
    let markdown = db::get_node(&w.stored(), &id).unwrap().markdown;
    assert!(markdown.contains("**safely**"), "{markdown}");
    w.click("Read");
    w.shot("3-note");

    // Research, and adding what it found.
    w.h.state_mut().side = Some(Side::Research);
    w.h.run_ok();
    w.click_with("Suggest sub-niches");
    w.wait_for_the_ai();
    w.shot("4-suggestions");
    w.click("Add Balance training after a hip replacement");
    let under = w.app().nodes.iter().filter(|n| n.parent_id.as_ref() == Some(&id)).count();
    assert_eq!(under, 1);
    let ctx = w.h.ctx.clone();
    for kind in ["PAIN_POINTS", "VALIDATE"] {
        w.h.state_mut().start(&ctx, Job::Research(id.clone(), kind));
        w.wait_for_the_ai();
    }
    assert_eq!(w.app().node(&id).unwrap().validation_score, Some(62.0));
    w.click("Validation");
    w.shot("5-validation");

    // Similar niches.
    w.h.state_mut().start(&ctx, Job::Index);
    w.wait_for_the_ai();
    w.h.state_mut().start(&ctx, Job::Similar(id.clone()));
    w.wait_for_the_ai();
    w.shot("6-similar");
    w.click("Close");

    // Totals, and the dialogs behind the menu.
    w.click("Totals");
    w.shot("8-totals");
    for (item, name) in [("Import from Obsidian", "9-import"), ("AI keys", "9-keys")] {
        w.click("Import and export");
        w.click_with(item);
        w.shot(name);
        w.h.key_press(Key::Escape);
        w.h.run_ok();
    }

    // Search finds it by name.
    w.write("Search", "surgery");
    w.shot("8-search");
    w.h.key_press(Key::Enter);
    w.h.run_ok();
    assert_eq!(w.app().selected.as_ref(), Some(&id));

    // Delete it with what is under it.
    w.select(&id);
    w.h.key_press(Key::Delete);
    w.h.run_ok();
    w.shot("7-delete");
    w.click("Delete");
    assert_eq!(w.app().nodes.len(), 4);
    assert_eq!(db::get_all_nodes(&w.stored()).unwrap().len(), 4);
    w.close();
}

#[test]
fn judge_and_plan() {
    let mut w = Window::open("judge", Theme::Light);
    w.click_with("  Evaluate");
    w.shot("10-table");
    w.click("Fill in your profile");
    w.write("What can you build or do?", "Rust\nSelling to pharmacies");
    w.shot("11-profile");
    w.click("Save");
    let profile = evaluate::founder(&w.stored()).unwrap().unwrap();
    assert_eq!(profile["technicalSkills"], json!(["Rust", "Selling to pharmacies"]));

    w.h.get_all_by_label("Health").last().unwrap().click();
    w.h.run_ok();
    w.shot("12-nothing-run");
    w.click_with("Run all");
    w.wait_for_the_ai();
    assert_eq!(w.app().detail.evaluation.results.len(), 9);
    let fit = w.app().node("health").unwrap().fit_score;
    assert!(fit.is_some());
    for (i, f) in evaluate::FRAMEWORKS.iter().enumerate() {
        w.h.get_all_by_label_contains(&f.name).next().unwrap().click();
        w.h.run_ok();
        w.shot(&format!("13-{i}-{}", f.id));
    }

    // Change a rating by dragging it. The score follows, and running again asks first.
    w.click_with("SWOT");
    let label = "Impact of Can build the first version without hiring anyone";
    let at = w.h.get_all_by_label(label).next().unwrap().rect().center();
    w.drag(at, at + vec2(80.0, 0.0));
    let swot = |w: &Window| w.app().detail.evaluation.results.iter().find(|r| r.framework == "swot").unwrap().clone();
    assert_eq!(swot(&w).model, "edited");
    assert_ne!(w.app().node("health").unwrap().fit_score, fit);
    w.click("Run again");
    w.shot("14-run-again");
    w.click("Cancel");
    assert_eq!(swot(&w).model, "edited");

    // Draft a step, accept it, change it later and see what builds on it flagged.
    w.mode(Mode::Execute);
    w.shot("15-step");
    w.click_with("Draft with AI");
    w.wait_for_the_ai();
    assert!(w.app().step.content.contains("People over 65"));
    w.shot("16-draft");
    w.click("Accept and continue");
    assert_eq!(w.app().step.step, 2);
    w.write("Text of Your plan", "People who just had a hip replacement.");
    w.pause();
    w.click("Accept and continue");
    // A second draft is offered, not forced on what is there.
    w.step(1);
    let before = w.app().step.content.clone();
    w.click_with("Draft with AI");
    w.wait_for_the_ai();
    assert_eq!(w.app().step.content, before);
    w.shot("17-second-draft");
    w.click("Add below mine");
    assert_eq!(w.app().step.content.matches("People over 65").count(), 2);
    w.step(2);
    w.shot("18-flagged");
    assert!(w.h.query_by_label_contains("Accept again").is_some());

    w.mode(Mode::Evaluate);
    w.h.state_mut().select(None);
    w.shot("19-table");
    w.close();
}

#[test]
fn a_failure_is_shown() {
    let mut w = Window::open("failure", Theme::Dark);
    let ctx = w.h.ctx.clone();
    w.h.state_mut().start(&ctx, Job::Similar("gone".into()));
    w.wait_for_the_ai();
    assert!(w.h.query_by_label_contains("Similar niches:").is_some());
    w.shot("20-error");
    w.close();
}

/// Ctrl+Z works on the text in front of you, never with the text of the niche or step before it.
#[test]
fn undo_stays_with_its_own_text() {
    let mut w = Window::open("undo", Theme::Dark);
    let read = |w: &Window, id: &str| db::get_node(&w.stored(), id).unwrap();
    w.select("health");
    w.h.state_mut().set_mode(Mode::Explore);
    let own = [read(&w, "health").markdown, read(&w, "wealth").markdown];
    for id in ["health", "wealth"] {
        w.select(id);
        if let Some(button) = w.h.query_by_label("Write") {
            button.click();
            w.h.run_ok();
        }
        w.write("Text of Note", &format!("Typed in {id}. "));
        w.pause();
    }
    for _ in 0..6 {
        w.undo();
        assert!(!w.app().note.text.contains("health") && !w.app().note.text.contains("Physical"));
    }
    w.pause();
    assert!(read(&w, "health").markdown.contains("Typed in health."));
    let wealth = read(&w, "wealth").markdown;
    assert!(!wealth.contains("health") && !wealth.contains(&own[0]), "{wealth}");
    assert_eq!(wealth, own[1], "undo did nothing");

    w.mode(Mode::Execute);
    for step in [1, 2] {
        w.step(step);
        w.write("Text of Your plan", &format!("Plan {step}"));
        w.pause();
    }
    for _ in 0..6 {
        w.undo();
        assert!(!w.app().step.content.contains("Plan 1"));
    }
    w.pause();
    let steps = evaluate::steps(&w.stored(), "wealth").unwrap();
    assert_eq!((steps[0].content.as_str(), steps[1].content.as_str()), ("Plan 1", ""));

    // The canvas is a worksheet with text fields as well.
    for id in ["health", "wealth"] {
        evaluate::save_result(&w.stored(), id, "lean-canvas", &json!({"problem": id}), "m").unwrap();
    }
    w.mode(Mode::Evaluate);
    for id in ["health", "relationships", "wealth"] {
        w.select(id);
        w.click_with("Lean Canvas");
        if id != "relationships" {
            w.write("Problem", " typed");
            w.pause();
        }
    }
    for _ in 0..6 {
        w.undo();
    }
    w.select("health");
    let problem = |id: &str| evaluate::evaluation(&w.stored(), id).unwrap().results[0].data["problem"].clone();
    assert!(problem("health").as_str().unwrap().contains("typed"));
    assert_eq!(problem("wealth"), "wealth");
    w.close();
}

#[test]
fn text_that_cannot_be_saved_stays() {
    let mut w = Window::open("unsaved", Theme::Light);
    w.select("health");
    w.click("Write");
    let full = "CREATE TRIGGER full BEFORE UPDATE OF markdown ON nodes BEGIN SELECT RAISE(ABORT, 'disk is full'); END";
    w.stored().execute_batch(full).unwrap();
    w.write("Text of Note", "The only copy. ");
    w.select("wealth");
    w.shot("21-unsaved");
    assert_eq!(w.app().selected.as_deref(), Some("health"));
    assert!(w.app().note.text.contains("The only copy."));
    w.click("Keep it");
    w.shot("22-unsaved-note");

    // It works again, so nothing was lost.
    w.stored().execute_batch("DROP TRIGGER full").unwrap();
    w.select("wealth");
    assert_eq!(w.app().selected.as_deref(), Some("wealth"));
    assert!(db::get_node(&w.stored(), "health").unwrap().markdown.contains("The only copy."));

    // Or the user lets go of it.
    w.stored().execute_batch(full).unwrap();
    w.click("Write");
    w.write("Text of Note", "Not needed. ");
    w.select("health");
    w.click("Discard my change");
    w.select("health");
    assert_eq!(w.app().selected.as_deref(), Some("health"));
    w.close();
}

#[test]
fn answers_that_come_late() {
    let mut w = Window::open("late", Theme::Dark);
    let slow = Some(vec![SLOW.to_string()]);
    let slow = db::UpdateNodeInput { markdown: Some(SLOW.into()), pain_points: slow, ..Default::default() };
    db::update_node(&w.stored(), "health", &slow).unwrap();

    // One analysis of another niche doesn't stop "Run all".
    w.mode(Mode::Evaluate);
    w.start(Job::Framework("health".into(), "swot".into()));
    w.select("wealth");
    w.click_with("Run all");
    w.wait_for_the_ai();
    assert_eq!(w.app().detail.evaluation.results.len(), 9);

    // Similar niches wait until the form is finished.
    w.mode(Mode::Explore);
    w.start(Job::Similar("health".into()));
    w.click_with("Add niche");
    w.write("Name of the niche", "Half a name");
    w.wait_for_the_ai();
    assert!(w.h.query_by_label("Similar niches").is_none());
    w.click("Add");
    w.h.run_ok();
    assert!(w.h.query_by_label("Similar niches").is_some());
    w.click("Close");

    // The map is replaced while the AI works on the old one.
    let canvas = w.folder.join("new.canvas");
    let text = r#"{"nodes":[{"id":"health","type":"text","text":"Another Health","x":0,"y":0,"width":1,"height":1}],"edges":[]}"#;
    std::fs::write(&canvas, text).unwrap();
    w.start(Job::Research("health".into(), "VALIDATE"));
    w.start(Job::Step("health".into(), 1));
    // Both have read the old text by now.
    std::thread::sleep(Duration::from_millis(200));
    let (ctx, folder) = (w.h.ctx.clone(), w.folder.clone());
    w.h.state_mut().import(canvas.to_str().unwrap(), folder.to_str().unwrap(), Replace::Everything, &ctx).unwrap();
    w.wait_for_the_ai();
    let node = db::get_node(&w.stored(), "health").unwrap();
    assert_eq!((node.label.as_str(), node.validation_score), ("Another Health", None));
    w.select("health");
    w.mode(Mode::Execute);
    assert_eq!(w.app().step.content, "");
    assert!(evaluate::steps(&w.stored(), "health").unwrap().is_empty());
    w.close();
}

#[test]
fn unusual_results_and_fresh_edits() {
    let mut w = Window::open("unusual", Theme::Light);
    let factor =
        json!({"factors": [{"name": "Preis", "industry": 5, "you": 2, "action": "éliminer", "why": "zu teuer"}]});
    evaluate::save_result(&w.stored(), "health", "blue-ocean", &factor, "m").unwrap();
    evaluate::save_result(&w.stored(), "health", "lean-canvas", &json!({"problem": "Falls"}), "m").unwrap();
    // Older versions stored answers like this one.
    let old = r#"INSERT INTO framework_results VALUES ('health', 'vrio', 10, '{"resources": ["Experience"]}', 'm', 0)"#;
    w.stored().execute_batch(old).unwrap();
    w.mode(Mode::Evaluate);
    w.select("health");
    w.click_with("Blue Ocean");
    assert!(w.h.query_by_label("Éliminer").is_some());
    w.click_with("VRIO");
    assert!(w.h.query_by_label_contains("This result is damaged").is_some());

    // Typed a moment ago, so "Run again" has to ask.
    w.click_with("Lean Canvas");
    w.write("Problem", "Mine: ");
    w.click("Run again");
    assert!(w.h.query_by_label("Run it again?").is_some());
    w.click("Cancel");
    let stored = evaluate::evaluation(&w.stored(), "health").unwrap().results;
    let canvas = stored.iter().find(|r| r.framework == "lean-canvas").unwrap();
    assert!(canvas.data["problem"].as_str().unwrap().contains("Mine"));
    w.close();
}

const FULL: &str = "CREATE TRIGGER full BEFORE UPDATE OF markdown, fit_score ON nodes
                    BEGIN SELECT RAISE(ABORT, 'disk is full'); END";

#[test]
fn a_full_disk_never_costs_text() {
    let mut w = Window::open("full", Theme::Dark);
    evaluate::save_result(&w.stored(), "health", "lean-canvas", &json!({"problem": "Falls"}), "m").unwrap();
    evaluate::write_step(&w.stored(), "health", 2, "", "My saved plan", false).unwrap();
    w.select("health");
    w.click("Write");
    w.stored().execute_batch(FULL).unwrap();
    w.write("Text of Note", "The only copy. ");

    // Nothing else can be opened or moved, so there is never more than one text at stake.
    w.click_with("  Execute");
    assert_eq!(w.app().mode, Mode::Explore);
    w.click("Keep it");
    let (at, before) = (w.at("wealth"), w.app().nodes.clone());
    w.drag(at, at + vec2(80.0, 40.0));
    w.click("Keep it");
    let place = |nodes: &[db::MarketNode]| nodes.iter().map(|n| (n.x, n.y)).collect::<Vec<_>>();
    assert_eq!(place(&w.app().nodes), place(&before));

    // The last letters and the click on the close button can come together.
    w.h.get_by_label("Text of Note").focus();
    w.h.run_ok();
    w.h.event(Event::Text("Bye.".into()));
    let root = eframe::egui::ViewportId::ROOT;
    w.h.input_mut().viewports.entry(root).or_default().events.push(eframe::egui::ViewportEvent::Close);
    w.h.step();
    let commands = &w.h.output().viewport_output[&root].commands;
    assert!(commands.contains(&eframe::egui::ViewportCommand::CancelClose), "{commands:?}");
    assert!(w.app().note.text.contains("Bye."));
    w.h.run_ok();
    w.click("Discard my change");

    // A niche can still be read, and a change that wasn't saved isn't saved halfway.
    w.mode(Mode::Execute);
    w.step(2);
    assert_eq!(w.app().step.content, "My saved plan");
    let refused = evaluate::save_result(&w.stored(), "health", "lean-canvas", &json!({"problem": "New"}), "edited");
    assert!(refused.is_err());
    assert!(evaluate::write_step(&w.stored(), "health", 2, "", "New", false).is_err());
    assert_eq!(evaluate::evaluation(&w.stored(), "health").unwrap().results[0].data["problem"], "Falls");
    assert_eq!(evaluate::steps(&w.stored(), "health").unwrap()[0].content, "My saved plan");
    w.close();
}

/// Importing a canvas can bring a niche back with an id that was used before.
#[test]
fn a_new_niche_with_an_old_id_starts_clean() {
    let mut w = Window::open("again", Theme::Light);
    let canvas = w.folder.join("new.canvas");
    let text = r#"{"nodes":[{"id":"health","type":"text","text":"Another Health","x":0,"y":0,"width":1,"height":1}],"edges":[]}"#;
    std::fs::write(&canvas, text).unwrap();
    let import = |w: &mut Window, replace: Replace| {
        let (ctx, folder) = (w.h.ctx.clone(), w.folder.clone());
        w.h.state_mut().import(canvas.to_str().unwrap(), folder.to_str().unwrap(), replace, &ctx).unwrap();
        w.h.run_ok();
    };

    // An AI draft that waits for an answer.
    w.mode(Mode::Execute);
    w.select("health");
    w.write("Text of Your plan", "Old plan");
    w.pause();
    w.click_with("Draft with AI");
    w.wait_for_the_ai();
    assert!(w.h.query_by_label("New draft").is_some());
    db::delete_node(&w.stored(), "health").unwrap();
    import(&mut w, Replace::Nothing);
    w.select("health");
    assert_eq!(w.app().step.content, "");
    for _ in 0..4 {
        w.h.get_by_label("Text of Your plan").focus();
        w.undo();
        assert_eq!(w.app().step.content, "");
    }

    // The same for its note, and for "Run all".
    w.mode(Mode::Explore);
    w.click("Write");
    w.write("New: Tags", "old tag");
    w.pause();
    w.write("Text of Note", "Second life. ");
    w.pause();
    w.mode(Mode::Evaluate);
    // Replacing keeps the results of a niche that is in the new map too, but the old "Run all" adds nothing to it.
    let results = |w: &Window| evaluate::evaluation(&w.stored(), "health").unwrap().results.len();
    w.h.get_by_label_contains("Run all").click();
    w.h.step();
    assert!(!w.app().running.is_empty());
    let before = results(&w);
    import(&mut w, Replace::Everything);
    w.wait_for_the_ai();
    assert!(results(&w) <= before + 1, "{}", results(&w));
    w.mode(Mode::Explore);
    w.select("health");
    if let Some(write) = w.h.query_by_label("Write") {
        write.click();
        w.h.run_ok();
    }
    for _ in 0..4 {
        w.h.get_by_label("Text of Note").focus();
        w.undo();
        assert!(!w.app().note.text.contains("Second life"));
    }
    for _ in 0..4 {
        w.h.get_by_label("New: Tags").focus();
        w.undo();
        assert_eq!(w.h.get_by_label("New: Tags").value().unwrap_or_default(), "");
    }
    w.close();
}

/// The database can be written but not read for a moment. What is in memory is old then, and must not be saved.
#[test]
fn old_copies_never_overwrite_newer_work() {
    let mut w = Window::open("unread", Theme::Light);
    let hide = |w: &Window, table: &str| {
        w.stored().execute_batch(&format!("ALTER TABLE {table} RENAME TO hidden")).unwrap();
    };
    let show = |w: &Window, table: &str| {
        w.stored().execute_batch(&format!("ALTER TABLE hidden RENAME TO {table}")).unwrap();
    };
    w.mode(Mode::Execute);
    w.select("health");
    w.step(2);
    hide(&w, "research_jobs");
    w.write("Text of Your plan", "Latest");
    w.pause();
    w.h.get_by_label("Your map can't be read right now");
    assert!(w.h.query_by_label("Text of Your plan").is_none());
    w.click("Try again");
    w.shot("24-unread");
    show(&w, "research_jobs");
    w.click("Try again");
    w.step(1);
    w.step(2);
    assert_eq!(w.app().step.content, "Latest");
    w.write("What you already know", "More");
    w.pause();
    let steps = evaluate::steps(&w.stored(), "health").unwrap();
    assert_eq!((steps[0].content.as_str(), steps[0].notes.as_str()), ("Latest", "More"));

    // "Run all" stops, instead of going on without knowing what was changed by hand.
    w.mode(Mode::Evaluate);
    w.h.get_by_label_contains("Run all").click();
    w.h.step();
    evaluate::save_result(&w.stored(), "health", "lean-canvas", &json!({"problem": "Mine"}), "edited").unwrap();
    hide(&w, "research_jobs");
    w.wait_for_the_ai();
    show(&w, "research_jobs");
    w.click("Try again");
    let lean = |w: &Window| {
        let results = evaluate::evaluation(&w.stored(), "health").unwrap().results;
        results.into_iter().find(|r| r.framework == "lean-canvas").unwrap()
    };
    assert_eq!(lean(&w).data["problem"], "Mine");
    assert_eq!(
        w.app().detail.evaluation.results.iter().find(|r| r.framework == "lean-canvas").unwrap().model,
        "edited"
    );

    // The same for the map: a note that was imported again isn't replaced by the one from before.
    w.mode(Mode::Explore);
    w.select("wealth");
    let canvas = w.folder.join("new.canvas");
    let text = r#"{"nodes":[{"id":"wealth","type":"text","text":"Wealth\n\nImported","x":0,"y":0,"width":1,"height":1}],"edges":[]}"#;
    std::fs::write(&canvas, text).unwrap();
    // Work was added, so this isn't the starter map any more.
    let (ctx, folder) = (w.h.ctx.clone(), w.folder.clone());
    let (canvas, folder) = (canvas.to_str().unwrap(), folder.to_str().unwrap());
    assert!(w.h.state_mut().import(canvas, folder, Replace::StarterMap, &ctx).unwrap_err().contains("meantime"));
    assert_eq!(w.app().nodes.len(), 4);
    db::update_node(
        &w.stored(),
        "wealth",
        &db::UpdateNodeInput { markdown: Some("Newer".into()), ..Default::default() },
    )
    .unwrap();
    hide(&w, "edges");
    w.h.state_mut().unread = Some("test".into());
    w.h.run_ok();
    w.click("Try again");
    assert!(w.app().unread.is_some());
    show(&w, "edges");
    w.click("Try again");
    assert_eq!(w.app().note.text, "Newer");
    w.close();
}

/// What was on screen when reading failed belongs to the niche before, and what was half typed stays.
#[test]
fn a_failed_read_mixes_nothing_up() {
    let mut w = Window::open("mixed", Theme::Dark);
    let sql = |w: &Window, sql: &str| w.stored().execute_batch(sql).unwrap();

    // An AI draft waits for the niche with a plan. The niche before it has none.
    w.mode(Mode::Execute);
    w.select("health");
    w.write("Text of Your plan", "By hand");
    w.pause();
    w.click_with("Draft with AI");
    w.wait_for_the_ai();
    w.select("wealth");
    assert_eq!(w.app().step.content, "");
    sql(&w, "ALTER TABLE research_jobs RENAME TO hidden");
    w.click("Health");
    w.click("Try again");
    assert!(w.app().unread.is_some());
    sql(&w, "ALTER TABLE hidden RENAME TO research_jobs");
    w.click("Try again");
    assert_eq!(w.app().selected.as_deref(), Some("health"));
    assert_eq!(w.app().step.content, "By hand");
    assert_eq!(evaluate::steps(&w.stored(), "health").unwrap()[0].content, "By hand");
    assert!(w.h.query_by_label("New draft").is_some());

    // Half typed when the map can't be read.
    w.mode(Mode::Explore);
    w.write("New: Pain points", "Half typed");
    if let Some(write) = w.h.query_by_label("Write") {
        write.click();
        w.h.run_ok();
    }
    // Saving the note while trying again breaks the next read.
    sql(&w, "CREATE TRIGGER again AFTER UPDATE OF markdown ON nodes BEGIN UPDATE step_results SET step = 'x'; END");
    w.write("Text of Note", "Pending");
    sql(&w, "ALTER TABLE edges RENAME TO hidden");
    w.h.state_mut().unread = Some("test".into());
    w.h.run_ok();
    w.click("Try again");
    sql(&w, "ALTER TABLE hidden RENAME TO edges");
    w.click("Try again");
    assert_eq!(w.h.get_by_label("New: Pain points").value().unwrap_or_default(), "Half typed");
    assert!(db::get_node(&w.stored(), "health").unwrap().markdown.contains("Pending"));
    sql(&w, "DROP TRIGGER again; UPDATE step_results SET step = 1");

    // The name from before an import doesn't come back. The import writes edges, so only reading fails here.
    let canvas = w.folder.join("new.canvas");
    let text =
        r#"{"nodes":[{"id":"health","type":"text","text":"New name","x":0,"y":0,"width":1,"height":1}],"edges":[]}"#;
    std::fs::write(&canvas, text).unwrap();
    let fail = "CREATE TRIGGER damage AFTER UPDATE OF label ON nodes BEGIN
                    UPDATE nodes SET x = 'not a number' WHERE id = NEW.id; END";
    sql(&w, fail);
    let (ctx, folder) = (w.h.ctx.clone(), w.folder.clone());
    let done = w.h.state_mut().import(canvas.to_str().unwrap(), folder.to_str().unwrap(), Replace::Everything, &ctx);
    println!("{done:?}");
    w.h.run_ok();
    assert!(w.app().unread.is_some());
    sql(&w, "DROP TRIGGER damage; UPDATE nodes SET x = 0");
    w.click("Try again");
    assert_eq!(db::get_node(&w.stored(), "health").unwrap().label, "New name");
    assert_eq!(w.app().note.name, "New name");
    w.close();
}

#[test]
fn work_that_arrives_in_the_meantime_is_kept() {
    let mut w = Window::open("meantime", Theme::Dark);
    // "Replace everything" was ticked for an untouched map.
    let canvas = w.folder.join("new.canvas");
    std::fs::write(
        &canvas,
        r#"{"nodes":[{"id":"n","type":"text","text":"New","x":0,"y":0,"width":1,"height":1}],"edges":[]}"#,
    )
    .unwrap();
    w.click("Import and export");
    w.click_with("Import from Obsidian");
    w.write("Canvas file", canvas.to_str().unwrap());
    let folder = w.folder.clone();
    w.write("Vault folder", folder.to_str().unwrap());
    evaluate::write_step(&w.stored(), "health", 1, "", "Arrived late", true).unwrap();
    w.click("Import");
    assert_eq!(w.app().nodes.len(), 4);
    w.shot("23-import-again");
    w.click("Import");
    assert_eq!(w.app().nodes.len(), 5);
    assert_eq!(evaluate::steps(&w.stored(), "health").unwrap().len(), 1);
    w.click("Close");

    // "Run all" leaves alone what was run and changed by hand while it was busy.
    w.mode(Mode::Evaluate);
    w.select("wealth");
    w.h.get_by_label_contains("Run all").click();
    w.h.step();
    evaluate::save_result(&w.stored(), "wealth", "lean-canvas", &json!({"problem": "Mine"}), "edited").unwrap();
    w.wait_for_the_ai();
    let results = evaluate::evaluation(&w.stored(), "wealth").unwrap().results;
    assert_eq!(results.len(), 9);
    assert_eq!(results.iter().find(|r| r.framework == "lean-canvas").unwrap().data["problem"], "Mine");
    w.close();
}

/// `KERVANA_CANVAS=<file> KERVANA_VAULT=<folder> SHOTS=<folder> cargo test --test window real -- --ignored`
/// shows a real map. The vault is only read.
#[test]
#[ignore = "needs a vault"]
fn real_vault() {
    let mut w = Window::open("real", Theme::Dark);
    let env = |name: &str| std::env::var(name).unwrap();
    let ctx = w.h.ctx.clone();
    let done =
        w.h.state_mut().import(&env("KERVANA_CANVAS"), &env("KERVANA_VAULT"), Replace::Everything, &ctx).unwrap();
    println!("{done}");
    w.h.run_ok();
    w.shot("30-real-map");
    let mut nodes = w.app().nodes.clone();
    nodes.sort_by_key(|n| std::cmp::Reverse(n.markdown.len()));
    w.select(&nodes[0].id);
    w.shot("31-real-note");
    w.mode(Mode::Evaluate);
    w.shot("32-real-evaluate");
    w.h.state_mut().select(None);
    w.shot("33-real-table");
    w.close();
}

/// What the window is told to do in the next few frames.
fn commands(w: &mut Window) -> Vec<ViewportCommand> {
    let mut all = vec![];
    for _ in 0..4 {
        w.h.step();
        all.extend(w.h.output().viewport_output[&ViewportId::ROOT].commands.clone());
    }
    all
}

#[test]
fn the_top_bar_is_the_title_bar() {
    let mut w = Window::open("frame", Theme::Light);
    let press = |w: &mut Window, pos: Pos2, pressed| {
        w.h.event(Event::PointerMoved(pos));
        w.h.step();
        w.h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    };
    // With a dialog open too, just like a title bar from the system.
    for dialog in [false, true] {
        if dialog {
            w.click_with("Add niche");
            w.shot("40-title-bar-with-dialog");
        }
        w.h.get_by_label("Minimize").click();
        assert!(commands(&mut w).contains(&ViewportCommand::Minimized(true)));
        w.h.get_by_label("Maximize").click();
        assert!(commands(&mut w).contains(&ViewportCommand::Maximized(true)));
        w.h.get_by_label("Close window").click();
        assert!(commands(&mut w).contains(&ViewportCommand::Close));

        // Between the buttons on the left and those on the right.
        let empty = Pos2::new(780.0, 25.0);
        press(&mut w, empty, true);
        w.h.step();
        w.h.event(Event::PointerMoved(empty + vec2(20.0, 5.0)));
        assert!(commands(&mut w).contains(&ViewportCommand::StartDrag));
        press(&mut w, empty, false);
        w.h.run_ok();
    }
    press(&mut w, Pos2::new(SIZE.x - 2.0, SIZE.y - 2.0), true);
    assert!(commands(&mut w).contains(&ViewportCommand::BeginResize(ResizeDirection::SouthEast)));
    w.close();
}
