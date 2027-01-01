//! Phase headless adapter. Neither the renderer nor phase-ai is linked.
mod cards;
mod fidelity;
mod trials;
use common::{Choice, Engine};
use engine::{
    ai_support::{legal_actions, validated_candidate_actions_for_semantic_owner},
    game::{
        deck_loading::create_object_from_card_face,
        engine::{apply, new_game, start_game_with_starting_player},
        object_reads::Reader::Outside,
        printed_cards::install_card_db,
    },
    types::{
        ability::TargetRef,
        actions::{GameAction as Action, MulliganChoice},
        game_state::{GameRng, GameState, WaitingFor},
        identifiers::ObjectId,
        player::PlayerId,
        zones::Zone,
    },
};
pub use fidelity::fidelity;
use rand::{seq::SliceRandom, SeedableRng};
use rand_chacha::ChaCha20Rng;
use std::{collections::HashSet, sync::Arc};

#[derive(Clone)]
// This supplemental list tracks creatures seen returning to hand. Other
// disclosures come from the engine's viewer-specific knowledge and reveals.
pub struct Game(GameState, Vec<ObjectId>);

impl Game {
    fn disclosures(&self, viewer: PlayerId) -> HashSet<ObjectId> {
        let s = &self.0;
        let mut shown = engine::game::derived::continuously_revealed_cards(s);
        shown.extend(s.revealed_cards.iter().copied());
        shown.extend(self.1.iter().copied());
        for p in &s.players {
            shown.extend(
                p.hand
                    .iter()
                    .chain(p.library.iter())
                    .filter(|id| s.viewer_knows_card_identity(viewer, **id))
                    .copied(),
            );
        }
        if let WaitingFor::ScryChoice { player, cards } = &s.waiting_for {
            if *player == viewer {
                shown.extend(cards.iter().copied());
            }
        }
        shown
    }

    fn actor(&self) -> PlayerId {
        let w = &self.0.waiting_for;
        w.acting_player()
            .or_else(|| w.acting_players().first().copied())
            .unwrap_or(self.0.active_player)
    }

    fn actions(&self) -> Vec<Action> {
        // Seat-specific validation matters for simultaneous opening-hand choices.
        match self.0.waiting_for {
            WaitingFor::GameOver { .. } => vec![],
            WaitingFor::MulliganDecision { .. } | WaitingFor::OpeningHandBottomCards { .. } => {
                validated_candidate_actions_for_semantic_owner(&self.0, self.actor())
                    .into_iter()
                    .map(|x| x.action)
                    .collect()
            }
            _ => legal_actions(&self.0),
        }
    }

    fn choice(&self, a: &Action) -> Choice {
        use Action::*;
        let s = &self.0;
        let who = self.actor();
        let target_rank = |target: &TargetRef| match target {
            TargetRef::Player(p) => {
                if *p == who {
                    -50
                } else {
                    75
                }
            }
            TargetRef::Object(id) => {
                if s.objects.get(id).is_some_and(|obj| obj.controller == who) {
                    -50
                } else {
                    70
                }
            }
        };
        let mut label = format!("{a:?}");
        let rank = match a {
            PlayLand { object_id, .. } => {
                label = format!("land {} #{}", s.objects[object_id].name, object_id.0);
                100
            }
            CastSpell { object_id, .. } => {
                let obj = &s.objects[object_id];
                label = format!("cast {} {label}", obj.name);
                match obj.name.as_str() {
                    "Counterspell" | "Negate" if !s.stack.iter().any(|x| x.controller != who) => -1,
                    "Unsummon"
                        if !s.battlefield.iter().any(|id| {
                            s.objects[id].controller != who
                                && s.objects[id].power(Outside).is_some()
                        }) =>
                    {
                        -1
                    }
                    _ if obj.power(Outside).is_some() => 80,
                    _ => 70,
                }
            }
            DeclareAttackers { attacks, .. } => 50 + attacks.len() as i32,
            DeclareBlockers { assignments } => 50 + assignments.len() as i32,
            ChooseTarget { target: Some(t) } => target_rank(t),
            SelectTargets { targets } => targets.iter().map(target_rank).sum(),
            MulliganDecision {
                choice: MulliganChoice::Keep,
            } => 20,
            MulliganDecision { .. } => -50,
            DecideOptionalEffect { accept: true } => 100,
            PassPriority => 0,
            CancelCast
            | Concede { .. }
            | ActivateAbility { .. }
            | DecideOptionalEffectAndRemember { .. } => -100,
            _ if matches!(s.waiting_for, WaitingFor::Priority { .. }) => -50,
            _ => 1,
        };
        Choice::new(label, rank)
    }

