//! A deliberately narrow adapter for the M0 lists. No upstream bot or renderer.
use common::{Choice, Engine};
use mtg_engine::{
    rng::Rng, Action, CardDb, CardDef, Decision, Game as State, PlayerId, Target, Zone,
};
use std::sync::{Arc, OnceLock};
mod trials;
pub use trials::fixtures;
mod fidelity;
pub use fidelity::fidelity;

const RED: PlayerId = PlayerId(0);
const UW: PlayerId = PlayerId(1);
const SCRIPTS: &[&str] = include!(concat!(env!("OUT_DIR"), "/scripts.rs"));

fn database(revised: bool) -> CardDb {
    let mut db = CardDb::from_texts(SCRIPTS.iter().copied());
    let scout = include_str!("../cards/scout.txt");
    db.add_custom_card(&scout.replace("PT:2/2", if revised { "PT:3/2" } else { "PT:2/2" }));
    db.add_custom_card(include_str!("../cards/arc.txt"));
    db.add_custom_card(include_str!("../cards/broker.txt"));
    db
}

#[derive(Clone)]
pub struct Game(State);

impl Game {
    fn actions(&self) -> Vec<Action> {
        let g = &self.0;
        match g.pending() {
            Decision::Priority { player } => g.legal_actions(player),
            Decision::Mulligan { hand, bottom, .. } => {
                let mut out = vec![Action::Mulligan {
                    keep: true,
                    bottom: hand[..bottom].to_vec(),
                }];
                if bottom < hand.len() {
                    out.push(Action::Mulligan {
                        keep: false,
                        bottom: vec![],
                    });
                }
                if bottom == 1 {
                    out.extend(hand[1..].iter().map(|id| Action::Mulligan {
                        keep: true,
                        bottom: vec![*id],
                    }));
                }
                out
            }
            Decision::DeclareAttackers {
                candidates,
                defenders,
                ..
            } => {
                let mut out = vec![Action::DeclareAttackers { attackers: vec![] }];
                for defender in defenders {
                    let all: Vec<_> = candidates
                        .iter()
                        .copied()
                        .filter(|&c| g.can_attack(c, defender))
                        .map(|c| (c, defender))
                        .collect();
                    if all.len() > 1 {
                        out.extend(all.iter().map(|&pair| Action::DeclareAttackers {
                            attackers: vec![pair],
                        }));
                    }
                    if !all.is_empty() {
                        out.push(Action::DeclareAttackers { attackers: all });
                    }
                }
                out
            }
            Decision::DeclareBlockers {
                candidates,
                attackers,
                ..
            } => {
                let mut out = vec![Action::DeclareBlockers { blocks: vec![] }];
                let mut spread = vec![];
                for b in candidates {
                    let mut assigned = false;
                    for &a in &attackers {
                        if g.can_block(b, a) {
                            out.push(Action::DeclareBlockers {
                                blocks: vec![(b, a)],
                            });
                            if !assigned && !spread.iter().any(|&(_, x)| x == a) {
                                spread.push((b, a));
                                assigned = true;
                            }
                        }
                    }
                }
                if spread.len() > 1 {
                    out.push(Action::DeclareBlockers { blocks: spread });
                }
                out
            }
            Decision::PickOptions {
                options,
                min,
                max: 1,
                ..
            } => {
                let mut out: Vec<_> = (0..options.len())
                    .map(|i| Action::PickOptions { picks: vec![i] })
                    .collect();
                if min == 0 {
                    out.push(Action::PickOptions { picks: vec![] });
                }
                out
            }
            Decision::PickCards {
                options,
                min,
                max: 1,
                ..
            } => {
                let mut out: Vec<_> = options
                    .into_iter()
                    .map(|id| Action::PickCards { cards: vec![id] })
                    .collect();
                if min == 0 {
                    out.push(Action::PickCards { cards: vec![] });
                }
                out
            }
            Decision::PickTargets {
                options,
                min,
                max: 1,
                ..
            } => {
                let mut out: Vec<_> = options
                    .into_iter()
                    .map(|t| Action::PickTargets { targets: vec![t] })
                    .collect();
                if min == 0 {
                    out.push(Action::PickTargets { targets: vec![] });
                }
                out
            }
            Decision::PickCards {
                options, min, max, ..
            } if min == max && min > 0 && min <= options.len() => vec![Action::PickCards {
                cards: options[..min].to_vec(),
            }],
            // Decline optional loop shortcuts. Keep every future decision explicit.
            Decision::PickNumber {
                purpose: mtg_engine::decision::Purpose::LoopRepeat,
                min: 0,
                ..
            } => vec![Action::PickNumber { n: 0 }],
            Decision::Allocate { suggested, .. } => vec![Action::Allocate { amounts: suggested }],
            // Unhandled prompts stop the match. No blind scenario::default_answer fallback.
            _ => vec![],
        }
    }

