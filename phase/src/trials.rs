//! The only synthetic operations are placement before play and the injected
//! invalid cast. All accepted actions are selected from Phase's legal menu.
use super::*;
use engine::{
    database::CardDatabase,
    game::{printed_cards::apply_card_face_to_object, zones::create_object},
    types::{identifiers::CardId, phase::Phase},
};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const SCOUT: &str = "Cinder Scout";
const ARC: &str = "Cinder Arc";
const BROKER: &str = "Cinder Broker";
type Check = Result<String, String>;

#[derive(Clone)]
struct Trial {
    game: Game,
    db: Arc<CardDatabase>,
    trace: Vec<String>,
}
impl Trial {
    fn setup(db: &Arc<CardDatabase>, mana: [&str; 2]) -> Self {
        let mut s = new_game(42);
        install_card_db(&mut s, db.clone());
        for player in [A, B] {
            s.priority_passing_modes.insert(
                player,
                engine::types::game_state::PriorityPassingMode::FullControl,
            );
        }
        s.phase = Phase::PreCombatMain;
        s.turn_number = 2;
        s.active_player = A;
        s.priority_player = A;
        s.waiting_for = WaitingFor::Priority { player: A };
        let mut t = Trial {
            game: Game(s, vec![]),
            db: db.clone(),
            trace: vec![],
        };
        for (seat, pool) in mana.iter().enumerate() {
            for symbol in pool.chars() {
                let name = match symbol {
                    'R' => "Mountain",
                    'U' => "Island",
                    'W' => "Plains",
                    'G' => "Forest",
                    _ => unreachable!(),
                };
                t.put(PlayerId(seat as u8), Zone::Battlefield, name);
            }
        }
        t
    }
    fn put(&mut self, who: PlayerId, z: Zone, name: &str) -> ObjectId {
        let s = &mut self.game.0;
        let card = CardId(s.next_object_id);
        let id = create_object(s, card, who, name.into(), z);
        apply_card_face_to_object(
            s.objects.get_mut(&id).unwrap(),
            self.db.get_face_by_name(name).unwrap(),
        );
        id
    }
    fn find(&self, p: impl Fn(&Action) -> bool) -> Option<usize> {
        self.game.actions().iter().position(p)
    }
    fn step(&mut self, p: impl Fn(&Action) -> bool) -> Result<(), String> {
        let menu = self.game.options();
        let i = self.find(p).ok_or_else(|| {
            format!(
                "no action {} {menu:?} after {:?}",
                self.game.view(),
                self.trace
            )
        })?;
        let before = self.game.seat();
        self.game.apply(i)?;
        self.trace.push(format!("{before}:{}", menu[i].label));
        Ok(())
    }
    fn cast(&mut self, id: ObjectId) -> Result<(), String> {
        self.step(|a| matches!(a,Action::CastSpell{object_id,..} if *object_id==id))
    }
    fn pass(&mut self) -> Result<(), String> {
        self.step(|a| matches!(a, Action::PassPriority))
    }
    fn target(&mut self, t: TargetRef) -> Result<(), String> {
        // Phase can bind the sole legal target while casting, without a prompt.
        // A priority window alone is insufficient evidence of the requested target.
        if matches!(self.game.0.waiting_for, WaitingFor::Priority { .. }) {
            let entry = self
                .game
                .0
                .stack
                .back()
                .ok_or("no spell for automatic target")?;
            let ability = entry.ability().ok_or("missing targeted ability")?;
            if ability.targets.as_slice() != std::slice::from_ref(&t) {
                return Err(format!(
                    "expected {t:?}, stack targets {:?}",
                    ability.targets
                ));
            }
            self.trace.push(format!("auto target {t:?}"));
            return Ok(());
        }
        self.step(|a| match a {
            Action::ChooseTarget { target: Some(x) } => *x == t,
            Action::SelectTargets { targets } => targets.as_slice() == std::slice::from_ref(&t),
            _ => false,
        })
    }
    // Pass priority until a non-priority choice, terminal or an empty stack.
    fn resolve(&mut self) -> Result<(), String> {
        for _ in 0..12 {
            if self.game.0.stack.is_empty()
                || !matches!(self.game.0.waiting_for, WaitingFor::Priority { .. })
            {
                return Ok(());
            }
            self.pass()?;
        }
        Err("resolution cap".into())
    }
    fn check(&self, ok: bool, detail: &str) -> Check {
        let msg = format!("{detail} trace={:?} final={}", self.trace, self.game.view());
        if ok {
            Ok(msg)
        } else {
            Err(msg)
        }
    }
    fn payment(mut self, expected: bool) -> Check {
        let id = self.put(A, Zone::Hand, SCOUT);
        let offered = self
            .find(|a| matches!(a,Action::CastSpell{object_id,..} if *object_id==id))
            .is_some();
        if expected {
            self.cast(id)?;
            self.resolve()?;
            let s = &self.game.0;
            let tapped = s
                .battlefield
                .iter()
                .filter(|id| s.objects[id].tapped)
                .count();
            self.check(
                offered && s.battlefield.contains(&id) && tapped == 2,
                &format!("paid={tapped}"),
            )
        } else {
            let mut copy = self.game.clone();
            let forced = Action::CastSpell {
                object_id: id,
                card_id: copy.0.objects[&id].card_id,
                targets: vec![],
                payment_mode: Default::default(),
            };
            let rejected = apply(&mut copy.0, A, forced).is_err();
            self.check(
                !offered && rejected && copy.view() == self.game.view(),
                &format!("offered={offered} rejected={rejected}"),
            )
        }
    }
    fn combat(mut self, power: i32, block: bool) -> Check {
        let id = self.put(A, Zone::Hand, SCOUT);
        let defender = block.then(|| self.put(B, Zone::Battlefield, SCOUT));
        self.put(A, Zone::Library, "Mountain");
        self.put(B, Zone::Library, "Island");
        self.cast(id)?;
        self.resolve()?;
        let mut attack_turn = 0;
        let mut blocked = false;
        for _ in 0..90 {
            let s = &self.game.0;
            match s.waiting_for {
                WaitingFor::Priority { .. }
                    if s.turn_number >= 4 && s.phase >= Phase::CombatDamage =>
                {
                    break
                }
                WaitingFor::Priority { .. } => self.pass()?,
                WaitingFor::DeclareAttackers { .. }
                    if s.active_player == A && s.turn_number >= 4 =>
                {
                    attack_turn = s.turn_number;
                    self.step(|a|matches!(a,Action::DeclareAttackers{attacks,..} if attacks.iter().any(|(x,_)|*x==id)))?;
                }
                WaitingFor::DeclareAttackers { .. } => {
                    if self.find(|a|matches!(a,Action::DeclareAttackers{attacks,..} if attacks.iter().any(|(x,_)|*x==id))).is_some(){return Err("early attack".into())}
                    self.step(
                        |a| matches!(a,Action::DeclareAttackers{attacks,..} if attacks.is_empty()),
                    )?;
                }
                WaitingFor::DeclareBlockers { .. } => {
                    self.step(|a|matches!(a,Action::DeclareBlockers{assignments} if assignments.is_empty()!=block))?;
                    blocked = block;
                }
                _ => {
                    return Err(format!(
                        "unexpected {} {:?}",
                        self.game.view(),
                        self.game.options()
                    ))
                }
            }
        }
        let s = &self.game.0;
        let life = s.players[1].life;
        let trade = s.players[0].graveyard.contains(&id)
            && defender.is_some_and(|d| s.players[1].graveyard.contains(&d));
        self.check(
            attack_turn == 4
                && blocked == block
                && if block {
                    trade && life == 20
                } else {
                    life == 20 - power
                },
            &format!("attack={attack_turn} life={life} trade={trade}"),
        )
    }
    fn arc(mut self, bounce: bool, large: bool) -> Check {
        let id = self.put(A, Zone::Hand, ARC);
        let creature = self.put(
            B,
            Zone::Battlefield,
            if large { "Hill Giant" } else { SCOUT },
        );
        let answer = self.put(B, Zone::Hand, "Unsummon");
        self.cast(id)?;
        self.target(TargetRef::Object(creature))?;
        self.pass()?;
        if bounce {
            self.cast(answer)?;
            self.target(TargetRef::Object(creature))?;
            if self.game.0.stack.len() != 2 {
                return Err("response stack depth".into());
            }
            self.pass()?;
            self.pass()?;
            if self.game.0.stack.len() != 1 || !self.game.0.players[1].hand.contains(&creature) {
                return Err("bounce did not resolve first".into());
            }
        }
        self.resolve()?;
        let s = &self.game.0;
        let marked = s.objects[&creature].damage_marked(Outside);
        let ok = if bounce {
            s.players[1].hand.contains(&creature) && marked == 0
        } else if large {
            s.battlefield.contains(&creature) && marked == 2
        } else {
            s.players[1].graveyard.contains(&creature)
        };
        self.check(
            ok && s.players[0].graveyard.contains(&id) && s.stack.is_empty(),
            &format!("marked={marked}"),
        )
    }
    fn shock(mut self, counter: bool, uu: bool) -> Check {
        self.game.0.players[1].life = 2;
        let id = self.put(A, Zone::Hand, "Shock");
        let negate = self.put(B, Zone::Hand, "Negate");
        let hard = self.put(B, Zone::Hand, "Counterspell");
        self.cast(id)?;
        self.target(TargetRef::Player(B))?;
        if self.game.actor() != A || self.game.0.stack.len() != 1 {
            return Err("priority not retained".into());
        }
        self.pass()?;
        let has = |x| {
            self.find(|a| matches!(a,Action::CastSpell{object_id,..} if *object_id==x))
                .is_some()
        };
        if has(hard) != uu || !has(negate) {
            return Err(format!("UU={uu} {:?}", self.game.options()));
        }
        if counter {
            self.cast(if uu { hard } else { negate })?;
            self.target(TargetRef::Object(id))?;
            self.pass()?;
        }
        self.pass()?;
        let s = &self.game.0;
        let ok = if counter {
            s.players[1].life == 2
                && self.game.actor() == A
                && s.players[0].graveyard.contains(&id)
                && s.players[1]
                    .graveyard
                    .contains(if uu { &hard } else { &negate })
        } else {
            s.players[1].life == 0
                && matches!(s.waiting_for, WaitingFor::GameOver { winner: Some(A) })
        };
        self.check(ok && s.stack.is_empty(), "Shock")
    }
    fn broker(mut self, empty: bool) -> Check {
        let broker = self.put(A, Zone::Hand, BROKER);
        let spare = (!empty).then(|| self.put(A, Zone::Hand, "Mountain"));
        let new = self.put(A, Zone::Library, "Hill Giant");
        self.cast(broker)?;
        self.resolve()?;
        let before = self.game.view();
        let menu = self.game.options();
        let mut branches = vec![];
        for accept in [false, true] {
            let mut b = self.clone();
            if matches!(
                b.game.0.waiting_for,
                WaitingFor::OptionalEffectChoice { .. }
            ) {
                b.step(|a| matches!(a,Action::DecideOptionalEffect{accept:x} if *x==accept))?;
            }
            if !matches!(b.game.0.waiting_for, WaitingFor::Priority { .. }) {
                b.step(|a|matches!(a,Action::SelectCards{cards} if if accept{cards.iter().copied().eq(spare)}else{cards.is_empty()}))?;
            }
            b.resolve()?;
            let p = &b.game.0.players[0];
            let paid = accept && !empty;
            let ok = p.hand.contains(&new) == paid
                && p.library.contains(&new) != paid
                && spare.is_none_or(|x| {
                    p.graveyard.contains(&x) == paid && p.hand.contains(&x) != paid
                })
                && !b.game.observation(1).contains("Hill Giant")
                && b.game.0.battlefield.contains(&broker)
                && matches!(b.game.0.waiting_for, WaitingFor::Priority { .. });
            branches.push(b.check(ok, &format!("accept={accept}"))?);
        }
        self.check(
            self.game.view() == before && self.game.options() == menu,
            &format!("branches={branches:?}"),
        )
    }
}
pub fn fixtures() -> String {
    let mut rows = vec![];
    let mut run = |key: &str, result: Check| {
        rows.push(match result {
            Ok(v) => format!("{key}=PASS {v}"),
            Err(v) => format!("{key}=FAIL {v}"),
        });
    };
    let negative = cards::load(true, false, true);
    run(
        "NEG",
        if let Err(e) = negative {
            Ok(e)
        } else {
            Err("Cloudweave accepted".into())
        },
    );
    let db = cards::load(true, false, false);
    let Ok(db) = db else {
        return format!("custom=FAIL {:?}", db.err());
    };
    for pool in ["R", "UU", "RU", "RR"] {
        run(
            &format!("scout.{pool}"),
            Trial::setup(&db, [pool, ""]).payment(matches!(pool, "RU" | "RR")),
        );
    }
    let combat = |db: &Arc<_>, power, block| Trial::setup(db, ["RR", ""]).combat(power, block);
    let old = combat(&db, 2, false);
    run("scout.v1", old.clone());
    run("scout.block", combat(&db, 2, true));
    run(
        "scout.v2",
        cards::load(true, true, false).and_then(|d| combat(&d, 3, false)),
    );
    let restored = cards::load(true, false, false).and_then(|d| combat(&d, 2, false));
    run(
        "scout.restored",
        if restored == old {
            restored
        } else {
            Err("trace mismatch".into())
        },
    );
    for (label, bounce, large) in [
        ("kill", false, false),
        ("bounce", true, false),
        ("marked", false, true),
    ] {
        run(
            &format!("arc.{label}"),
            Trial::setup(&db, ["R", "U"]).arc(bounce, large),
        );
    }
    run("broker.choice", Trial::setup(&db, ["RR", ""]).broker(false));
    run("broker.empty", Trial::setup(&db, ["RR", ""]).broker(true));
    run(
        "shock.lethal",
        Trial::setup(&db, ["R", "UW"]).shock(false, false),
    );
    run(
        "shock.negate",
        Trial::setup(&db, ["R", "UW"]).shock(true, false),
    );
    run(
        "shock.hard",
        Trial::setup(&db, ["R", "UU"]).shock(true, true),
    );
    run("opening", opening(&db));
    run("hidden", hidden(&db));
    run("restrictions", restrictions(&db));
    run("mana.deckout", mana_and_terminal(&db));
    run("sweeper", cards::tactics(false).and_then(|db| sweeper(&db)));
    run("tax", cards::tactics(true).and_then(|db| tax(&db)));
    rows.join("\n")
}

