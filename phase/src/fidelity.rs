//! M0.5 private diagnostic interface. No scenario assertion is an engine input.
//! Runs in a dedicated process or test worker, separate from policy inputs.
use super::*;
use engine::{
    database::{is_card_playable, synthesis::build_oracle_face, CardDatabase},
    game::{
        combat::AttackTarget, layers::evaluate_layers, printed_cards::apply_card_face_to_object,
        zones::create_object,
    },
    types::{
        counter::CounterType, game_state::PriorityPassingMode, identifiers::CardId, mana::ManaType,
        phase::Phase,
    },
};
use phase_parser::mtgjson::AtomicCard;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
type Probe<T> = Result<T, String>;
fn seat(p: PlayerId) -> &'static str {
    if p == A {
        "A"
    } else {
        "B"
    }
}

// Keep exported records rather than live games. Load may arrive in chunks.
#[derive(Default)]
struct Pool {
    exports: BTreeMap<String, String>,
    db: Option<Arc<CardDatabase>>,
}
thread_local! {
    static POOL: RefCell<Pool> = RefCell::new(Pool::default());
}

impl Pool {
    fn load(&mut self, row: &Value, name: &str) -> Value {
        self.db = None;
        self.exports.remove(name);
        let available = !row["atomic"].is_null();
        let mut parsed = false;
        let mut loaded = false;
        let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Probe<()> {
            let card: AtomicCard = serde_json::from_value(row["atomic"].clone())
                .map_err(|e| format!("missing or invalid AtomicCard: {e}"))?;
            if card.name != name || name.contains(" // ") {
                return Err("missing exact single-face input".into());
            }
            let face = build_oracle_face(&card, card.identifiers.scryfall_oracle_id.clone());
            parsed = true;
            let export = serde_json::to_string(&BTreeMap::from([(name, face)]))
                .map_err(|e| e.to_string())?;
            let db = CardDatabase::from_export_bytes(export.as_bytes().to_vec())
                .map_err(|e| e.to_string())?;
            loaded = db.get_face_by_name(name).is_some();
            if !loaded || !is_card_playable(&db, name) {
                return Err("Phase reports missing or unimplemented parts".into());
            }
            // Strip the enclosing braces of this one-record JSON object.
            self.exports
                .insert(name.into(), export[1..export.len() - 1].into());
            Ok(())
        }));
        let panic = attempt.is_err();
        let error = attempt
            .unwrap_or_else(|_| Err("ENGINE_CRASH during import".into()))
            .err();
        json!({"panic":panic,"available":available,"parsed":parsed, "loaded":loaded, "playable":error.is_none(), "error":error})
    }

    fn database(&mut self) -> Probe<Arc<CardDatabase>> {
        if let Some(db) = &self.db {
            return Ok(db.clone());
        }
        let body = self
            .exports
            .values()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(",");
        let db = Arc::new(
            CardDatabase::from_export_bytes(format!("{{{body}}}").into_bytes())
                .map_err(|e| e.to_string())?,
        );
        self.db = Some(db.clone());
        Ok(db)
    }
}

struct Trial {
    game: Game,
    slots: BTreeMap<String, ObjectId>,
    trace: Vec<Value>,
    step: usize,
    any_trigger_order: bool,
    mutate_top: bool,
}

