//! M0.5 evaluator only. Both seat views, actual zones and event IDs in this
//! private audit record must never be forwarded to an AI or a player.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind, Layout},
    db::folded_name_key,
    decision::{AltCast, Opt, Purpose},
    ObjectId, Step,
};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap};

type Pool = BTreeMap<String, Arc<CardDef>>;
type Slots = BTreeMap<String, ObjectId>;

thread_local! {
    static CARDS: RefCell<Pool> = RefCell::new(Pool::new());
}

fn load(request: &Value) -> Result<Value, String> {
    let cards = request["cards"].as_array().ok_or("missing card list")?;
    // The directory loader resolves nested token definitions and CopyFaceFrom.
    // A worker without a filesystem gets the pinned scripts over the wire.
    #[cfg(not(target_arch = "wasm32"))]
    let mut db = CardDb::from_dir("vendor/sa/cards/cardsfolder");
    #[cfg(target_arch = "wasm32")]
    let mut db = CardDb::from_texts(cards.iter().filter_map(|r| r["script"].as_str()));
    if let Some(tokens) = request["tokens"].as_object() {
        for (name, text) in tokens {
            db.add_token_script(name, text.as_str().ok_or("invalid token script")?);
        }
    }
    let mut pool = Pool::new();
    let mut report = json!({});
    for row in cards {
        let name = row["name"].as_str().ok_or("missing card name")?;
        // A split card uses the joined name, a double-faced card the front.
        let first = name.split(" // ").next().unwrap_or(name);
        let key = if first != name && db.script_text(name).is_none() {
            first
        } else {
            name
        };
        let mut parsed = false;
        let mut available = false;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let text = db.script_text(key).ok_or("no definition")?;
            let names: Vec<_> = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("Name:"))
                .map(str::trim)
                .collect();
            if !names
                .iter()
                .any(|n| folded_name_key(n) == folded_name_key(key))
                && folded_name_key(&names.join(" // ")) != folded_name_key(key)
            {
                return Err("name mismatch".to_string());
            }
            available = true;
            CardDef::parse(&text).map_err(|e| e.0)?;
            parsed = true;
            let def = db.get(key)?;
            pool.insert(name.to_owned(), def);
            Ok(())
        }));
        let panic = result.is_err();
        let error = result.unwrap_or_else(|_| Err("engine panic".into())).err();
        report[name] = json!({"available":available, "parsed":parsed, "loaded":error.is_none(),
                              "panic":panic, "error":error});
    }
    CARDS.with(|c| *c.borrow_mut() = pool);
    Ok(json!({"cards":report}))
}

fn seat(p: PlayerId) -> &'static str {
    if p == RED {
        "A"
    } else {
        "B"
    }
}

fn position(request: &Value, pool: &Pool) -> Result<(Game, Slots, Value), String> {
    let mut g = State::new(2, request["seed"].as_u64().unwrap_or(42));
    let mut slots = Slots::new();
    for p in [RED, UW] {
        g.players[p.index()].life =
            request[format!("life{}", seat(p))].as_i64().unwrap_or(20) as i32;
    }
    for row in request["cards"].as_array().ok_or("missing position")? {
        let slot = row[0].as_str().ok_or("missing slot")?;
        let name = row[1].as_str().ok_or("missing name")?;
        let def = pool
            .get(name)
            .ok_or_else(|| format!("unsupported card {name}"))?;
        let key = slot.trim_end_matches(|c: char| c.is_ascii_digit());
        let owner = match key.trim_start_matches('m').chars().next() {
            Some('a') => RED,
            Some('b') => UW,
            _ => return Err(format!("bad seat {slot}")),
        };
        let zone = match key {
            "a" | "b" | "ma" | "mb" => Zone::Battlefield,
            "ah" | "bh" => Zone::Hand,
            "al" | "bl" => Zone::Library,
            "ag" | "bg" => Zone::Graveyard,
            "ae" | "be" => Zone::Exile,
            _ => return Err(format!("bad slot {slot}")),
        };
        let id = g.create_card(owner, def.clone(), zone);
        if slots.insert(slot.to_string(), id).is_some() {
            return Err(format!("duplicate slot {slot}"));
        }
    }
    // SA's library top is last. Its scenario builder marks placed cards as old.
    for player in &mut g.players {
        player.library.reverse();
    }
    g.track.turn_first = g.objects.len() as u32;
    let events = g.start_at(3, RED, Step::Main1);
    Ok((Game(g), slots, json!(events)))
}