impl Trial {
    fn offers(&self, id: ObjectId) -> bool {
        self.find(|a| matches!(a,Action::CastSpell{object_id,..} if *object_id==id))
            .is_some()
    }
    fn to(&mut self, stop: impl Fn(&GameState) -> bool) -> Result<(), String> {
        for _ in 0..100 {
            let s = &self.game.0;
            if stop(s) {
                return Ok(());
            }
            match s.waiting_for {
                WaitingFor::Priority { .. } => self.pass()?,
                WaitingFor::DeclareAttackers { .. } => self.step(
                    |a| matches!(a,Action::DeclareAttackers{attacks,..} if attacks.is_empty()),
                )?,
                WaitingFor::DeclareBlockers { .. } => self.step(
                    |a| matches!(a,Action::DeclareBlockers{assignments} if assignments.is_empty()),
                )?,
                _ => {
                    return Err(format!(
                        "unhandled decision {} {:?}",
                        self.game.view(),
                        self.game.options()
                    ))
                }
            }
        }
        Err("position unreachable in 100 steps".into())
    }
    fn tapped(&mut self, id: ObjectId) {
        self.game.0.objects.get_mut(&id).unwrap().tapped = true;
    }
}
fn opening(db: &Arc<CardDatabase>) -> Check {
    let mut t = Trial {
        db: db.clone(),
        game: Game::new(1),
        trace: vec![],
    };
    if !t
        .game
        .0
        .players
        .iter()
        .all(|p| p.life == 20 && p.hand.len() == 7 && p.library.len() == 53)
    {
        return Err("initial deal".into());
    }
    t.step(|a| {
        matches!(
            a,
            Action::MulliganDecision {
                choice: MulliganChoice::Mulligan
            }
        )
    })?;
    for _ in 0..3 {
        t.step(|a| {
            matches!(
                a,
                Action::MulliganDecision {
                    choice: MulliganChoice::Keep
                } | Action::SelectCards { .. }
            )
        })?;
    }
    let p = &t.game.0.players;
    let opening = t.check(p[0].hand.len() == 6 && p[1].hand.len() == 7, "mulligan")?;
    let mut t = Trial::setup(db, ["", ""]);
    let first = t.put(A, Zone::Hand, "Mountain");
    let second = t.put(A, Zone::Hand, "Mountain");
    t.step(|a| matches!(a,Action::PlayLand{object_id,..} if *object_id==first))?;
    let before = t.game.view();
    let card_id = t.game.0.objects[&second].card_id;
    let rejected = apply(
        &mut t.game.0,
        A,
        Action::PlayLand {
            object_id: second,
            card_id,
        },
    )
    .is_err();
    t.check(
        rejected
            && t.game.view() == before
            && t.find(|a| matches!(a, Action::PlayLand { .. })).is_none(),
        &opening,
    )
}
fn hidden(db: &Arc<CardDatabase>) -> Check {
    let mut t = Trial::setup(db, ["R", "UW"]);
    t.put(A, Zone::Hand, "Shock");
    t.put(A, Zone::Library, "Mountain");
    t.put(A, Zone::Library, "Lava Spike");
    t.put(B, Zone::Hand, "Negate");
    t.put(B, Zone::Library, "Island");
    t.put(B, Zone::Library, "Revitalize");
    let g = &t.game;
    let other = (97..160)
        .filter_map(|s| g.world(s))
        .find(|w| {
            w.0.players[1].hand != g.0.players[1].hand
                && (0..2).all(|i| w.0.players[i].library != g.0.players[i].library)
        })
        .ok_or("no alternative hand and draw orders")?;
    let plan = |g: &Game| common::player::propose(g, 7, &g.view(), &g.options(), 1);
    let private =
        |g: &Game| [0, 1].map(|i| (g.0.players[i].hand.clone(), g.0.players[i].library.clone()));
    let w = g.world(73).ok_or("no sample")?;
    let u = other.world(73).ok_or("no alternate sample")?;
    let p = plan(g);
    t.check(
        g.view() == other.view()
            && g.options() == other.options()
            && private(&w) == private(&u)
            && !p.tested.is_empty()
            && p == plan(&other),
        &format!("both draws and their hand changed; search={p:?}"),
    )
}