impl Trial {
    fn setup(db: Arc<CardDatabase>, req: &Value) -> Probe<Self> {
        let mut s = new_game(req["seed"].as_u64().unwrap_or(42));
        install_card_db(&mut s, db.clone());
        for p in [A, B] {
            s.priority_passing_modes
                .insert(p, PriorityPassingMode::FullControl);
            s.players[p.0 as usize].life =
                req[format!("life{}", seat(p))].as_i64().unwrap_or(20) as i32;
        }
        s.phase = Phase::PreCombatMain;
        s.turn_number = 3;
        s.active_player = A;
        s.priority_player = A;
        s.waiting_for = WaitingFor::Priority { player: A };
        let mut slots = BTreeMap::new();
        for pair in req["cards"].as_array().ok_or("cards not supplied")? {
            let slot = pair[0].as_str().ok_or("missing slot")?;
            let name = pair[1].as_str().ok_or("missing card name")?;
            let code = slot.trim_end_matches(|c: char| c.is_ascii_digit());
            let (owner, zone) = match code {
                "a" | "ma" => (A, Zone::Battlefield),
                "b" | "mb" => (B, Zone::Battlefield),
                "ah" => (A, Zone::Hand),
                "bh" => (B, Zone::Hand),
                "al" => (A, Zone::Library),
                "bl" => (B, Zone::Library),
                "ag" => (A, Zone::Graveyard),
                "bg" => (B, Zone::Graveyard),
                "ae" => (A, Zone::Exile),
                "be" => (B, Zone::Exile),
                _ => return Err(format!("bad slot {slot}")),
            };
            let face = db
                .get_face_by_name(name)
                .ok_or_else(|| format!("UNSUPPORTED_CARD: {name}"))?;
            let card = CardId(s.next_object_id);
            let id = create_object(&mut s, card, owner, name.into(), zone);
            let obj = s.objects.get_mut(&id).ok_or("object creation failed")?;
            apply_card_face_to_object(obj, face);
            if zone == Zone::Battlefield {
                obj.entered_battlefield_turn = Some(1);
                obj.timestamp = s.next_timestamp;
                s.next_timestamp += 1;
            }
            if slots.insert(slot.to_owned(), id).is_some() {
                return Err(format!("duplicate slot {slot}"));
            }
        }
        evaluate_layers(&mut s);
        Ok(Self {
            game: Game(s, vec![]),
            slots,
            trace: vec![],
            step: 0,
            any_trigger_order: req["any_trigger_order"] == true,
            mutate_top: false,
        })
    }