    fn observation(&self, seat: usize) -> String {
        // Explicit allowlist for these decks. Never serialize private state or RNG.
        let s = &self.0;
        let zones = s
            .players
            .iter()
            .map(|p| (p.life, p.hand.len(), p.library.len()))
            .collect::<Vec<_>>();
        let names = |id: &ObjectId| s.objects[id].name.as_str();
        let own = s.players[seat].hand.iter().map(names).collect::<Vec<_>>();
        let known = self.1.iter().map(names).collect::<Vec<_>>();
        let shown = self.disclosures(PlayerId(seat as u8));
        let mut disclosures = vec![];
        for (i, player) in s.players.iter().enumerate() {
            if i != seat {
                let mut cards = player
                    .hand
                    .iter()
                    .filter(|id| shown.contains(*id) && !self.1.contains(id))
                    .map(names)
                    .collect::<Vec<_>>();
                cards.sort_unstable();
                if !cards.is_empty() {
                    disclosures.push(format!("p{i} hand {cards:?}"));
                }
            }
            for (n, id) in player.library.iter().enumerate() {
                if shown.contains(id) {
                    disclosures.push(format!("p{i} library {n} {:?}", names(id)));
                }
            }
        }
        let board = s
            .battlefield
            .iter()
            .map(|id| {
                let o = &s.objects[id];
                (
                    id,
                    if o.face_down && o.controller.0 as usize != seat {
                        "face-down"
                    } else {
                        o.name.as_str()
                    },
                    o.controller,
                    o.tapped,
                    o.power(Outside),
                    o.toughness(Outside),
                    o.damage_marked(Outside),
                )
            })
            .collect::<Vec<_>>();
        let stack = s
            .stack
            .iter()
            .map(|e| {
                (
                    e.controller,
                    s.objects.get(&e.source_id).map(|o| {
                        if o.face_down && o.controller.0 as usize != seat {
                            "face-down"
                        } else {
                            o.name.as_str()
                        }
                    }),
                )
            })
            .collect::<Vec<_>>();
        let mut view = format!(
            "{} {:?} {:?} {} {:?} {zones:?} {own:?} {known:?} {board:?} {stack:?}",
            s.turn_number,
            s.phase,
            s.active_player,
            s.waiting_for.variant_name(),
            self.actor()
        );
        if !disclosures.is_empty() {
            view.push_str(&format!(" {disclosures:?}"));
        }
        view
    }
}

impl Engine for Game {
    fn new(seed: u32) -> Self {
        let db = Arc::clone(&cards::DECKS);
        let mut s = new_game(seed as u64);
        install_card_db(&mut s, db.clone());
        for seat in 0..2 {
            for name in common::deck(common::control_seat(seat)) {
                create_object_from_card_face(
                    &mut s,
                    db.get_face_by_name(name).unwrap(),
                    PlayerId(seat as u8),
                );
            }
        }
        start_game_with_starting_player(&mut s, PlayerId(common::starter() as u8));
        Self(s, vec![])
    }
    fn seat(&self) -> usize {
        self.actor().0 as usize
    }
    fn view(&self) -> String {
        self.observation(self.seat())
    }
    fn options(&self) -> Vec<Choice> {
        self.actions().iter().map(|a| self.choice(a)).collect()
    }
    fn apply(&mut self, index: usize) -> Result<(), String> {
        let actor = self.actor();
        let a = self
            .actions()
            .into_iter()
            .nth(index)
            .ok_or("invalid option")?;
        let board = self.0.battlefield.clone();
        apply(&mut self.0, actor, a).map_err(|e| e.to_string())?;
        let in_hand = |id: &ObjectId| self.0.objects.get(id).is_some_and(|o| o.zone == Zone::Hand);
        self.1.retain(in_hand);
        self.1
            .extend(board.iter().filter(|id| in_hand(id)).copied());
        Ok(())
    }
    fn score(&self, seat: usize) -> i32 {
        let s = &self.0;
        if let WaitingFor::GameOver { winner } = s.waiting_for {
            return winner.map_or(0, |p| if p.0 as usize == seat { 10000 } else { -10000 });
        }
        let value = |i: usize| {
            s.players[i].life
                + s.battlefield
                    .iter()
                    .map(|id| &s.objects[id])
                    .filter(|o| o.controller.0 as usize == i)
                    .map(|o| 2 * i32::from(o.power(Outside).is_some()))
                    .sum::<i32>()
        };
        value(seat) - value(1 - seat)
    }
    fn end(&self) -> Option<String> {
        if let WaitingFor::GameOver { winner } = self.0.waiting_for {
            Some(winner.map_or("draw".into(), |p| format!("win{}", p.0)))
        } else {
            None
        }
    }
    fn world(&self, seed: u32) -> Option<Self> {
        if matches!(
            self.0.waiting_for,
            WaitingFor::MulliganDecision { .. } | WaitingFor::OpeningHandBottomCards { .. }
        ) {
            return None;
        }
        let mut s = self.0.clone();
        let mut rng = ChaCha20Rng::seed_from_u64(seed as u64);
        s.rng_seed = seed as u64;
        s.rng = GameRng::seed_from_u64(s.rng_seed);
        let shown = self.disclosures(self.actor());
        for (i, p) in s.players.iter_mut().enumerate() {
            // Sample only unknown slots. A publicly revealed top or a
            // private look must not move into another slot or into a hand.
            let known: Vec<_> = p
                .hand
                .iter()
                .filter(|id| i == self.seat() || shown.contains(*id))
                .copied()
                .collect();
            let n = p.hand.len() - known.len();
            let mut ids: Vec<_> = p
                .hand
                .iter()
                .filter(|id| !known.contains(id))
                .chain(p.library.iter().filter(|id| !shown.contains(*id)))
                .copied()
                .collect();
            ids.sort_unstable_by_key(|id| (s.objects[id].name.as_str(), id.0));
            ids.shuffle(&mut rng);
            if n > 0 {
                p.hand = known.into_iter().chain(ids[..n].iter().copied()).collect();
            }
            let mut draws = ids[n..].iter().copied();
            p.library = p
                .library
                .iter()
                .map(|id| {
                    if shown.contains(id) {
                        *id
                    } else {
                        draws.next().expect("one draw per unknown library position")
                    }
                })
                .collect();
            for (j, id) in ids.iter().enumerate() {
                let zone = if j < n { Zone::Hand } else { Zone::Library };
                if s.objects[id].zone != zone {
                    s.objects.get_mut(id)?.zone = zone;
                }
            }
        }
        Some(Self(s, self.1.clone()))
    }
}

pub use trials::fixtures;
common::export!(Game, fixtures);