fn restrictions(db: &Arc<CardDatabase>) -> Check {
    let mut t = Trial::setup(db, ["R", "UU"]);
    let lava = t.put(A, Zone::Hand, "Lava Spike");
    let arc = t.put(A, Zone::Hand, ARC);
    let goblin = t.put(A, Zone::Hand, "Raging Goblin");
    let neg = t.put(B, Zone::Hand, "Negate");
    let counter = t.put(B, Zone::Hand, "Counterspell");
    let flyer = t.put(B, Zone::Battlefield, "Air Elemental");
    for (id, target) in [
        (lava, TargetRef::Object(flyer)),
        (arc, TargetRef::Player(B)),
    ] {
        let mut u = t.clone();
        u.cast(id)?;
        let before = u.game.view();
        if u.target(target.clone()).is_ok()
            || apply(
                &mut u.game.0,
                A,
                Action::ChooseTarget {
                    target: Some(target),
                },
            )
            .is_ok()
            || u.game.view() != before
        {
            return Err("illegal target accepted or state changed".into());
        }
    }
    t.cast(goblin)?;
    t.pass()?;
    if t.offers(neg) || !t.offers(counter) {
        return Err(format!(
            "incorrect creature counter menu {:?}",
            t.game.options()
        ));
    }
    t.pass()?;
    t.to(|s| matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. }))?;
    t.step(|a|matches!(a,Action::DeclareAttackers{attacks,..} if attacks.iter().any(|(id,_)|*id==goblin)))?;
    let mut u = Trial::setup(db, ["", ""]);
    u.put(A, Zone::Battlefield, "Air Elemental");
    u.put(B, Zone::Battlefield, SCOUT);
    u.to(|s| matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. }))?;
    u.step(|a| matches!(a,Action::DeclareAttackers{attacks,..} if attacks.len()==1))?;
    u.to(|s| {
        matches!(s.waiting_for, WaitingFor::DeclareBlockers { .. })
            || s.phase == Phase::CombatDamage
    })?;
    let legal = u
        .find(|a| matches!(a,Action::DeclareBlockers{assignments} if !assignments.is_empty()))
        .is_none();
    t.check(legal, "target restrictions, haste and flying")
}

