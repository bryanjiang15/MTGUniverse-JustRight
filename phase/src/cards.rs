//! Use the production parser and card-data export format in both targets.
use engine::database::{is_card_playable, synthesis::build_oracle_face, CardDatabase};
use phase_parser::mtgjson::AtomicCard;
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock},
};

pub static DECKS: LazyLock<Arc<CardDatabase>> = LazyLock::new(|| {
    let db = load(false, false, false).expect("unsupported release card");
    for seat in 0..2 {
        for name in common::deck(seat) {
            assert!(is_card_playable(&db, name), "unsupported {name}");
        }
    }
    db
});

pub fn load(originals: bool, revised: bool, negative: bool) -> Result<Arc<CardDatabase>, String> {
    compile(originals, revised, negative, "")
}

pub fn tactics(tax: bool) -> Result<Arc<CardDatabase>, String> {
    let rows = include_str!("../tactics.jsonl")
        .lines()
        .enumerate()
        .filter(|(i, line)| {
            if tax {
                *i < 3 || line.contains("Centaur Courser")
            } else {
                *i >= 3
            }
        })
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n");
    compile(true, false, false, &rows)
}
fn compile(
    originals: bool,
    revised: bool,
    negative: bool,
    extras: &str,
) -> Result<Arc<CardDatabase>, String> {
    let mut faces = BTreeMap::new();
    let trial = if originals {
        include_str!("../extensions.jsonl")
    } else {
        ""
    };
    for line in include_str!("../cards.jsonl")
        .lines()
        .chain(trial.lines())
        .chain(extras.lines())
    {
        let mut c: AtomicCard = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if c.name == "Cinder Scout" {
            if revised {
                c.power = Some("3".into());
            }
            if negative {
                c.keywords = Some(vec!["Cloudweave".into()]);
                c.text = Some("Cloudweave".into());
            }
        }
        // The upstream face importer can omit unknown keywords without rejecting
        // the face. Only metadata keywords verified for the frozen pool may enter.
        for keyword in c.keywords.iter().flatten() {
            if !matches!(keyword.as_str(), "Haste" | "Flying") {
                return Err(format!("M0 unsupported keyword {keyword} on {}", c.name));
            }
        }
        let id = c.identifiers.scryfall_oracle_id.clone().unwrap_or_else(|| {
            format!(
                "m0-{}-v{}",
                c.name,
                1 + u8::from(revised && c.name == "Cinder Scout")
            )
        });
        faces.insert(c.name.clone(), build_oracle_face(&c, Some(id)));
    }
    let bytes = serde_json::to_vec(&faces).map_err(|e| e.to_string())?;
    let db = CardDatabase::from_export_bytes(bytes).map_err(|e| e.to_string())?;
    for name in faces.keys() {
        if !is_card_playable(&db, name) {
            return Err(format!("unsupported {name}"));
        }
    }
    Ok(Arc::new(db))
}