// Track the physical card across zones while preserving distinct incarnations.
fn current(g: &State, mut id: ObjectId) -> (ObjectId, usize) {
    let mut changes = 0;
    while let Some(next) = g.obj(id).moved_to {
        id = next;
        changes += 1;
    }
    (id, changes)
}

fn names(g: &State, ids: &[ObjectId]) -> Vec<String> {
    let mut v: Vec<_> = ids.iter().map(|&id| g.card_view(id).name).collect();
    v.sort();
    v
}

// Independent perturbation, not another call to Game::world. Cycle unknown slots
// only, leaving every known card and public identity in its original position.
fn perturb(g: &State, viewer: PlayerId) -> Option<Game> {
    let mut alternate = g.clone();
    let mut changed = false;
    for p in [RED, UW] {
        let original = g.player(p);
        let mut unknown = original
            .hand
            .iter()
            .chain(&original.library)
            .copied()
            .filter(|&c| !g.knows(viewer, c))
            .collect::<Vec<_>>();
        if unknown.len() < 2 {
            continue;
        }
        unknown.rotate_left(1);
        let mut cards = unknown.into_iter();
        let player = &mut alternate.players[p.index()];
        for (zone, ids) in [
            (Zone::Hand, &mut player.hand),
            (Zone::Library, &mut player.library),
        ] {
            for id in ids {
                if g.knows(viewer, *id) {
                    continue;
                }
                let next = cards.next()?;
                changed |= g.obj(*id).def.name != g.obj(next).def.name;
                *id = next;
                Arc::make_mut(&mut alternate.objects[next.index()]).zone = zone;
            }
        }
    }
    changed.then_some(Game(alternate))
}

fn hidden(game: &Game, result: &mut Value) {
    let g = &game.0;
    let Some(viewer) = g.pending().player() else {
        return;
    };
    let Some(sample) = game.world(73) else {
        return;
    };
    let known = [RED, UW].into_iter().all(|p| {
        let a = g.player(p);
        let b = sample.0.player(p);
        let inventory = |s: &State| {
            let player = s.player(p);
            let mut ids = player
                .hand
                .iter()
                .chain(&player.library)
                .copied()
                .collect::<Vec<_>>();
            ids.sort();
            ids
        };
        inventory(g) == inventory(&sample.0)
            && [(&a.hand, &b.hand), (&a.library, &b.library)]
                .into_iter()
                .all(|(old, new)| {
                    old.len() == new.len()
                        && old
                            .iter()
                            .zip(new)
                            .all(|(&x, &y)| !g.knows(viewer, x) || x == y)
                })
    });
    result["sampledKnown"] = json!(known);
    let Some(other) = perturb(g, viewer) else {
        return;
    };
    let Some(second) = other.world(73) else {
        return;
    };
    let same_hidden = |x: &State, y: &State| {
        [RED, UW].into_iter().all(|p| {
            x.player(p).hand == y.player(p).hand && x.player(p).library == y.player(p).library
        })
    };
    result["viewInvariant"] = json!(game.view() == other.view());
    result["menuInvariant"] = json!(game.actions() == other.actions());
    result["sampleInvariant"] =
        json!(same_hidden(&sample.0, &second.0) && sample.0.rng == second.0.rng);
    result["upstreamSampleInvariant"] = json!(same_hidden(
        &g.determinized(viewer, 73),
        &other.0.determinized(viewer, 73)
    ));
    // M0 policy labels assume simple hand-only cards. Native unwind prevents
    // an out-of-scope menu from discarding the engine's observations.
    let decision = |s: &Game| {
        let menu = s.options();
        (!menu.is_empty()).then(|| common::player::propose(s, 7, &s.view(), &menu, 3))
    };
    if let Ok((Some(one), Some(two))) =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (decision(game), decision(&other))
        }))
    {
        result["policyInvariant"] = json!(one == two);
        result["searchTested"] = json!(one.tested.len());
    }
}