fn mana_and_terminal(db: &Arc<CardDatabase>) -> Check {
    for pool in ["UUWW", "UUUW"] {
        let mut t = Trial::setup(db, [pool, ""]);
        let day = t.put(A, Zone::Hand, "Day of Judgment");
        let lion = t.put(B, Zone::Battlefield, "Silvercoat Lion");
        if t.offers(day) != (pool == "UUWW") {
            return Err(format!("Day with {pool}"));
        }
        if t.offers(day) {
            t.cast(day)?;
            t.resolve()?;
            t.check(t.game.0.players[1].graveyard.contains(&lion), "sweep")?;
        }
    }
    let mut t = Trial::setup(db, ["", ""]);
    t.put(A, Zone::Library, "Mountain");
    t.put(B, Zone::Library, "Island");
    t.to(|s| s.turn_number == 3 && s.phase == Phase::PreCombatMain)?;
    t.check(
        t.game.0.players[1].hand.len() == 1 && t.game.0.players[1].library.is_empty(),
        "last draw",
    )?;
    t.to(|s| matches!(s.waiting_for, WaitingFor::GameOver { .. }))?;
    t.check(
        t.game.end().as_deref() == Some("win0")
            && t.game.0.players[1].drew_from_empty_library
            && t.game.0.turn_number == 5,
        "Day needs WW, last draw ok then deckout",
    )
}

