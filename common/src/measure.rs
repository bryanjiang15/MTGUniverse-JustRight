//! Matched, bounded M0.5 microbenchmarks. Raw nanoseconds, including zero ticks.
use crate::{player, Engine, Instant};
use serde_json::{json, Value};
use std::hint::black_box;

fn time<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let start = Instant::now();
    let value = black_box(f());
    (value, start.elapsed().as_nanos() as u64)
}

#[cfg(target_os = "linux")]
fn memory() -> (u64, u64) {
    let kib = |file, key: &str| -> u64 {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|s| {
                s.lines()
                    .find_map(|l| l.strip_prefix(key))?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()
            })
            .unwrap_or_default()
    };
    let rss = kib("/proc/self/status", "VmRSS:");
    let mut free = kib("/proc/meminfo", "MemAvailable:");
    let read = |file| {
        std::fs::read_to_string(file)
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    if let (Some(limit), Some(current)) = (
        read("/sys/fs/cgroup/memory.max"),
        read("/sys/fs/cgroup/memory.current"),
    ) {
        free = free.min(limit.saturating_sub(current) / 1024);
    }
    (rss, free)
}

#[cfg(not(target_os = "linux"))]
fn memory() -> (u64, u64) {
    (0, 0)
}

fn retain<E: Engine>(g: &E, games: bool, limit: usize) -> Vec<Value> {
    let mut states = vec![];
    let mut rows = vec![];
    let start = memory().0;
    let mut target = 1;
    while target <= limit {
        let begin = Instant::now();
        while states.len() < target {
            let (rss, free) = memory();
            if rss == 0 || rss >= 3 * 1024 * 1024 || free < 4 * 1024 * 1024 {
                rows.push(json!({"stop":states.len(),"rss_kib":rss,"available_kib":free}));
                return rows;
            }
            states.push(if games {
                E::new(states.len() as u32 + 1)
            } else {
                g.clone()
            });
        }
        let (rss, free) = memory();
        rows.push(json!({"count":black_box(&states).len(),"rss_kib":rss,
            "delta_kib":rss as i64 - start as i64,"available_kib":free,
            "increment_ns":begin.elapsed().as_nanos() as u64}));
        target *= 10;
    }
    rows
}

pub fn measure<E: Engine>(g: &E, request: &Value) -> Value {
    let n = request["samples"].as_u64().unwrap_or(10).clamp(1, 200);
    let mut rows = vec![];
    for i in 0..=n {
        let (menu, legal) = time(|| g.options());
        if menu.is_empty() {
            return json!({"error":"empty menu"});
        }
        let (mut branch, clone) = time(|| g.clone());
        let idx = menu
            .iter()
            .position(|c| c.label.to_ascii_lowercase().contains("pass"))
            .unwrap_or(0);
        let (result, apply) = time(|| branch.apply(idx));
        if let Err(error) = result {
            return json!({"error":error});
        }
        let (world, sample) = time(|| g.world(73));
        let (proposal, decision) = time(|| player::propose(g, 1, &g.view(), &g.options(), 3));
        if i > 0 {
            rows.push(
                json!({"legal":legal,"clone":clone,"apply":apply,"sample":sample,
                "sampled":world.is_some(),"decision":decision,"lines":proposal.tested.len(),
                "fallback":proposal.fallback,"options":menu.len(),"action":menu[idx].label}),
            );
        }
    }
    let mut data = json!({"ns":rows});
    if request["retain"] == true {
        data["games"] = json!(retain(g, true, 1000));
        data["forks"] = json!(retain(g, false, 10000));
    }
    data
}
