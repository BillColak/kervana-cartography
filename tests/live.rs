//! Asks the real AI, with the key from `.env`. Costs a few cents, so it only runs when asked for:
//! `cargo test --test live -- --ignored --nocapture`
use kervana::ai::{embeddings, research, service};
use kervana::{db, evaluate};
use std::sync::Mutex;

#[test]
#[ignore = "costs money"]
fn every_kind_of_question_works() {
    dotenvy::dotenv().ok();
    println!("providers: {:?}", service::providers().iter().map(|p| p.name).collect::<Vec<_>>());
    let folder = std::env::temp_dir().join(format!("kervana-live-{}", std::process::id()));
    let (conn, _lock) = kervana::open(&folder.join("map.db"), None).unwrap();
    let db = Mutex::new(conn);
    for kind in ["EXPAND", "PAIN_POINTS", "VALIDATE"] {
        research::start(&db, "health", kind).unwrap();
        println!("{kind} works");
    }
    assert!(db::get_node(&db.lock().unwrap(), "health").unwrap().validation_score.is_some());
    let result = evaluate::run_framework(&db, "health", "porters-5").unwrap();
    println!("Porter: {} by {}", result.results[0].score, result.results[0].model);
    assert_eq!(result.results[0].data["forces"].as_array().unwrap().len(), 5);
    let draft = evaluate::draft_step(&db, "health", 1, "I know pharmacies").unwrap();
    println!("draft: {} words", draft.0.split_whitespace().count());
    embeddings::index_all(&db).unwrap();
    println!("similar: {:?}", embeddings::similar(&db, "health").unwrap());
}