fn snapshot(game: &Game, slots: &Slots, audit_hidden: bool) -> Value {
    let g = &game.0;
    let pending = g.pending();
    let priority = if let Decision::Priority { player } = &pending {
        Some(*player)
    } else {
        None
    };
    let actions = priority.map(|p| g.legal_actions(p)).unwrap_or_default();
    let mut result = json!({
        "turn":g.turn, "active":seat(g.active), "step":g.step, "priority":priority.map(seat),
        "stack":g.stack.len(), "stackNames":g.stack.iter().map(|s| g.card_view(s.source).name).collect::<Vec<_>>(),
        "end":match &g.game_over {
            None => "none",
            Some(w) if w.len() == 1 => seat(w[0]),
            _ => "draw",
        }
    });
    for (p, other, label) in [(RED, UW, "a"), (UW, RED, "b")] {
        let player = g.player(p);
        result[format!("life{}", seat(p))] = json!(player.life);
        result[format!("poison{}", seat(p))] = json!(g.poison(p));
        result[format!("mana{}", seat(p))] = json!(player.pool.counts());
        let field = g.permanents_of(p);
        let known = names(g, &g.known_hand(other, p));
        result[format!("known{}H", seat(p))] = json!(known);
        result[format!("known{}HCount", seat(p))] = json!(known.len());
        for (suffix, ids) in [
            ("", &field),
            ("h", &player.hand),
            ("l", &player.library),
            ("g", &player.graveyard),
            ("e", &player.exile),
        ] {
            result[format!("{label}{suffix}Names")] = json!(names(g, ids));
            result[format!("{label}{suffix}Count")] = json!(ids.len());
        }
    }
    for (slot, &original) in slots {
        let (id, changes) = current(g, original);
        let card = g.card_view(id);
        let obj = g.obj(id);
        let owner = seat(card.owner).to_ascii_lowercase();
        let zone = match obj.zone {
            Zone::Hand => format!("{owner}h"),
            Zone::Graveyard => format!("{owner}g"),
            Zone::Library => format!("{owner}l"),
            Zone::Exile => format!("{owner}e"),
            Zone::Battlefield => seat(card.controller).to_ascii_lowercase(),
            Zone::Stack => "stack".into(),
            _ => "other".into(),
        };
        let mut keywords: Vec<_> = card
            .keywords
            .iter()
            .map(|k| format!("{k:?}").to_lowercase())
            .collect();
        keywords.sort();
        let linked = card.attached_to.and_then(|cid| {
            slots
                .iter()
                .find_map(|(key, &start)| (current(g, start).0 == cid).then_some(key))
        });
        let mut add = |key: &str, value: Value| result[format!("{slot}.{key}")] = value;
        add("zone", json!(zone));
        add("incarnation", json!(changes));
        add("power", json!(card.power));
        add("toughness", json!(card.toughness));
        add("damage", json!(card.damage));
        add("tapped", json!(card.tapped));
        add(
            "plus",
            json!(obj.counters.get(&CounterKind::P1P1).copied().unwrap_or(0)),
        );
        add(
            "minus",
            json!(obj.counters.get(&CounterKind::M1M1).copied().unwrap_or(0)),
        );
        add("token", json!(card.token));
        add("faceDown", json!(card.face_down));
        add("back", json!(card.back_face));
        add("knownA", json!(g.knows(RED, id)));
        add("knownB", json!(g.knows(UW, id)));
        add("owner", json!(seat(card.owner)));
        add("controller", json!(seat(card.controller)));
        add("attached", json!(linked));
        add("abilities", json!(keywords));
        if priority.is_some() {
            add(
                "castable",
                json!(actions
                    .iter()
                    .any(|a| matches!(a,Action::Cast{card,..} if *card==id))),
            );
            add(
                "playable",
                json!(actions
                    .iter()
                    .any(|a| matches!(a,Action::PlayLand{card,..} if *card==id))),
            );
        }
        if let Decision::DeclareAttackers { candidates, .. } = &pending {
            add(
                "attackable",
                json!(candidates.contains(&id) && g.can_attack(id, Target::Player(UW))),
            );
        }
    }
    if audit_hidden {
        hidden(game, &mut result);
    }
    result
}

