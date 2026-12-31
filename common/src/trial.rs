use super::{player::*, Engine};
use serde_json::{json, Value};
use std::hint::black_box;
use web_time::Instant;

pub fn run<G: Engine>(mode: &str, seed: u32, mask: u32, fixtures: fn() -> String) -> String {
    if mode == "fixtures" {
        return json!({"fixtures":fixtures()}).to_string();
    }
    let start = Instant::now();
    let mut g = G::new(seed);
    let init = start.elapsed().as_nanos() as u64;
    if mode == "micro" {
        return micro(g, init).to_string();
    }
    let mut times = vec![];
    let mut trace = Vec::new();
    let mut evidence = Vec::new();
    let (mut tested, mut replies, mut fallback) = (0, 0, 0);
    let (status, result) = loop {
        if let Some(end) = g.end() {
            break ("complete", end);
        }
        let id = times.len();
        if id == 2048 {
            break ("cap", String::new());
        }
        let start = Instant::now();
        let view = g.view();
        let menu = g.options();
        if menu.is_empty() {
            break ("stuck", view);
        }
        let p = propose(&g, id, &view, &menu, mask);
        let seat = g.seat();
        if let Err(e) = accept(&mut g, id, menu.len(), &p, false, false) {
            break ("error", e);
        }
        times.push(start.elapsed().as_micros() as u64);
        tested += p.tested.len();
        replies += p
            .tested
            .iter()
            .filter(|(_, _, reply)| reply.is_some())
            .count();
        fallback += usize::from(p.fallback);
        trace.push((seat, p.index, menu[p.index].label.clone()));
        if mode == "audit" {
            evidence.push(json!({"id":id,"view":view,"legal":menu.iter().map(|c|&c.label).collect::<Vec<_>>(),"tested":p.tested,"fallback":p.fallback}));
        }
    };
    let replay = if mode == "audit" {
        let mut copy = G::new(seed);
        Some(
            trace
                .iter()
                .zip(&evidence)
                .all(|((seat, index, label), record)| {
                    let menu = copy.options();
                    copy.seat() == *seat
                        && copy.view() == record["view"]
                        && menu.get(*index).is_some_and(|c| c.label == *label)
                        && copy.apply(*index).is_ok()
                })
                && copy.end() == g.end(),
        )
    } else {
        None
    };
    json!({"replay":replay,"seed":seed,"mask":mask,"status":status,"result":result,"init_ns":init,"us":times,
        "trace":trace,"tested":tested,"replies":replies,"fallback":fallback,"audit":evidence})
    .to_string()
}

fn micro<G: Engine>(mut g: G, init: u64) -> Value {
    // Find a non-forced prompt by following the simple policy.
    for id in 0..64 {
        let menu = g.options();
        if menu.is_empty() {
            return json!({"error":"empty"});
        }
        let view = g.view();
        let p = propose(&g, id, &view, &menu, 0);
        if menu.len() > 1 && g.world(97).is_some() {
            let start = Instant::now();
            for _ in 0..100 {
                black_box(g.clone());
            }
            let clone = start.elapsed().as_nanos() / 100;
            let start = Instant::now();
            for _ in 0..100 {
                black_box(g.options());
            }
            let legal = start.elapsed().as_nanos() / 100;
            let mut apply = 0;
            for _ in 0..100 {
                let mut copy = g.clone();
                let start = Instant::now();
                if let Err(e) = copy.apply(p.index) {
                    return json!({"error":e});
                }
                apply += start.elapsed().as_nanos();
            }
            let mut branch = g.clone();
            let sibling = g.clone();
            let rejected = ["cancelled", "timeout", "stale", "invalid"].map(|reason| {
                let bad = Proposal {
                    id: id + usize::from(reason == "stale"),
                    index: menu.len(),
                    tested: vec![],
                    fallback: false,
                };
                accept(
                    &mut g,
                    id,
                    menu.len(),
                    &bad,
                    reason == "cancelled",
                    reason == "timeout",
                )
                .err()
                .is_some_and(|e| e == reason)
            });
            let applied: Vec<_> = (0..menu.len())
                .map(|i| g.clone().apply(i).is_ok())
                .collect();
            let valid = branch.apply(p.index).is_ok();
            let same = |copy: &G| copy.view() == view && copy.options() == menu;
            let hidden = g.world(97).map(|other| {
                let a = propose(&g, id, &view, &menu, 3);
                let b = propose(&other, id, &other.view(), &other.options(), 3);
                json!({"same_view_and_menu":same(&other),"same_search":a==b,"tested":a.tested})
            });
            return json!({"init_ns":init,"clone_ns":clone,"legal_ns":legal,"apply_ns":apply/100,
                "id":id,"menu":menu.iter().map(|c|&c.label).collect::<Vec<_>>(),"rejected":rejected,
                "applied":applied,"unchanged":same(&g)&&same(&sibling),"advanced":valid&&!same(&branch),"hidden":hidden});
        }
        if let Err(e) = g.apply(p.index) {
            return json!({"error":e});
        }
    }
    json!({"error":"no non-forced choice"})
}