    fn choice(&self, a: &Action) -> Choice {
        let g = &self.0;
        // Source IDs in hypothetical hands can encode whether a card was
        // originally in the real library. Reply labels use hand slots only.
        let source = |c| {
            let slot = g.players[self.seat()].hand.iter().position(|&id| id == c);
            format!(
                "{} hand[{}]",
                g.obj(c).def.name,
                slot.expect("M0 cast from hand")
            )
        };
        match a {
            Action::Pass => Choice::new("pass", 0),
            Action::PlayLand { card, .. } => Choice::new(format!("land {}", source(*card)), 100),
            Action::Cast { card, choices } => {
                let us = self.seat();
                let rank = match choices.targets.iter().flatten().next() {
                    Some(Target::Player(p)) if p.index() == us => -50,
                    Some(Target::Object(c)) if g.obj(*c).controller.index() == us => -50,
                    Some(Target::Object(_)) => 70,
                    Some(Target::Player(_)) => 75,
                    None if g.obj(*card).def.is_creature() => 80,
                    _ => 70,
                };
                Choice::new(
                    format!("cast {} {:?} autopay", source(*card), choices.targets),
                    rank,
                )
            }
            Action::ActivateMana { .. } => Choice::new(format!("manual {a:?}"), -100),
            Action::DeclareAttackers { attackers } => {
                Choice::new(format!("attack {attackers:?}"), 50 + attackers.len() as i32)
            }
            Action::DeclareBlockers { blocks } => {
                Choice::new(format!("block {blocks:?}"), 50 + blocks.len() as i32)
            }
            Action::Mulligan { keep, .. } => {
                Choice::new(format!("{a:?}"), if *keep { 20 } else { -50 })
            }
            Action::Allocate { .. } => Choice::new(format!("suggested {a:?}"), 0),
            Action::PickCards { cards } => {
                let mode = if cards.len() > 1 {
                    "first legal"
                } else {
                    "choose"
                };
                let selected: Vec<_> = cards.iter().copied().map(source).collect();
                Choice::new(format!("{mode} {selected:?}"), 10)
            }
            _ => Choice::new(format!("{a:?}"), 10),
        }
    }
}

impl Engine for Game {
    fn new(seed: u32) -> Self {
        static DECKS: OnceLock<[Vec<Arc<CardDef>>; 2]> = OnceLock::new();
        let cards = DECKS.get_or_init(|| {
            let mut db = database(false);
            [0, 1].map(|p| {
                common::deck(p)
                    .into_iter()
                    .map(|n| db.get(n).expect("compiled release script"))
                    .collect()
            })
        });
        let mut g = State::new(2, seed.into());
        for player in [RED, UW] {
            // Cache by deck identity. Apply this match's seat assignment only
            // when copying the definitions into the new private state.
            for card in &cards[common::control_seat(player.index())] {
                g.create_card(player, card.clone(), Zone::Library);
            }
        }
        g.start(PlayerId(common::starter() as u8), 7);
        Self(g)
    }
    fn seat(&self) -> usize {
        self.0.pending().player().unwrap_or(RED).index()
    }
    fn options(&self) -> Vec<Choice> {
        self.actions().iter().map(|a| self.choice(a)).collect()
    }
    fn view(&self) -> String {
        let player = self.0.pending().player().unwrap_or(RED);
        serde_json::to_string(&self.0.view_for(player)).unwrap()
    }
    fn apply(&mut self, index: usize) -> Result<(), String> {
        let p = self.0.pending().player().ok_or("no actor")?;
        let a = self
            .actions()
            .into_iter()
            .nth(index)
            .ok_or("invalid option")?;
        self.0.submit(p, a).map(|_| ()).map_err(|e| e.to_string())
    }
    fn end(&self) -> Option<String> {
        self.0.game_over.as_ref().map(|w| match w.as_slice() {
            [p] => format!("win{}", p.0),
            _ => "draw".into(),
        })
    }
    fn score(&self, seat: usize) -> i32 {
        if let Some(w) = &self.0.game_over {
            return match w.as_slice() {
                [p] if p.index() == seat => 10000,
                [_] => -10000,
                _ => 0,
            };
        }
        let value = |p: usize| {
            self.0.players[p].life
                + self
                    .0
                    .battlefield
                    .iter()
                    .filter(|&&id| self.0.obj(id).controller.index() == p && self.0.is_creature(id))
                    .count() as i32
                    * 2
        };
        value(seat) - value(1 - seat)
    }
    fn world(&self, seed: u32) -> Option<Self> {
        let g = &self.0;
        let viewer = g.pending().player()?;
        // A suspended operation can hold a second private snapshot. Never
        // expose it to a rollout, and do not perturb queued mulligan answers.
        if !matches!(
            g.pending(),
            Decision::Priority { .. }
                | Decision::DeclareAttackers { .. }
                | Decision::DeclareBlockers { .. }
        ) {
            return None;
        }
        let mut w = g.clone();
        w.rng = Rng::new(seed.into());
        for p in [RED, UW] {
            let slots: Vec<_> = g
                .player(p)
                .hand
                .iter()
                .enumerate()
                .map(|(i, &c)| (Zone::Hand, i, c))
                .chain(
                    g.player(p)
                        .library
                        .iter()
                        .enumerate()
                        .map(|(i, &c)| (Zone::Library, i, c)),
                )
                .filter(|&(_, _, c)| !g.knows(viewer, c))
                .collect();
            // The upstream sampler consumes the true permutation. Sort first,
            // including our own unknown draws. Open lists, no replacement.
            let mut pool: Vec<_> = slots.iter().map(|&(_, _, c)| c).collect();
            pool.sort_unstable_by_key(|&c| (&g.obj(c).def.name, c));
            w.rng.shuffle(&mut pool);
            for ((zone, index, _), card) in slots.into_iter().zip(pool) {
                let player = &mut w.players[p.index()];
                if zone == Zone::Hand {
                    player.hand[index] = card;
                } else {
                    player.library[index] = card;
                }
                if g.obj(card).zone != zone {
                    Arc::make_mut(&mut w.objects[card.index()]).zone = zone;
                }
            }
        }
        Some(Self(w))
    }
}

common::export!(Game, fixtures);