// M0 remains frozen. Extend only the diagnostic menu for v1's small groups.
// Enumerate ordinary (one attacker per blocker) assignments including passing
// and many-to-one blocks. Individual can_block checks cannot establish the
// legality of a whole group, e.g. menace. Submit each group to an isolated copy.
fn diagnostic_menu(game: &Game) -> Vec<Action> {
    let g = &game.0;
    match g.pending() {
        Decision::DeclareBlockers {
            player,
            candidates,
            attackers,
        } if (attackers.len() + 1).saturating_pow(candidates.len() as u32) <= 4096 => {
            let mut groups = vec![vec![]];
            for blocker in candidates {
                let previous = groups.len();
                for &attacker in &attackers {
                    if !g.can_block(blocker, attacker) {
                        continue;
                    }
                    for i in 0..previous {
                        let mut blocks = groups[i].clone();
                        blocks.push((blocker, attacker));
                        groups.push(blocks);
                    }
                }
            }
            groups
                .into_iter()
                .map(|blocks| Action::DeclareBlockers { blocks })
                .filter(|action| g.clone().submit(player, action.clone()).is_ok())
                .collect()
        }
        Decision::PickOptions {
            purpose: Purpose::TriggerOrder | Purpose::ReplacementOrder,
            min,
            max,
            options,
            ..
        } if min == max && max == options.len() && max <= 6 => {
            // Order indices, even if two effects have identical sources.
            let mut orders = vec![vec![]];
            for i in 0..max {
                let mut next = Vec::new();
                for order in orders {
                    for at in (0..=i).rev() {
                        let mut picks = order.clone();
                        picks.insert(at, i);
                        next.push(picks);
                    }
                }
                orders = next;
            }
            orders
                .into_iter()
                .map(|picks| Action::PickOptions { picks })
                .collect()
        }
        Decision::Arrange {
            purpose: Purpose::Scry,
            cards,
            ..
        } if cards.len() == 1 => vec![
            Action::Arrange {
                piles: vec![cards.clone(), vec![]],
            },
            Action::Arrange {
                piles: vec![vec![], cards],
            },
        ],
        Decision::Allocate {
            purpose: Purpose::CombatDamage,
            spec,
            ..
        } if spec.len() == 2 && (0..=100).contains(&spec.total) => (0..=spec.total)
            .map(|n| vec![n, spec.total - n])
            .filter(|split| spec.validate(split).is_ok())
            .map(|amounts| Action::Allocate { amounts })
            .collect(),
        _ => game.actions(),
    }
}

struct Audit {
    game: Game,
    slots: Slots,
    trace: Vec<Value>,
    mutate_top: Option<ObjectId>,
    any_trigger_order: bool,
}

fn views(g: &State) -> Value {
    json!([g.view_for(RED), g.view_for(UW)])
}

fn unchanged(a: &State, b: &State) -> bool {
    a.rng == b.rng
        && a.passes == b.passes
        && a.objects.len() == b.objects.len()
        && [RED, UW]
            .iter()
            .all(|&p| a.player(p).library == b.player(p).library)
        && views(a) == views(b)
}

impl Audit {
    fn id(&self, key: &str) -> Result<ObjectId, String> {
        self.slots
            .get(key)
            .map(|&id| current(&self.game.0, id).0)
            .ok_or_else(|| format!("unknown slot {key}"))
    }

    fn target(&self, token: &str) -> Result<Target, String> {
        match token {
            "A" => Ok(Target::Player(RED)),
            "B" => Ok(Target::Player(UW)),
            "top" => self
                .game
                .0
                .stack
                .len()
                .checked_sub(1)
                .and_then(|index| self.game.0.stack_item_object(index))
                .map(Target::Object)
                .ok_or_else(|| "missing stack target".into()),
            slot => self.id(slot).map(Target::Object),
        }
    }