    fn snapshot(&self, menu: &[Action]) -> Value {
        let s = &self.game.0;
        let priority = match s.waiting_for {
            WaitingFor::Priority { player } => Some(seat(player)),
            _ => None,
        };
        let end = match s.waiting_for {
            WaitingFor::GameOver { winner } => winner.map_or("draw", seat),
            _ => "none",
        };
        let stack = s
            .stack
            .iter()
            .map(|e| s.objects.get(&e.source_id).map(|o| &o.name))
            .collect::<Vec<_>>();
        let mut row = json!({"stack":s.stack.len(), "stackNames":stack, "end":end, "priority":priority,
                             "active":seat(s.active_player),"turn":s.turn_number, "prompt":s.waiting_for.variant_name(),
                             "phase":format!("{:?}",s.phase)});
        for player in [A, B] {
            let p = &s.players[player.0 as usize];
            let who = seat(player);
            let prefix = who.to_lowercase();
            row[format!("life{who}")] = json!(p.life);
            row[format!("poison{who}")] = json!(p.poison_counters);
            row[format!("mana{who}")] =
                json!(ManaType::ALL.map(|color| p.mana_pool.count_color(color)));
            let shown = self.game.disclosures(if player == A { B } else { A });
            let mut known = p
                .hand
                .iter()
                .filter(|id| shown.contains(*id))
                .map(|id| &s.objects[id].name)
                .collect::<Vec<_>>();
            known.sort();
            row[format!("known{who}HCount")] = json!(known.len());
            row[format!("known{who}H")] = json!(known);
            for (suffix, ids) in [
                ("", &s.battlefield),
                ("h", &p.hand),
                ("g", &p.graveyard),
                ("l", &p.library),
                ("e", &s.exile),
            ] {
                let mut names = ids
                    .iter()
                    .map(|id| &s.objects[id])
                    .filter(|o| {
                        if suffix.is_empty() {
                            o.controller == player
                        } else {
                            o.owner == player
                        }
                    })
                    .map(|o| &o.name)
                    .collect::<Vec<_>>();
                names.sort();
                row[format!("{prefix}{suffix}Count")] = json!(names.len());
                row[format!("{prefix}{suffix}Names")] = json!(names);
            }
        }
        for (slot, id) in &self.slots {
            let Some(o) = s.objects.get(id) else {
                row[format!("{slot}.zone")] = json!("gone");
                continue;
            };
            let owner = seat(o.owner).to_lowercase();
            let zone = match o.zone {
                Zone::Battlefield => seat(o.controller).to_lowercase(),
                Zone::Hand => format!("{owner}h"),
                Zone::Library => format!("{owner}l"),
                Zone::Graveyard => format!("{owner}g"),
                Zone::Exile => format!("{owner}e"),
                Zone::Stack => "stack".into(),
                Zone::Command => "command".into(),
            };
            row[format!("{slot}.zone")] = json!(zone);
            row[format!("{slot}.power")] = json!(o.power(Outside));
            row[format!("{slot}.toughness")] = json!(o.toughness(Outside));
            row[format!("{slot}.damage")] = json!(o.damage_marked(Outside));
            row[format!("{slot}.tapped")] = json!(o.tapped);
            row[format!("{slot}.controller")] = json!(seat(o.controller));
            row[format!("{slot}.owner")] = json!(seat(o.owner));
            row[format!("{slot}.token")] = json!(o.is_token);
            row[format!("{slot}.incarnation")] = json!(o.incarnation);
            row[format!("{slot}.plus")] = json!(o
                .counters(Outside)
                .get(&CounterType::Plus1Plus1)
                .copied()
                .unwrap_or(0));
            row[format!("{slot}.minus")] = json!(o
                .counters(Outside)
                .get(&CounterType::Minus1Minus1)
                .copied()
                .unwrap_or(0));
            let mut keywords = o
                .keywords
                .iter()
                .map(|k| format!("{k:?}").to_lowercase())
                .collect::<Vec<_>>();
            keywords.sort();
            row[format!("{slot}.abilities")] = json!(keywords);
            row[format!("{slot}.attached")] = json!(o
                .attached_to
                .as_ref()
                .and_then(|a| a.as_object())
                .and_then(|host| self
                    .slots
                    .iter()
                    .find_map(|(key, x)| (*x == host).then_some(key))));
            if priority.is_some() {
                row[format!("{slot}.playable")] = json!(menu
                    .iter()
                    .any(|a| matches!(a, Action::PlayLand{object_id,..} if object_id == id)));
                row[format!("{slot}.castable")] = json!(menu
                    .iter()
                    .any(|a| matches!(a, Action::CastSpell{object_id,..} if object_id == id)));
            }
            if matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. }) {
                row[format!("{slot}.attackable")] = json!(menu.iter().any(|a|
                    matches!(a, Action::DeclareAttackers{attacks,..} if attacks.iter().any(|(x,_)| x == id))));
            }
        }
        row
    }

    fn state(&self, audit: bool) -> Value {
        let game = &self.game;
        let mut row = self.snapshot(&game.actions());
        if !audit {
            return row;
        }
        let s = &game.0;
        let actor = game.actor();
        let shown = [game.disclosures(A), game.disclosures(B)];
        let exposed = &shown[actor.0 as usize];
        for (slot, id) in &self.slots {
            let Some(o) = s.objects.get(id) else {
                continue;
            };
            for viewer in [A, B] {
                // Report the actual M0 adapter's observation separately from
                // the public reveal and private scry facts at engine level.
                let known = match o.zone {
                    Zone::Library => shown[viewer.0 as usize].contains(id),
                    Zone::Hand => o.owner == viewer || shown[viewer.0 as usize].contains(id),
                    Zone::Battlefield | Zone::Stack if o.face_down => {
                        game.observation(viewer.0 as usize).contains(&o.base_name)
                            && !o.base_name.is_empty()
                    }
                    _ => true,
                };
                row[format!("{slot}.known{}", seat(viewer))] = json!(known);
            }
            row[format!("{slot}.exposed")] = json!(exposed.contains(id));
        }
        if game.end().is_some() {
            return row;
        }
        let private = |g: &Game| {
            [0, 1].map(|i| (g.0.players[i].hand.clone(), g.0.players[i].library.clone()))
        };
        let preserves = |g: &Game| {
            s.players.iter().enumerate().all(|(i, p)| {
                let sampled = &g.0.players[i];
                p.hand
                    .iter()
                    .filter(|id| p.id == actor || exposed.contains(*id))
                    .all(|id| sampled.hand.contains(id))
                    && p.library
                        .iter()
                        .enumerate()
                        .all(|(n, id)| !exposed.contains(id) || sampled.library.get(n) == Some(id))
            })
        };
        let samples = (73..89)
            .filter_map(|seed| game.world(seed))
            .collect::<Vec<_>>();
        if let Some(first) = samples.first() {
            row["sampledKnown"] = json!(samples.iter().all(&preserves));
            // Compare only genuinely distinct completions consistent with
            // public facts. A fixed hand and no other completion is untested.
            if let Some(other) = samples
                .iter()
                .find(|g| preserves(g) && private(g) != private(game))
            {
                let options = game.options();
                row["viewInvariant"] = json!(game.view() == other.view());
                row["menuInvariant"] = json!(options == other.options());
                row["sampleInvariant"] = json!(other
                    .world(73)
                    .is_some_and(|w| private(&w) == private(first)));
                if !options.is_empty() && !other.options().is_empty() {
                    let plan = |g: &Game| common::player::propose(g, 7, &g.view(), &g.options(), 3);
                    let proposal = plan(game);
                    row["policyInvariant"] = json!(proposal == plan(other));
                    row["sampleLines"] = json!(proposal.tested.len());
                    let mut fork = game.clone();
                    let reject = |g: &mut Game, id, cancel, expired| {
                        common::player::accept(g, id, options.len(), &proposal, cancel, expired)
                            .is_err()
                            && g.0 == game.0
                            && g.1 == game.1
                    };
                    row["staleSafe"] = json!(reject(&mut fork, 8, false, false));
                    row["cancelSafe"] = json!(reject(&mut fork, 7, true, false));
                    row["timeoutSafe"] = json!(reject(&mut fork, 7, false, true));
                }
            }
        }
        row
    }

    // Exercise every menu entry on an independent branch, then replay the
    // selected index via the existing adapter. Retain the engine events of
    // the selected branch. All logs are evaluator-only, including both views.
    fn submit(&mut self, index: Option<usize>, required: bool) -> Probe<()> {
        let menu = self.game.actions();
        let actor = self.game.actor();
        let views = [self.game.observation(0), self.game.observation(1)];
        let before = self.snapshot(&menu);
        let mut rejected = Vec::new();
        let mut child = None;
        let mut events = String::new();
        let mut mutated = false;
        for (i, action) in menu.iter().enumerate() {
            let mut fork = self.game.0.clone();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                apply(&mut fork, actor, action.clone())
            }));
            match outcome {
                Ok(Ok(result)) if result.disposition.is_applied() => {
                    if Some(i) == index {
                        events = format!("{:?}", result.events);
                        child = Some(fork);
                    }
                }
                Ok(Ok(_)) => rejected.push(json!([i, "reversed"])),
                Ok(Err(e)) => rejected.push(json!([i, e.to_string()])),
                Err(_) => rejected.push(json!([i, "ENGINE_CRASH"])),
            }
        }
        mutated |= self.snapshot(&menu) != before
            || views != [self.game.observation(0), self.game.observation(1)];
        let mut replay = None;
        let chosen = index.and_then(|i| menu.get(i));
        let status = if mutated {
            Err("STATE_MUTATION".to_owned())
        } else if let (Some(i), Some(fork)) = (index, child) {
            let res = self.game.apply(i);
            replay = Some(res.is_ok() && self.game.0 == fork);
            res.and_then(|_| {
                if replay == Some(true) {
                    Ok(())
                } else {
                    Err("REPLAY_DIVERGENCE".into())
                }
            })
        } else if chosen.is_some() {
            Err("offered action rejected on clone".to_owned())
        } else if required {
            Err(format!(
                "missing action at {}",
                self.game.0.waiting_for.variant_name()
            ))
        } else {
            Ok(())
        };
        self.trace.push(json!({
            "actor":seat(actor), "step":self.step, "action":chosen.map(|a|format!("{a:?}")),
            "offered":chosen.map(|_|true),"offers":menu.len(), "rejected":rejected, "mutated":mutated, "replay":replay,
            "menu":menu.iter().map(|a|format!("{a:?}")).collect::<Vec<_>>(),
            "events":events, "views":views,
        }));
        status
    }

    fn pick(&mut self, condition: impl Fn(&Action) -> bool) -> Probe<()> {
        let index = self.game.actions().iter().position(condition);
        self.submit(index, true)
    }

    // Phase's bounded AI candidates intentionally omit explicit mana taps
    // and some blocker combinations. Probe these separately through apply
    // and retain the omission, even when the engine accepts the command.
    fn explicit(&mut self, action: Action) -> Probe<()> {
        let menu = self.game.actions();
        if let Some(i) = menu.iter().position(|candidate| candidate == &action) {
            return self.submit(Some(i), true);
        }
        let actor = self.game.actor();
        let mut branch = self.game.0.clone();
        let events = apply(&mut branch, actor, action.clone()).map_err(|e| e.to_string())?;
        if !events.disposition.is_applied() {
            return Err("explicit command reversed".into());
        }
        self.submit(None, false)?;
        apply(&mut self.game.0, actor, action.clone()).map_err(|e| e.to_string())?;
        let replay = self.game.0 == branch;
        let row = self.trace.last_mut().unwrap();
        row["action"] = json!(format!("{action:?}"));
        row["offered"] = json!(false);
        row["events"] = json!(format!("{:?}", events.events));
        row["replay"] = json!(replay);
        if replay {
            Ok(())
        } else {
            Err("REPLAY_DIVERGENCE".into())
        }
    }

    fn id(&self, slot: &str) -> Probe<ObjectId> {
        self.slots
            .get(slot)
            .copied()
            .ok_or_else(|| format!("unknown slot {slot}"))
    }

    fn target(&self, slot: &str) -> Probe<TargetRef> {
        Ok(match slot {
            "A" => TargetRef::Player(A),
            "B" => TargetRef::Player(B),
            "top" => TargetRef::Object(self.game.0.stack.back().ok_or("empty stack")?.id),
            _ => TargetRef::Object(self.id(slot)?),
        })
    }

    fn cast(&mut self, slot: &str, targets: &[&str], activate: bool) -> Probe<()> {
        let id = self.id(slot)?;
        let split = targets
            .iter()
            .position(|arg| {
                matches!(
                    *arg,
                    "sacrifice"
                        | "exile"
                        | "convoke"
                        | "delve"
                        | "discard"
                        | "mana"
                        | "untap"
                        | "mutate"
                        | "madness"
                ) || arg.starts_with("X=")
            })
            .unwrap_or(targets.len());
        let (args, cost) = targets.split_at(split);
        let requested = args
            .iter()
            .map(|t| self.target(t))
            .collect::<Probe<Vec<_>>>()?;
        let mut x = None;
        let mut select = None;
        let mut taps = vec![];
        match cost {
            [] | ["mana"] | ["untap"] | ["mutate"] | ["madness"] => {}
            ["sacrifice" | "exile" | "discard", slot] => select = Some(self.id(slot)?),
            ["convoke", slot] => taps.push(self.id(slot)?),
            ["delve", "six"] => {
                let gy = &self.game.0.players[self.game.seat()].graveyard;
                if gy.len() != 6 {
                    return Err("delve expects six cards".into());
                }
                taps.extend(gy.iter().copied());
            }
            [arg] if arg.starts_with("X=") => {
                x = Some(arg[2..].parse::<u32>().map_err(|_| "bad X")?)
            }
            _ => return Err("unsupported cost".into()),
        }
        let mut tapped = 0;
        let alt = matches!(cost, ["exile", _] | ["mutate"]);
        if activate && (cost == ["mana"] || targets.is_empty()) {
            let mana = engine::game::mana_sources::activatable_mana_actions_for_player(
                &self.game.0,
                self.game.actor(),
            );
            if let Some(action) = mana.into_iter().find(|action| match action {
                Action::TapLandForMana { selection, .. }
                | Action::ActivateManaSource { selection } => selection.source.object_id == id,
                Action::ActivateAbility { source_id, .. } => *source_id == id,
                _ => false,
            }) {
                return self.explicit(action);
            }
        }
        self.pick(|a| match a {
            Action::CastSpell { object_id, .. } => {
                !activate && *object_id == id && cost != ["madness"]
            }
            Action::CastSpellAsMadness { object_id, .. } => cost == ["madness"] && *object_id == id,
            Action::ActivateAbility { source_id, .. } => {
                activate && *source_id == id && cost != ["mana"]
            }
            Action::ActivateManaSource { selection } | Action::TapLandForMana { selection, .. } => {
                activate && selection.source.object_id == id && cost != ["untap"]
            }
            _ => false,
        })?;
        // A sole target may be bound automatically. Inspect its identity
        // rather than treating the absence of a prompt as agreement.
        let mut remaining = requested.as_slice();
        for _ in 0..24 {
            let state = &self.game.0;
            if matches!(
                state.waiting_for,
                WaitingFor::Priority { .. } | WaitingFor::GameOver { .. }
            ) {
                break;
            }
            if self.any_trigger_order
                && matches!(state.waiting_for, WaitingFor::OrderTriggers { .. })
            {
                self.pick(|action| matches!(action, Action::OrderTriggers { .. }))?;
                continue;
            }
            let variant = if let WaitingFor::CastingVariantChoice { options, .. } =
                &state.waiting_for
            {
                options.iter().position(|option| match &option.variant {
                    engine::types::game_state::CastingVariant::Flashback => slot.starts_with("ag"),
                    engine::types::game_state::CastingVariant::Mutate => cost == ["mutate"],
                    engine::types::game_state::CastingVariant::Normal => !alt,
                    _ => false,
                })
            } else {
                None
            };
            let actions = self.game.actions();
            let index = actions.iter().position(|a| match a {
                Action::ChooseX { value } => x == Some(*value),
                Action::DecideOptionalCost { index } => alt && *index == 0,
                Action::ChooseCastingVariant { index } => Some(*index) == variant,
                Action::ChooseAlternativeCast { choice } => {
                    matches!(
                        choice,
                        engine::types::actions::AlternativeCastDecision::Alternative
                    ) == alt
                }
                Action::SelectCards { cards } => {
                    select.is_some_and(|card| cards.as_slice() == [card])
                }
                Action::TapForConvoke { object_id, .. } => taps.get(tapped) == Some(object_id),
                Action::PassPriority => {
                    tapped == taps.len()
                        && matches!(state.waiting_for, WaitingFor::ManaPayment { .. })
                }
                Action::DistributeAmong { distribution } => {
                    requested.len() == 2 && distribution.iter().all(|(_, n)| *n == 1)
                }
                Action::ChooseTarget { target: Some(t) } => Some(t) == remaining.first(),
                Action::SelectTargets { targets } => targets.as_slice() == remaining,
                _ => false,
            });

            self.submit(index, true)?;
            match &actions[index.unwrap()] {
                Action::SelectTargets { .. } => remaining = &[],
                Action::ChooseTarget { .. } => remaining = &remaining[1..],
                Action::TapForConvoke { .. } => tapped += 1,
                Action::ChooseX { .. } => x = None,
                _ => {}
            }
        }
        if !matches!(
            self.game.0.waiting_for,
            WaitingFor::Priority { .. } | WaitingFor::GameOver { .. }
        ) {
            return Err(format!(
                "unhandled cost or choice: {}",
                self.game.0.waiting_for.variant_name()
            ));
        }
        if x.is_some() {
            return Err("X not confirmed".into());
        }
        if !requested.is_empty() {
            let bound = self
                .game
                .0
                .stack
                .iter()
                .rev()
                .find(|e| e.source_id == id && (activate || e.id == id))
                .and_then(|entry| entry.ability())
                .ok_or("target binding unavailable")?;
            if bound.targets.as_slice() != requested.as_slice() {
                return Err(format!("target binding differs: {:?}", bound.targets));
            }
        }
        Ok(())
    }

    fn pass(&mut self) -> Probe<()> {
        self.pick(|a| matches!(a, Action::PassPriority))
    }

    fn advance(&mut self, stop: &str) -> Probe<()> {
        let turn = self.game.0.turn_number;
        for _ in 0..96 {
            let state = &self.game.0;
            let priority = matches!(state.waiting_for, WaitingFor::Priority { .. });
            if self.game.end().is_some() {
                return Ok(());
            }
            if self.any_trigger_order
                && matches!(state.waiting_for, WaitingFor::OrderTriggers { .. })
            {
                self.pick(|action| matches!(action, Action::OrderTriggers { .. }))?;
                continue;
            }
            if stop == "resolve"
                && self.mutate_top
                && matches!(state.waiting_for, WaitingFor::MutateMergeChoice { .. })
            {
                self.pick(|action| {
                    matches!(
                        action,
                        Action::ChooseMutateMergeSide {
                            side: engine::game::merge::MergeSide::Top
                        }
                    )
                })?;
                self.mutate_top = false;
                continue;
            }
            if stop == "resolve" && matches!(state.waiting_for, WaitingFor::UnlessPayment { .. }) {
                self.pick(|action| matches!(action, Action::PayUnlessCost { pay: false }))?;
                continue;
            }
            match stop {
                "resolve" if !priority || state.stack.is_empty() => return Ok(()),
                "damage" if priority && state.phase >= Phase::EndCombat => return Ok(()),
                "next"
                    if priority
                        && state.turn_number > turn
                        && state.phase == Phase::PreCombatMain =>
                {
                    return Ok(())
                }
                "attackers" if matches!(state.waiting_for, WaitingFor::DeclareAttackers { .. }) => {
                    return Ok(())
                }
                "blockers" if matches!(state.waiting_for, WaitingFor::DeclareBlockers { .. }) => {
                    return Ok(())
                }
                _ => {}
            }
            match state.waiting_for {
                WaitingFor::Priority{..} if stop == "blockers" && state.phase == Phase::DeclareBlockers =>
                    return Ok(()),
                WaitingFor::Priority{..} if stop == "blockers" && state.phase > Phase::DeclareBlockers =>
                    return Err("block declaration already skipped".into()),
                WaitingFor::Priority{..} if stop == "attackers" && state.phase >= Phase::DeclareAttackers =>
                    return Err("attack declaration already skipped".into()),
                WaitingFor::Priority{..} => self.pass()?,
                WaitingFor::DeclareAttackers{..} if stop == "next" =>
                    self.pick(|a|matches!(a,Action::DeclareAttackers{attacks,..} if attacks.is_empty()))?,
                WaitingFor::DeclareBlockers{..} if stop == "damage" || stop == "next" =>
                    self.pick(|a|matches!(a, Action::DeclareBlockers{assignments} if assignments.is_empty()))?,
                _ if stop == "damage" || stop == "next" => {
                    let actions = self.game.actions();
                    let best = actions.iter().enumerate().filter_map(|(i, a)| match a {
                        Action::AssignCombatDamage{trample_damage,..} => Some((i,*trample_damage)),
                        Action::AssignBlockerDamage{..} => Some((i,0)),
                        _ => None,
                    }).max_by_key(|&(_,damage)|damage).map(|(i,_)|i);
                    self.submit(best,true)?;
                }
                _ => return Err(format!("unexpected {}",state.waiting_for.variant_name())),
            }
        }
        Err("STALLED_DECISION: advance cap".into())
    }

    fn command(&mut self, step: &str) -> Probe<()> {
        let words = step.split_whitespace().collect::<Vec<_>>();
        match words.as_slice() {
            ["inspect"] => self.submit(None, false),
            ["pass"] => self.pass(),
            ["resolve"] | ["damage"] | ["attackers"] | ["blockers"] | ["next"] => {
                self.advance(step)
            }
            ["play", slot] => {
                let id = self.id(slot)?;
                self.pick(|a| matches!(a, Action::PlayLand{object_id,..} if *object_id == id))
            }

            ["attack", slots @ ..] if !slots.is_empty() => {
                self.advance("attackers")?;
                let enemy = if self.game.actor() == A { B } else { A };
                let ids = slots
                    .iter()
                    .filter(|s| **s != "none")
                    .map(|s| self.id(s))
                    .collect::<Probe<Vec<_>>>()?;
                self.pick(|a| {
                    matches!(a,Action::DeclareAttackers{attacks,..} if attacks.len() == ids.len()
                    && ids.iter().all(|id| attacks.contains(&(*id,AttackTarget::Player(enemy)))))
                })
            }
            ["block", slots @ ..]
                if slots == ["none"] || (!slots.is_empty() && slots.len() % 2 == 0) =>
            {
                self.advance("blockers")?;
                if slots == ["none"]
                    && self.game.0.phase == Phase::DeclareBlockers
                    && matches!(self.game.0.waiting_for, WaitingFor::Priority { .. })
                    && self.trace.last().is_some_and(|row| {
                        row["events"]
                            .as_str()
                            .is_some_and(|s| s.contains("BlockersDeclared { assignments: []"))
                    })
                {
                    return Ok(());
                }
                let pairs = slots
                    .chunks_exact(2)
                    .map(|pair| Ok((self.id(pair[0])?, self.id(pair[1])?)))
                    .collect::<Probe<Vec<_>>>()?;
                self.explicit(Action::DeclareBlockers { assignments: pairs })
            }
            ["order", first, second] => {
                let (x, y) = (self.id(first)?, self.id(second)?);
                let WaitingFor::ReplacementChoice { candidates, .. } = &self.game.0.waiting_for
                else {
                    return Err("replacement order not offered".into());
                };
                if !candidates.iter().any(|c| c.source_id == y) {
                    return Err("second source missing".into());
                }
                let wanted = candidates
                    .iter()
                    .position(|c| c.source_id == x)
                    .ok_or("first source missing")?;
                self.pick(|a| matches!(a, Action::ChooseReplacement{index} if *index == wanted))
            }
            ["morph", slot] | ["cast", slot, "morph"] => {
                let id = self.id(slot)?;
                self.explicit(Action::PlayFaceDown {
                    object_id: id,
                    card_id: self.game.0.objects[&id].card_id,
                })
            }
            ["madness", slot, target] => self.cast(slot, &[target, "madness"], false),
            ["mutate", slot, target, "top"] => {
                self.mutate_top = true;
                self.cast(slot, &[target, "mutate"], false)
            }
            ["cast", slot, targets @ ..] => self.cast(slot, targets, false),
            ["activate", slot, targets @ ..] => self.cast(slot, targets, true),
            ["turnup", slot] => {
                let id = self.id(slot)?;
                self.pick(|a| matches!(a, Action::TurnFaceUp{object_id,..} if *object_id == id))
            }
            ["keep", "top"] if matches!(self.game.0.waiting_for, WaitingFor::ScryChoice { .. }) => {
                self.pick(|a| matches!(a,Action::SelectCards{cards} if cards.is_empty()))
            }
            ["keep", "targets"] => self.pick(|a| matches!(a, Action::KeepAllCopyTargets)),
            ["choose", slot] | ["proliferate", slot] => {
                let target = self.target(slot)?;
                self.pick(|a| match a {
                    Action::ChooseTarget{target:Some(t)} => t == &target,
                    Action::SelectTargets{targets} => targets.as_slice() == std::slice::from_ref(&target),
                    Action::ChooseLegend{keep} => matches!(&target,TargetRef::Object(id) if keep == id),
                    Action::SelectCards{cards} => matches!(&target,TargetRef::Object(id) if cards.as_slice() == std::slice::from_ref(id)),
                    _ => false,
                })
            }
            ["accept"] | ["decline"] => self.pick(|a| match a {
                Action::CascadeChoice { choice } => {
                    matches!(choice, engine::types::actions::CastChoice::Cast) == (step == "accept")
                }
                Action::DecideOptionalEffect { accept } => *accept == (step == "accept"),
                Action::SelectCards { cards } => step == "decline" && cards.is_empty(),
                _ => false,
            }),
            ["choice", index] => self.submit(index.parse().ok(), true),
            _ => Err(format!("unsupported script: {step}")),
        }
    }
}