fn sweeper(db: &Arc<CardDatabase>) -> Check {
    let mut t = Trial::setup(db, ["GWR", "UUWW"]);
    t.game.0.phase = Phase::PostCombatMain;
    t.game.0.players[1].life = 4;
    for _ in 0..2 {
        let id = t.put(A, Zone::Battlefield, SCOUT);
        t.tapped(id);
    }
    let protect = t.put(A, Zone::Hand, "Make a Stand");
    let develop = t.put(A, Zone::Hand, "Centaur Courser");
    let verdict = t.put(B, Zone::Hand, "Supreme Verdict");
    t.put(A, Zone::Library, "Mountain");
    t.put(B, Zone::Library, "Island");
    let mut report = vec![];
    for (deploy, answer, wipe) in [
        (false, true, true),
        (false, false, true),
        (true, false, true),
        (true, false, false),
        (false, false, false),
    ] {
        let mut b = t.clone();
        if deploy {
            b.cast(develop)?;
            b.resolve()?;
        }
        b.to(|s| s.turn_number == 3 && s.phase == Phase::PreCombatMain)?;
        if wipe {
            b.cast(verdict)?;
            b.pass()?;
            if b.offers(protect) == deploy {
                return Err(format!(
                    "reservation deploy={deploy} {:?}",
                    b.game.options()
                ));
            }
            if answer {
                b.cast(protect)?;
                b.pass()?;
                b.pass()?;
                b.check(b.game.0.stack.len() == 1, "Verdict remains on stack")?;
            }
            b.resolve()?;
        }
        let s = &b.game.0;
        let alive = s
            .battlefield
            .iter()
            .filter(|id| s.objects[id].power(Outside).is_some())
            .count();
        let expected = if wipe && !answer {
            0
        } else {
            2 + usize::from(deploy)
        };
        b.check(
            alive == expected,
            &format!("survivors={alive} expected={expected}"),
        )?;
        if alive > 0 {
            b.to(|s| {
                s.turn_number == 4 && matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. })
            })?;
            b.step(|a| matches!(a,Action::DeclareAttackers{attacks,..} if attacks.len()==alive))?;
            b.to(|s| matches!(s.waiting_for, WaitingFor::GameOver { .. }))?;
            b.check(
                b.game.end().as_deref() == Some("win0")
                    && b.game.0.phase == Phase::CombatDamage
                    && b.game.0.turn_number == 4,
                "next combat lethal",
            )?;
        }
        report.push(format!(
            "deploy={deploy},protect={answer},wipe={wipe},survived={alive}"
        ));
    }
    Ok(report.join(" / "))
}