    fn announce(&self, verb: &str, slot: &str, args: &[&str]) -> Result<Action, String> {
        let id = self.id(slot)?;
        let mut targets = Vec::new();
        let (mut sacrifice, mut exile, mut convoke, mut x) = (None, None, None, None);
        let mut delve = false;
        let mut morph = false;
        let mut flashback = false;
        let mut adventure = false;
        let mut discard = None;
        let mut alt = None;
        let mut words = args.iter().copied();
        while let Some(arg) = words.next() {
            match arg {
                "sacrifice" => sacrifice = Some(self.id(words.next().ok_or("missing sacrifice")?)?),
                "exile" => exile = Some(self.id(words.next().ok_or("missing exile")?)?),
                "convoke" => convoke = Some(self.id(words.next().ok_or("missing convoke")?)?),
                "delve" if words.next() == Some("six") => delve = true,
                "morph" => morph = true,
                "flashback" => flashback = true,
                "adventure" => adventure = true,
                "madness" => alt = Some(AltCast::Madness),
                "mutate" => alt = Some(AltCast::Mutate),
                "discard" => discard = Some(self.id(words.next().ok_or("missing discard")?)?),
                arg if arg.starts_with("X=") => {
                    x = Some(arg[2..].parse::<u32>().map_err(|_| "invalid X")?)
                }
                _ => targets.push(self.target(arg)?),
            }
        }
        let mut action = self
            .game
            .actions()
            .into_iter()
            .find(|a| {
                let choices = match a {
                    Action::Cast { card, choices } if verb == "cast" && *card == id => choices,
                    Action::Activate {
                        source, choices, ..
                    } if verb == "activate" && *source == id => choices,
                    Action::ActivateMana { source, .. } if verb == "activate" && *source == id => {
                        return args.is_empty()
                    }
                    _ => return false,
                };
                // One unordered, two-target slot can be enumerated in reverse
                // (Electrolyze divides 1+1). Never swap distinct target slots.
                let exact = choices.targets.iter().flatten().eq(&targets);
                let unordered_pair = targets.len() == 2
                    && choices.targets.len() == 1
                    && choices.targets[0].iter().rev().eq(&targets);
                (exact || unordered_pair)
                    && choices.face_down == morph
                    && (!flashback || choices.flashback)
                    && (!adventure || choices.face.is_some())
                    && (alt.is_none() || choices.alt == alt)
                    && discard.is_none_or(|c| choices.discard == [c])
                    && x.is_none_or(|n| n == choices.x)
                    && sacrifice.is_none_or(|c| choices.sacrifice == [c])
                    && exile.is_none_or(|c| choices.cost_picks.iter().flatten().copied().eq([c]))
            })
            .ok_or_else(|| format!("not offered: {verb} {slot} {args:?}"))?;
        // SA's action list normally delegates delve and convoke to auto-payment.
        // Bind explicitly here. The engine validates the choice on submission.
        if let Action::Cast { choices, .. } = &mut action {
            if let Some(c) = convoke {
                choices.tap_to_pay = vec![c];
            }
            if delve {
                let gy = &self.game.0.players[self.game.seat()].graveyard;
                if gy.len() != 6 {
                    return Err("ambiguous delve selection".into());
                }
                choices.delve = Some(gy.clone());
            }
        } else if convoke.is_some() || delve {
            return Err("payment requires a spell".into());
        }
        Ok(action)
    }

    fn submit(&mut self, action: Action) -> Result<(), String> {
        let pending = self.game.0.pending();
        let actor = pending.player().ok_or("game ended")?;
        let menu = diagnostic_menu(&self.game);
        let mut replay = self.game.0.clone();
        let before = views(&self.game.0);
        let mut rejected = Vec::new();
        for (i, candidate) in menu.iter().enumerate() {
            let mut sibling = self.game.0.clone();
            if let Err(e) = sibling.submit(actor, candidate.clone()) {
                rejected.push(json!({"index":i, "error":e.to_string()}));
            }
        }
        let mutated = before != views(&self.game.0) || !unchanged(&self.game.0, &replay);
        let outcome = self.game.0.submit(actor, action.clone());
        let repeated = replay.submit(actor, action.clone());
        let same =
            outcome.as_ref().ok() == repeated.as_ref().ok() && unchanged(&self.game.0, &replay);
        self.trace.push(json!({
            "step":pending, "actor":seat(actor), "menu":menu, "offers":menu.len(),
            "action":format!("{action:?}"), "offered":menu.contains(&action),
            "rejected":rejected, "mutated":mutated, "replay":same,
            "events":outcome.as_ref().ok(), "views":before,
        }));
        outcome.map(|_| ()).map_err(|e| e.to_string())
    }