fn dispatch(req: Value) -> Probe<Value> {
    if req["op"] == "load" {
        let mut cards = json!({});
        for row in req["cards"].as_array().ok_or("missing cards")? {
            let name = row["name"].as_str().ok_or("missing name")?;
            cards[name] = POOL.with(|pool| pool.borrow_mut().load(row, name));
        }
        return Ok(json!({"cards":cards}));
    }
    if req["op"] != "run" {
        return Err("unsupported op".into());
    }
    let db = POOL.with(|pool| pool.borrow_mut().database())?;
    let start = common::Instant::now();
    let mut trial = Trial::setup(db, &req)?;
    let init_ns = start.elapsed().as_nanos() as u64;
    let audit = req["audit"] == true
        || req["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("hidden"));
    let mut states = vec![trial.state(audit)];
    let mut error = None;
    for step in req["steps"].as_array().ok_or("missing steps")? {
        let command = step.as_str().ok_or("bad step")?;
        trial.step += 1;
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trial.command(command)))
            .unwrap_or_else(|_| Err("ENGINE_CRASH".into()));
        if let Err(reason) = res {
            error = Some(format!("step {} {command}: {reason}", trial.step));
            break;
        }
        states.push(trial.state(audit));
    }
    let mut result = json!({"states":states, "trace":trial.trace,"init_ns":init_ns,"error":error});
    if req["measure"] == true && error.is_none() {
        result["measure"] = common::measure(&trial.game, &req);
    }
    Ok(result)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn fidelity(input: &str) -> String {
    serde_json::from_str(input)
        .map_err(|e| e.to_string())
        .and_then(dispatch)
        .unwrap_or_else(|e| json!({"states":[], "trace":[], "error":e}))
        .to_string()
}