// One root per real counter location. The scripted fixture evaluates both
// actions in every world, never conditions a root choice on the unseen slot.
fn tax(db: &Arc<CardDatabase>) -> Check {
    let mut reports = vec![];
    for (tapped, fourth, expected) in [
        (false, true, [4, 5]),
        (true, true, [5, 5]),
        (false, false, [4, 3]),
    ] {
        let mut observed = None;
        let mut wins = [0, 0];
        for slot in 0..5 {
            let mut root = Trial::setup(db, ["RR", "UU"]);
            root.game.0.players[0].life = 3;
            // Exercise all land-play bookkeeping, including the active player limit.
            root.put(A, Zone::Hand, "Mountain");
            root.step(|a| matches!(a, Action::PlayLand { .. }))?;
            root.game.0.players[1].life = 4;
            if tapped {
                for id in root.game.0.battlefield.clone() {
                    if root.game.0.objects[&id].controller == B {
                        root.tapped(id);
                    }
                }
            }
            let threat = root.put(B, Zone::Battlefield, "Centaur Courser");
            root.tapped(threat);
            root.put(A, Zone::Library, "Hill Giant");
            let kill = root.put(A, Zone::Hand, "Pillar");
            let remove = root.put(A, Zone::Hand, "Defend");
            if fourth {
                root.put(A, Zone::Hand, "Mountain");
            }
            let counter = root.put(B, Zone::Hand, "Toll");
            for _ in 0..4 {
                root.put(B, Zone::Library, "Island");
            }
            if slot > 0 {
                let s = &mut root.game.0;
                let p = &mut s.players[1];
                let land = p.library[slot - 1];
                p.hand.set(0, land);
                p.library.set(slot - 1, counter);
                s.objects.get_mut(&land).unwrap().zone = Zone::Hand;
                s.objects.get_mut(&counter).unwrap().zone = Zone::Library;
            }
            let g = &root.game;
            let view = g.view();
            let menu = g.options();
            let p = common::player::propose(g, 5, &view, &menu, 1);
            let record = (view, menu, format!("{p:?}"));
            if p.tested.is_empty() || observed.as_ref().is_some_and(|first| first != &record) {
                return Err(format!("tax hidden invariance slot={slot} {record:?}"));
            }
            observed = Some(record);
            if root
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .is_some()
            {
                return Err("second land offered".into());
            }
            for hold in [false, true] {
                let mut t = root.clone();
                if hold {
                    t.to(|s| {
                        s.turn_number == 3
                            && matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. })
                    })?;
                    t.step(
                        |a| matches!(a,Action::DeclareAttackers{attacks,..} if attacks.len()==1),
                    )?;
                    t.pass()?;
                    t.cast(remove)?;
                    t.target(TargetRef::Object(threat))?;
                    t.pass()?;
                    if t.offers(counter) {
                        return Err("tax offered on one-mana defense".into());
                    }
                    t.pass()?;
                    t.check(
                        t.game.0.players[1].graveyard.contains(&threat),
                        "attacker removed",
                    )?;
                    t.to(|s| s.turn_number == 4 && s.phase == Phase::PreCombatMain)?;
                    if fourth {
                        t.step(|a| matches!(a, Action::PlayLand { .. }))?;
                    }
                }
                t.cast(kill)?;
                t.target(TargetRef::Player(B))?;
                t.pass()?;
                let responds = t.offers(counter);
                if responds
                    != if hold {
                        slot <= 1
                    } else {
                        !tapped && slot == 0
                    }
                {
                    return Err(format!(
                        "tax slot={slot} hold={hold} tapped={tapped} actual={responds} {:?}",
                        t.game.options()
                    ));
                }
                if responds {
                    t.cast(counter)?;
                    t.target(TargetRef::Object(kill))?;
                    t.pass()?;
                    t.pass()?;
                    if matches!(t.game.0.waiting_for, WaitingFor::UnlessPayment { .. }) {
                        t.step(|a| matches!(a,Action::PayUnlessCost{pay} if *pay==(hold&&fourth)))?;
                    }
                    if hold && fourth {
                        t.check(t.game.0.stack.len() == 1, "payment preserves Pillar")?;
                        t.resolve()?;
                    } else {
                        t.check(
                            t.game.0.stack.is_empty() && t.game.0.players[1].life == 4,
                            "tax counters Pillar",
                        )?;
                        if !hold {
                            t.to(|s| {
                                s.turn_number == 3
                                    && matches!(s.waiting_for, WaitingFor::DeclareAttackers { .. })
                            })?;
                            t.step(|a|matches!(a,Action::DeclareAttackers{attacks,..} if attacks.len()==1))?;
                            t.to(|s| matches!(s.waiting_for, WaitingFor::GameOver { .. }))?;
                            t.check(
                                t.game.end().as_deref() == Some("win1"),
                                "countered and lost to attack",
                            )?;
                        }
                    }
                } else {
                    t.pass()?;
                }
                wins[usize::from(hold)] += i32::from(t.game.end().as_deref() == Some("win0"));
            }
        }
        if wins != expected {
            return Err(format!(
                "tapped={tapped} fourth={fourth} wins={wins:?} expected={expected:?}"
            ));
        }
        reports.push(format!("tapped={tapped} fourth={fourth} wins={wins:?}"));
    }
    Ok(reports.join(" / "))
}