    // Pass through ordinary priority windows only. A nontrivial interrupted
    // choice must have its own command. No blind default answers.
    fn advance(&mut self, mode: &str) -> Result<(), String> {
        let turn = self.game.0.turn;
        for _ in 0..96 {
            let g = &self.game.0;
            let pending = g.pending();
            if g.game_over.is_some() {
                return Ok(());
            }
            // Cast windows are optional decisions encoded as priority by SA.
            if g.cast_window().is_some() {
                return Ok(());
            }
            if mode == "resolve"
                && self.any_trigger_order
                && pending.purpose() == Some(Purpose::TriggerOrder)
            {
                let order = diagnostic_menu(&self.game)
                    .into_iter()
                    .next()
                    .ok_or("ordering exceeds menu bound")?;
                self.submit(order)?;
                continue;
            }
            if let Decision::PickOptions {
                purpose: Purpose::MutateOver,
                source: Some(source),
                ..
            } = pending
            {
                if self
                    .mutate_top
                    .is_some_and(|original| current(g, original).0 == source)
                {
                    self.mutate_top = None;
                    self.submit(Action::yes(true))?;
                    continue;
                }
            }
            let done = match mode {
                "resolve" => g.stack.is_empty() || !matches!(pending, Decision::Priority { .. }),
                // SA skips the declaration prompt if no creature could be declared.
                "attackers" => g.step == Step::DeclareAttackers,
                "blockers" => g.step == Step::DeclareBlockers,
                "damage" => {
                    g.step >= Step::EndCombat && matches!(pending, Decision::Priority { .. })
                }
                "next" => g.turn > turn && g.step == Step::Main1,
                "upkeep" => g.turn > turn && g.step == Step::Upkeep,
                _ => return Err(format!("unknown advance {mode}")),
            };
            if done {
                return Ok(());
            }
            let command = match pending {
                Decision::Priority { .. } => Action::Pass,
                Decision::DeclareAttackers { .. } if mode == "next" || mode == "upkeep" => {
                    Action::DeclareAttackers { attackers: vec![] }
                }
                Decision::DeclareBlockers { .. }
                    if mode == "next" || mode == "damage" || mode == "upkeep" =>
                {
                    Action::DeclareBlockers { blocks: vec![] }
                }
                Decision::Allocate {
                    suggested,
                    spec,
                    purpose: mtg_engine::decision::Purpose::CombatDamage,
                    ..
                } if mode == "damage" => {
                    // Where two blockers share two damage points, the script
                    // distributes one each. SA suggests both to the first.
                    let amounts = if spec.excess_to.is_none()
                        && spec.total == 2
                        && spec.len() == 2
                        && spec.validate(&[1, 1]).is_ok()
                    {
                        vec![1, 1]
                    } else {
                        suggested
                    };
                    Action::Allocate { amounts }
                }
                _ => return Err(format!("unsupported pending choice {pending:?}")),
            };
            self.submit(command)?;
        }
        Err("advance cap".into())
    }

    fn step(&mut self, step: &str) -> Result<(), String> {
        let words: Vec<_> = step.split_whitespace().collect();
        let action = match words.as_slice() {
            ["inspect"] => return Ok(()),
            ["pass"] => Action::Pass,
            [mode @ ("attackers" | "blockers" | "next" | "damage" | "resolve")] => {
                return self.advance(mode)
            }
            ["play", slot] => Action::PlayLand {
                card: self.id(slot)?,
                back: false,
            },
            ["play", "back", slot] => {
                let card = self.id(slot)?;
                let def = &self.game.0.obj(card).card;
                if def.layout != Layout::Modal
                    || !def
                        .faces
                        .first()
                        .is_some_and(|f| f.types.has(CardType::Land))
                {
                    return Err("expected modal land back".into());
                }
                // SA auto-selects a sole land face. back=true is exclusively
                // for the two-land case (mtg-engine/src/faces.rs:669-687).
                Action::PlayLand {
                    card,
                    back: def.types.has(CardType::Land),
                }
            }
            ["next", "upkeep"] => return self.advance("upkeep"),
            ["reveal", "top"] => {
                self.advance("resolve")?;
                return self.step("accept");
            }
            ["keep", "top"] => {
                let Decision::Arrange {
                    purpose: Purpose::Scry,
                    cards,
                    ..
                } = self.game.0.pending()
                else {
                    return Err("expected scry".into());
                };
                Action::Arrange {
                    piles: vec![cards, vec![]],
                }
            }
            ["keep", "targets"] => {
                let Decision::PickTargets {
                    purpose: Purpose::NewTargets,
                    source: Some(source),
                    ..
                } = self.game.0.pending()
                else {
                    return Err("expected new targets".into());
                };
                let original = self
                    .game
                    .0
                    .stack
                    .iter()
                    .find(|s| s.source == source)
                    .ok_or("no original spell")?;
                if original.targets.len() != 1 {
                    return Err("ambiguous original targets".into());
                }
                Action::PickTargets {
                    targets: original.targets[0].clone(),
                }
            }
            ["proliferate", slot]
                if self.game.0.pending().purpose() == Some(Purpose::Proliferate) =>
            {
                Action::PickTargets {
                    targets: vec![self.target(slot)?],
                }
            }
            ["mutate", slot, target, "top"] => {
                self.mutate_top = Some(self.id(slot)?);
                self.announce("cast", slot, &[target, "mutate"])?
            }
            ["adventure", slot, target] => self.announce("cast", slot, &[target, "adventure"])?,
            ["madness", slot, target] => self.announce("cast", slot, &[target, "madness"])?,
            ["activate", slot, kind @ ("mana" | "untap")] => {
                let id = self.id(slot)?;
                self.game
                    .actions()
                    .into_iter()
                    .find(|a| match a {
                        Action::ActivateMana { source, .. } => *kind == "mana" && *source == id,
                        Action::Activate {
                            source, choices, ..
                        } => {
                            *kind == "untap"
                                && *source == id
                                && choices.targets.is_empty()
                                && self.game.0.obj(id).tapped
                        }
                        _ => false,
                    })
                    .ok_or("activation unavailable")?
            }
            ["accept"] if self.game.0.cast_window().is_some() => {
                let mut options = self
                    .game
                    .actions()
                    .into_iter()
                    .filter(|a| matches!(a, Action::Cast { .. }));
                let first = options.next().ok_or("no spell in cast window")?;
                if options.next().is_some() {
                    return Err("ambiguous cast window".into());
                }
                first
            }
            ["morph", slot] => self.announce("cast", slot, &["morph"])?,
            ["turnup", slot] if self.game.0.obj(self.id(slot)?).form.face_down => {
                self.announce("activate", slot, &[])?
            }
            [verb @ ("cast" | "activate"), slot, args @ ..] => self.announce(verb, slot, args)?,
            ["attack", args @ ..] if !args.is_empty() => {
                self.advance("attackers")?;
                if args == ["none"]
                    && self.game.0.step == Step::DeclareAttackers
                    && matches!(self.game.0.pending(), Decision::Priority { .. })
                {
                    return Ok(());
                }
                let mut attackers = Vec::new();
                if args != ["none"] {
                    for slot in args {
                        attackers.push((self.id(slot)?, Target::Player(UW)));
                    }
                }
                Action::DeclareAttackers { attackers }
            }
            ["block", args @ ..] if !args.is_empty() => {
                self.advance("blockers")?;
                if args == ["none"]
                    && self.game.0.step == Step::DeclareBlockers
                    && matches!(self.game.0.pending(), Decision::Priority { .. })
                {
                    return Ok(());
                }
                let mut blocks = Vec::new();
                if args != ["none"] {
                    if args.len() % 2 != 0 {
                        return Err("expected blocker/attacker pairs".into());
                    }
                    for pair in args.chunks_exact(2) {
                        blocks.push((self.id(pair[0])?, self.id(pair[1])?));
                    }
                }
                Action::DeclareBlockers { blocks }
            }
            ["choice", index] => diagnostic_menu(&self.game)
                .into_iter()
                .nth(index.parse::<usize>().map_err(|_| "bad choice index")?)
                .ok_or("missing choice")?,
            ["order", slots @ ..] => {
                let Decision::PickOptions {
                    options, min, max, ..
                } = self.game.0.pending()
                else {
                    return Err("expected an ordering prompt".into());
                };
                if min != slots.len() || max != slots.len() || options.len() != slots.len() {
                    return Err("expected a complete ordering".into());
                }
                let mut picks = Vec::new();
                for slot in slots {
                    let id = self.id(slot)?;
                    let index = options
                        .iter()
                        .enumerate()
                        .position(|(i, o)| !picks.contains(&i) && *o == Opt::Source(id))
                        .ok_or("ordering source not found")?;
                    picks.push(index);
                }
                Action::PickOptions { picks }
            }
            ["choose", slot] => match self.game.0.pending() {
                Decision::PickCards { .. } => Action::PickCards {
                    cards: vec![self.id(slot)?],
                },
                Decision::PickTargets { .. } => Action::PickTargets {
                    targets: vec![self.target(slot)?],
                },
                Decision::PickOptions { options, .. } => {
                    let id = self.id(slot)?;
                    let i = options
                        .iter()
                        .position(|o| *o == Opt::Source(id))
                        .ok_or("source unavailable")?;
                    Action::PickOptions { picks: vec![i] }
                }
                _ => return Err("unsupported selection".into()),
            },
            [verb @ ("accept" | "decline")] => match self.game.0.pending() {
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(*verb == "accept")
                }
                Decision::PickCards { min: 0, .. } if *verb == "decline" => {
                    Action::PickCards { cards: vec![] }
                }
                Decision::PickTargets { min: 0, .. } if *verb == "decline" => {
                    Action::PickTargets { targets: vec![] }
                }
                _ => return Err("expected an optional choice".into()),
            },
            _ => return Err(format!("unsupported step {step}")),
        };
        self.submit(action)
    }
}

fn run(request: &Value) -> Result<Value, String> {
    let start = common::Instant::now();
    let (game, slots, events) = CARDS.with(|c| position(request, &c.borrow()))?;
    let init_ns = start.elapsed().as_nanos() as u64;
    let mut audit = Audit {
        game,
        slots,
        trace: Vec::new(),
        mutate_top: None,
        any_trigger_order: request["any_trigger_order"] == true,
    };
    let audit_hidden = request["audit"] == true
        || request["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("hidden"));
    let mut states = vec![snapshot(&audit.game, &audit.slots, audit_hidden)];
    let mut error = None;
    for step in request["steps"].as_array().ok_or("missing steps")? {
        let text = step.as_str().ok_or("invalid step")?;
        if let Err(e) = audit.step(text) {
            error = Some(format!("{text}: {e}"));
            break;
        }
        states.push(snapshot(&audit.game, &audit.slots, audit_hidden));
    }
    let mut response = json!({
        "states":states, "trace":audit.trace, "error":error,
        "init_ns":init_ns, "initial_events":events,
        "final_views":views(&audit.game.0), "final_menu":diagnostic_menu(&audit.game),
    });
    if error.is_none() && request["measure"] == true {
        response["measure"] = common::measure(&audit.game, request);
    }
    Ok(response)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn fidelity(input: &str) -> String {
    let result = serde_json::from_str::<Value>(input)
        .map_err(|e| e.to_string())
        .and_then(|request| match request["op"].as_str() {
            Some("load") => load(&request),
            Some("run") => run(&request),
            _ => Err("unsupported operation".into()),
        });
    result
        .unwrap_or_else(|e| json!({"error":e, "states":[], "trace":[]}))
        .to_string()
}
