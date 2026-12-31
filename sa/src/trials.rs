//! Each script selects an adapter option, submits its engine action and checks
//! actual state/events. A missing prompt or unexpected result is a failed probe.
use super::*;
use mtg_engine::{Event, ObjectId, Step};
type Report = Result<String, String>;
macro_rules! check {
    ($test:expr) => {
        if !($test) {
            return Err(stringify!($test).to_owned());
        }
    };
}

#[derive(Clone)]
struct Trial {
    game: Game,
    replay: Option<Box<Game>>,
    events: Vec<Event>,
    log: Vec<String>,
}
impl Trial {
    fn setup(db: &mut CardDb, cards: &[(PlayerId, Zone, &str)]) -> Result<Self, String> {
        let mut g = State::new(2, 1);
        for &(p, z, name) in cards {
            g.create_card(p, db.get(name)?, z);
        }
        g.start_at(3, RED, Step::Main1);
        Ok(Self {
            game: Game(g),
            replay: None,
            events: vec![],
            log: vec![],
        })
    }
    fn g(&self) -> &State {
        &self.game.0
    }
    fn choose(&mut self, want: impl Fn(&Action) -> bool) -> Result<(), String> {
        let actions = self.game.actions();
        let index = actions.iter().position(want).ok_or_else(|| {
            format!(
                "missing choice at {:?}, offered {:?}",
                self.g().pending(),
                self.game.options()
            )
        })?;
        let action = actions[index].clone();
        let player = self.g().pending().player().ok_or("ended")?;
        let label = self.game.choice(&action).label;
        // An independent copy replays only the accepted option index through
        // the public adapter path. The driver also retains raw events.
        let replay = self
            .replay
            .get_or_insert_with(|| Box::new(self.game.clone()));
        self.events.extend(
            self.game
                .0
                .submit(player, action)
                .map_err(|e| e.to_string())?,
        );
        replay.apply(index)?;
        check!(
            replay.view() == self.game.view()
                && replay.options() == self.game.options()
                && replay.end() == self.game.end()
        );
        self.log.push(format!("{}:{index}:{label}", player.0));
        Ok(())
    }
    fn cast(&mut self, name: &str, t: Option<Target>) -> Result<(), String> {
        let card = self.hand(name)?;
        self.choose(|a| match a {
            Action::Cast { card: c, choices } => {
                *c == card && choices.targets.iter().flatten().copied().eq(t)
            }
            _ => false,
        })
    }
    fn hand(&self, name: &str) -> Result<ObjectId, String> {
        let p = self.g().pending().player().ok_or("ended")?;
        self.g()
            .player(p)
            .hand
            .iter()
            .copied()
            .find(|&c| self.g().obj(c).def.name == name)
            .ok_or(format!("{name} absent from seat {}", p.0))
    }
    fn pass(&mut self) -> Result<(), String> {
        self.choose(|a| *a == Action::Pass)
    }
    fn resolve(&mut self) -> Result<(), String> {
        self.pass()?;
        self.pass()
    }
    fn to(&mut self, stop: impl Fn(&State) -> bool) -> Result<(), String> {
        for _ in 0..80 {
            if stop(self.g()) {
                return Ok(());
            }
            self.choose(|a| match a {
                Action::Pass => true,
                Action::DeclareAttackers { attackers } => attackers.is_empty(),
                Action::DeclareBlockers { blocks } => blocks.is_empty(),
                _ => false,
            })?;
        }
        Err("80-decision fixture cap".into())
    }
    fn trace(&self) -> String {
        self.log.join(" / ")
    }
}

use Zone::{Battlefield as B, Hand as H, Library as L};
const M: (PlayerId, Zone, &str) = (RED, B, "Mountain");
const I: (PlayerId, Zone, &str) = (UW, B, "Island");
const P: (PlayerId, Zone, &str) = (UW, B, "Plains");
fn scout(revised: bool) -> Report {
    let mut db = database(revised);
    let mut low = Trial::setup(&mut db, &[M, (RED, H, "Cinder Scout")])?;
    let before = low.game.view();
    let id = low.hand("Cinder Scout")?;
    check!(!low
        .game
        .actions()
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    check!(low.game.0.submit(RED, Action::cast(id, vec![])).is_err() && low.game.view() == before);
    let mut t = Trial::setup(
        &mut db,
        &[
            M,
            M,
            (RED, H, "Cinder Scout"),
            (UW, B, "Cinder Scout"),
            (RED, L, "Mountain"),
            (UW, L, "Island"),
        ],
    )?;
    t.cast("Cinder Scout", None)?;
    check!(t.g().stack.len() == 1 && t.g().priority == Some(RED));
    t.resolve()?;
    check!(t.g().stack.is_empty() && t.g().permanents_of(RED).len() == 3);
    let creature = t.g().permanents_of(RED)[2];
    let power = if revised { 3 } else { 2 };
    check!(
        t.g().card_view(creature).power == Some(power)
            && t.g().card_view(creature).toughness == Some(2)
    );
    check!(!t.g().attack_candidates().contains(&creature));
    t.to(|g| g.turn == 5 && matches!(g.pending(), Decision::DeclareAttackers { .. }))?;
    t.choose(|a| matches!(a,Action::DeclareAttackers{attackers} if !attackers.is_empty()))?;
    t.to(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }))?;
    let mut block = t.clone();
    block.choose(|a| matches!(a,Action::DeclareBlockers{blocks} if !blocks.is_empty()))?;
    block.to(|g| g.step == Step::CombatDamage)?;
    check!(
        block.g().player(UW).life == 20
            && block.g().player(UW).graveyard.len() == 1
            && block.g().player(RED).graveyard.len() == 1
    );
    t.to(|g| g.step == Step::CombatDamage)?;
    check!(t.g().player(UW).life == 20 - power);
    Ok(format!(
        "power={power} blocked=both-dead open={} {}",
        t.g().player(UW).life,
        t.trace()
    ))
}

fn damage(name: &str) -> Report {
    let target = if name == "Shock" {
        "Silvercoat Lion"
    } else {
        "Cinder Scout"
    };
    let mut t = Trial::setup(
        &mut database(false),
        &[M, (RED, H, name), I, (UW, B, target), (UW, H, "Unsummon")],
    )?;
    let c = t.g().permanents_of(UW)[1];
    t.cast(name, Some(Target::Object(c)))?;
    check!(t.g().priority == Some(RED) && t.g().stack.len() == 1);
    t.pass()?;
    check!(t.g().priority == Some(UW) && t.g().stack.len() == 1);
    let mut no_reply = t.clone();
    no_reply.pass()?;
    check!(
        no_reply.g().player(UW).graveyard.len() == 1
            && no_reply
                .events
                .iter()
                .filter(
                    |e| matches!(e,Event::Damage{target:Target::Object(id),amount:2,..} if *id==c)
                )
                .count()
                == 1
    );
    t.cast("Unsummon", Some(Target::Object(c)))?;
    check!(t.g().stack.len() == 2);
    t.resolve()?;
    check!(t.g().stack.len() == 1 && t.g().player(UW).hand.len() == 1);
    t.resolve()?;
    check!(
        t.g().stack.is_empty()
            && t.events.iter().any(|e| matches!(e, Event::Fizzled { .. }))
            && !t.events.iter().any(|e| matches!(e, Event::Damage { .. }))
    );
    Ok(format!("damage=2 response=0 {}", t.trace()))
}

fn broker(empty: bool) -> Report {
    let mut cards = vec![M, M, (RED, H, "Cinder Broker"), (RED, L, "Hill Giant")];
    if !empty {
        cards.push((RED, H, "Mountain"));
    }
    let mut t = Trial::setup(&mut database(false), &cards)?;
    t.cast("Cinder Broker", None)?;
    t.resolve()?;
    check!(
        t.g().stack.len() == 1
            && t.events
                .iter()
                .any(|e| matches!(e, Event::TriggerPut { .. }))
    );
    t.resolve()?;
    if empty {
        if matches!(t.g().pending(), Decision::PickOptions { .. }) {
            t.choose(|a| *a == Action::yes(true))?;
        }
        check!(
            t.g().player(RED).hand.is_empty()
                && t.g().player(RED).library.len() == 1
                && matches!(t.g().pending(), Decision::Priority { .. })
        );
        return Ok(t.trace());
    }
    let before = t.game.view();
    let mut yes = t.clone();
    let mut no = t.clone();
    yes.choose(|a| {
        *a == Action::yes(true) || matches!(a,Action::PickCards{cards} if !cards.is_empty())
    })?;
    if matches!(yes.g().pending(), Decision::PickCards { .. }) {
        yes.choose(|a| matches!(a,Action::PickCards{cards} if cards.len()==1))?;
    }
    check!(no.game.view() == before && t.game.view() == before);
    let accepted = yes.game.view();
    no.choose(|a| {
        *a == Action::yes(false) || matches!(a,Action::PickCards{cards} if cards.is_empty())
    })?;
    check!(accepted == yes.game.view() && before == t.game.view());
    check!(
        no.g().player(RED).library.len() == 1
            && no.g().player(RED).graveyard.is_empty()
            && no.g().player(RED).hand.len() == 1
    );
    check!(
        yes.g().player(RED).library.is_empty()
            && yes.g().player(RED).graveyard.len() == 1
            && yes.g().player(RED).hand.len() == 1
    );
    check!(
        yes.events
            .iter()
            .filter(|e| matches!(e, Event::Drew { player: RED, .. }))
            .count()
            == 1
    );
    check!(
        accepted.contains("Hill Giant")
            && !serde_json::to_string(&yes.g().view_for(UW))
                .unwrap()
                .contains("Hill Giant")
    );
    Ok(format!(
        "private=1 accept:{} decline:{}",
        yes.trace(),
        no.trace()
    ))
}

fn negative() -> Report {
    let mut db = database(false);
    db.add_custom_card("Name:Bad Scout\nManaCost:1 R\nTypes:Creature Goblin\nPT:2/2\nK:Cloudweave");
    match db.get("Bad Scout") {
        Err(e) => Ok(e),
        Ok(_) => Err("Cloudweave accepted".into()),
    }
}

pub fn fixtures() -> String {
    let tests: &[(&str, fn() -> Report)] = &[
        ("NEG", negative),
        ("reserve", reserve),
        ("tax", tax),
        ("hidden", hidden),
        ("restrictions", restrictions),
        ("opening", opening),
        ("mana-terminal", mana_and_terminal),
        ("sweeper", sweep),
        ("M0-01", || scout(false)),
        ("M0-01-revision", || {
            let a = scout(false)?;
            let b = scout(true)?;
            check!(a != b && a == scout(false)?);
            Ok(b)
        }),
        ("M0-02", || damage("Cinder Arc")),
        ("shock", || damage("Shock")),
        ("M0-03", || broker(false)),
        ("M0-03-empty", || broker(true)),
    ];
    tests
        .iter()
        .map(|(id, run)| {
            let trial = run();
            let value = match trial {
                Ok(trace) if run() == Ok(trace.clone()) => format!("PASS {trace}"),
                Ok(_) => "FAIL replay".into(),
                Err(reason) => format!("FAIL {reason}"),
            };
            format!("{id}={value}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[test]
fn scripts() {
    let results = fixtures();
    println!("{results}");
    assert!(!results.contains("=FAIL"));
}

fn mana_and_terminal() -> Report {
    let mut db = database(false);
    let mut traces = vec![];
    for (land, answer) in [(P, "Negate"), (I, "Counterspell")] {
        let mut t = Trial::setup(
            &mut db,
            &[
                M,
                I,
                land,
                (RED, H, "Shock"),
                (UW, H, "Negate"),
                (UW, H, "Counterspell"),
            ],
        )?;
        t.game.0.players[1].life = 2;
        t.cast("Shock", Some(Target::Player(UW)))?;
        t.pass()?;
        let mut lethal = t.clone();
        lethal.pass()?;
        check!(lethal.g().game_over == Some(vec![RED]) && lethal.game.actions().is_empty());
        for name in ["Negate", "Counterspell"] {
            let card = t.hand(name)?;
            let offered = t
                .game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Cast{card:c,..} if *c==card));
            check!(offered == (name == "Negate" || land == I));
        }
        let target = t.g().stack[0].source;
        t.cast(answer, Some(Target::Object(target)))?;
        t.resolve()?;
        check!(
            t.g().stack.is_empty()
                && t.g().player(UW).life == 2
                && t.events
                    .iter()
                    .any(|e| matches!(e, Event::Countered { .. }))
        );
        traces.push(t.trace());
    }
    for last in ["Plains", "Island"] {
        let mut t = Trial::setup(
            &mut db,
            &[
                (RED, B, "Island"),
                (RED, B, "Island"),
                (RED, B, "Plains"),
                (RED, B, last),
                (RED, H, "Day of Judgment"),
                (UW, B, "Silvercoat Lion"),
            ],
        )?;
        let offered = t
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Cast { .. }));
        check!(offered == (last == "Plains"));
        if offered {
            t.cast("Day of Judgment", None)?;
            t.resolve()?;
            check!(t.g().player(UW).graveyard.len() == 1);
            traces.push(t.trace());
        }
    }
    let mut deck_out = Trial::setup(&mut db, &[])?;
    deck_out.to(|g| g.game_over.is_some())?;
    check!(deck_out.g().game_over == Some(vec![RED]) && deck_out.g().player(UW).drew_from_empty);
    Ok(format!("lethal=red deckout=red {}", traces.join(" ; ")))
}

fn opening() -> Report {
    let mut t = Trial {
        game: Game::new(1),
        replay: None,
        events: vec![],
        log: vec![],
    };
    check!(t
        .g()
        .players
        .iter()
        .all(|p| p.hand.len() == 7 && p.library.len() == 53 && p.life == 20));
    t.choose(|a| matches!(a, Action::Mulligan { keep: false, .. }))?;
    t.choose(|a| matches!(a, Action::Mulligan { keep: true, .. }))?;
    t.choose(|a| matches!(a,Action::Mulligan{keep:true,bottom} if bottom.len()==1))?;
    check!(t.g().player(RED).hand.len() == 6 && t.g().player(UW).hand.len() == 7);
    let mut lands = Trial::setup(
        &mut database(false),
        &[(RED, H, "Mountain"), (RED, H, "Mountain")],
    )?;
    lands.choose(|a| matches!(a, Action::PlayLand { .. }))?;
    check!(!lands
        .game
        .actions()
        .iter()
        .any(|a| matches!(a, Action::PlayLand { .. })));
    let id = lands.hand("Mountain")?;
    let before = lands.game.view();
    check!(
        lands
            .game
            .0
            .submit(
                RED,
                Action::PlayLand {
                    card: id,
                    back: false
                }
            )
            .is_err()
            && before == lands.game.view()
    );
    Ok(format!(
        "{} ; {} second land rejected",
        t.trace(),
        lands.trace()
    ))
}

fn sweep() -> Report {
    let mut root = Trial::setup(
        &mut database(false),
        &[
            (RED, B, "Forest"),
            (RED, B, "Plains"),
            M,
            (RED, B, "Cinder Scout"),
            (RED, B, "Cinder Scout"),
            (RED, H, "Make a Stand"),
            (RED, H, "Centaur Courser"),
            (RED, L, "Mountain"),
            I,
            I,
            P,
            P,
            (UW, H, "Supreme Verdict"),
            (UW, L, "Island"),
        ],
    )?;
    root.game.0.players[1].life = 4;
    for c in root
        .g()
        .permanents_of(RED)
        .into_iter()
        .filter(|&c| root.g().is_creature(c))
        .collect::<Vec<_>>()
    {
        Arc::make_mut(&mut root.game.0.objects[c.index()]).tapped = true;
    }
    root.game.0.start_at(3, RED, Step::Main2);
    let mut traces = vec![];
    for (deploy, protect, verdict) in [
        (false, true, true),
        (false, false, true),
        (true, false, true),
        (true, false, false),
        (false, false, false),
    ] {
        let mut t = root.clone();
        if deploy {
            t.cast("Centaur Courser", None)?;
            t.resolve()?;
        }
        t.to(|g| g.turn == 4 && g.step == Step::Main1)?;
        if verdict {
            t.cast("Supreme Verdict", None)?;
            t.pass()?;
            let id = t.hand("Make a Stand")?;
            let offered = t
                .game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Cast{card,..} if *card==id));
            check!(offered != deploy);
            if protect {
                t.cast("Make a Stand", None)?;
                t.resolve()?;
                check!(t.g().stack.len() == 1);
            }
            t.resolve()?;
        }
        let survivors = t
            .g()
            .battlefield
            .iter()
            .filter(|&&c| t.g().is_creature(c))
            .count();
        if verdict && !protect {
            check!(survivors == 0);
        } else {
            check!(survivors == 2 + usize::from(deploy));
            t.to(|g| g.turn == 5 && matches!(g.pending(), Decision::DeclareAttackers { .. }))?;
            t.choose(
                |a| matches!(a,Action::DeclareAttackers{attackers} if attackers.len()==survivors),
            )?;
            t.to(|g| g.game_over.is_some())?;
            check!(
                t.g().game_over == Some(vec![RED])
                    && t.g().step == Step::CombatDamage
                    && t.g().turn == 5
            );
        }
        traces.push(format!(
            "deploy={deploy} protect={protect} verdict={verdict} survivors={survivors}"
        ));
    }
    Ok(traces.join(" ; "))
}

fn hidden() -> Report {
    use common::player::propose;
    let t = Trial::setup(
        &mut database(false),
        &[
            M,
            (RED, H, "Shock"),
            (RED, L, "Mountain"),
            (RED, L, "Lava Spike"),
            I,
            P,
            (UW, H, "Negate"),
            (UW, L, "Island"),
            (UW, L, "Revitalize"),
        ],
    )?;
    let g = &t.game;
    let other = g.world(97).ok_or("no sample")?;
    let order = |s: &State| {
        [RED, UW].map(|p| {
            let names = |ids: &[ObjectId]| {
                ids.iter()
                    .map(|&id| s.obj(id).def.name.clone())
                    .collect::<Vec<_>>()
            };
            (names(&s.player(p).hand), names(&s.player(p).library))
        })
    };
    // Exercise a changed hand and *both* changed draw orders, keeping the
    // original seat's observation, decision, policy and search seed fixed.
    let mut other = other;
    for i in 98..160 {
        let [a, b] = order(&other.0);
        let [x, y] = order(&g.0);
        if a.1 != x.1 && b.1 != y.1 && b.0 != y.0 {
            break;
        }
        other = g.world(i).ok_or("no sample")?;
    }
    let [a, b] = order(&other.0);
    let [x, y] = order(&g.0);
    check!(a.1 != x.1 && b.1 != y.1 && b.0 != y.0);
    check!(g.view() == other.view() && g.options() == other.options());
    let raw = g.0.determinized(RED, 73);
    let raw_changed = other.0.determinized(RED, 73);
    let raw_invariant = order(&raw) == order(&raw_changed);
    let w = g.world(73).ok_or("no sample")?;
    let alternate = other.world(73).ok_or("no sample")?;
    check!(order(&w.0) == order(&alternate.0) && w.0.rng == alternate.0.rng);
    let plan = |game: &Game| propose(game, 7, &game.view(), &game.options(), 1);
    let p = plan(g);
    check!(!p.tested.is_empty() && p == plan(&other));
    Ok(format!(
        "upstream-invariant={raw_invariant} wrapper-invariant=true tested={:?}",
        p.tested
    ))
}

fn restrictions() -> Report {
    let mut db = database(false);
    let mut t = Trial::setup(
        &mut db,
        &[
            M,
            (RED, H, "Lava Spike"),
            (RED, H, "Cinder Arc"),
            (RED, H, "Raging Goblin"),
            I,
            I,
            (UW, H, "Negate"),
            (UW, H, "Counterspell"),
            (UW, B, "Air Elemental"),
        ],
    )?;
    let before = t.game.view();
    let airborne = t.g().permanents_of(UW)[2];
    for (name, target) in [
        ("Lava Spike", Target::Object(airborne)),
        ("Cinder Arc", Target::Player(UW)),
    ] {
        let id = t.hand(name)?;
        check!(
            t.game
                .0
                .submit(RED, Action::cast(id, vec![target]))
                .is_err()
                && t.game.view() == before
        );
    }
    t.cast("Raging Goblin", None)?;
    t.pass()?;
    for (name, legal) in [("Negate", false), ("Counterspell", true)] {
        let card = t.hand(name)?;
        check!(
            t.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Cast{card:c,..} if *c==card))
                == legal
        );
    }
    t.pass()?;
    let goblin = t.g().permanents_of(RED)[1];
    check!(t.g().attack_candidates().contains(&goblin));
    let fly = Trial::setup(
        &mut db,
        &[(RED, B, "Air Elemental"), (UW, B, "Cinder Scout")],
    )?;
    check!(!fly
        .g()
        .can_block_when_attacking(fly.g().battlefield[1], fly.g().battlefield[0]));
    let mut wrong = Trial::setup(
        &mut db,
        &[
            (RED, B, "Island"),
            (RED, B, "Island"),
            (RED, H, "Cinder Scout"),
        ],
    )?;
    let id = wrong.hand("Cinder Scout")?;
    check!(wrong.game.0.submit(RED, Action::cast(id, vec![])).is_err());
    Ok(format!(
        "Arc/player Lava/creature Negate/creature UU/Scout denied; flying and haste checked {}",
        t.trace()
    ))
}

fn tax() -> Report {
    let mut db = database(false);
    for text in [
        "Name:Pillar\nManaCost:2 R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Player | NumDmg$ 4",
        "Name:Toll\nManaCost:1 U\nTypes:Instant\nA:SP$ Counter | TargetType$ Spell | ValidTgts$ Card.cmcGE3 | UnlessCost$ 1 | UnlessPayer$ TargetedController",
        "Name:Defend\nManaCost:R\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature.attacking",
    ] { db.add_custom_card(text); }
    let mut reports = vec![];
    for (tapped, fourth, expected) in [
        (false, true, [4, 5]),
        (true, true, [5, 5]),
        (false, false, [4, 3]),
    ] {
        let mut wins = [0, 0];
        let mut observed = None;
        for slot in 0..5 {
            // Create the same five physical cards and vary their locations.
            let mut cards = vec![
                M,
                M,
                M,
                (RED, H, "Pillar"),
                (RED, H, "Defend"),
                (RED, L, "Hill Giant"),
                I,
                I,
                (UW, B, "Centaur Courser"),
            ];
            if fourth {
                cards.push((RED, H, "Mountain"));
            }
            cards.push((UW, H, "Toll"));
            cards.extend([(UW, L, "Island"); 4]);
            let mut root = Trial::setup(&mut db, &cards)?;
            let g = &mut root.game.0;
            g.players[0].life = 3;
            g.players[0].lands_played = 1;
            g.players[1].life = 4;
            for c in g.permanents_of(UW) {
                let tap = tapped || g.is_creature(c);
                Arc::make_mut(&mut g.objects[c.index()]).tapped = tap;
            }
            if slot != 0 {
                let op = &mut g.players[1];
                std::mem::swap(&mut op.hand[0], &mut op.library[4 - slot]);
                Arc::make_mut(&mut g.objects[op.hand[0].index()]).zone = H;
                Arc::make_mut(&mut g.objects[op.library[4 - slot].index()]).zone = L;
            }
            let v = root.game.view();
            let choices = root.game.options();
            let result = common::player::propose(&root.game, 5, &v, &choices, 1);
            let entry = (v, choices, result);
            check!(!entry.2.tested.is_empty());
            if let Some(previous) = &observed {
                check!(previous == &entry);
            } else {
                observed = Some(entry);
            }
            check!(!root
                .game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::PlayLand { .. })));
            for hold in [false, true] {
                let mut t = root.clone();
                if hold {
                    t.to(|g| {
                        g.turn == 4 && matches!(g.pending(), Decision::DeclareAttackers { .. })
                    })?;
                    t.choose(
                        |a| matches!(a, Action::DeclareAttackers{attackers} if attackers.len()==1),
                    )?;
                    t.pass()?;
                    let threat = t.g().permanents_of(UW)[2];
                    t.cast("Defend", Some(Target::Object(threat)))?;
                    t.pass()?;
                    check!(!t
                        .game
                        .actions()
                        .iter()
                        .any(|a| matches!(a, Action::Cast { .. })));
                    t.pass()?;
                    check!(t.g().player(UW).graveyard.len() == 1);
                    t.to(|g| g.turn == 5 && g.step == Step::Main1)?;
                    if fourth {
                        t.choose(|a| matches!(a, Action::PlayLand { .. }))?;
                    }
                }
                t.cast("Pillar", Some(Target::Player(UW)))?;
                t.pass()?;
                let responds = t
                    .game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::Cast { .. }));
                check!(
                    responds
                        == if hold {
                            slot <= 1
                        } else {
                            !tapped && slot == 0
                        }
                );
                if responds {
                    t.cast("Toll", Some(Target::Object(t.g().stack[0].source)))?;
                    t.resolve()?;
                    if matches!(t.g().pending(), Decision::PickOptions { .. }) {
                        t.choose(|a| *a == Action::yes(true))?;
                    }
                    if hold && fourth {
                        check!(
                            t.g().stack.len() == 1
                                && t.events
                                    .iter()
                                    .any(|e| matches!(e, Event::UnlessCostPaid { paid: true, .. }))
                        );
                        t.resolve()?;
                    } else {
                        check!(t.g().stack.is_empty() && t.g().player(UW).life == 4);
                        if !hold {
                            t.to(|g| {
                                g.turn == 4
                                    && matches!(g.pending(), Decision::DeclareAttackers { .. })
                            })?;
                            t.choose(|a|matches!(a, Action::DeclareAttackers{attackers} if attackers.len()==1))?;
                            t.to(|g| g.game_over.is_some())?;
                            check!(t.g().game_over == Some(vec![UW]));
                        }
                    }
                } else {
                    t.pass()?;
                }
                wins[usize::from(hold)] += usize::from(t.g().game_over == Some(vec![RED]));
            }
        }
        if wins != expected {
            return Err(format!("tapped={tapped} fourth={fourth} actual={wins:?}"));
        }
        reports.push(format!("tapped={tapped} fourth={fourth} wins={wins:?}"));
    }
    Ok(reports.join(" ; "))
}

// Explicit source reservations through staged mana actions, bypassing the
// automatic payer's tie-break. Do not infer a legal UU hold from source count.
fn reserve() -> Report {
    let mut traces = vec![];
    for last in [false, true] {
        let mut cards = vec![
            I,
            I,
            P,
            (UW, H, "Revitalize"),
            (UW, H, "Counterspell"),
            (UW, L, "Island"),
            M,
            (RED, H, "Shock"),
        ];
        if last {
            cards.push(P);
        }
        let mut t = Trial::setup(&mut database(false), &cards)?;
        t.pass()?;
        let white = t
            .g()
            .permanents_of(UW)
            .into_iter()
            .filter(|&c| t.g().obj(c).def.name == "Plains")
            .collect::<Vec<_>>();
        for land in white {
            t.choose(|a| matches!(a,Action::ActivateMana{source,..} if *source==land))?;
        }
        t.cast("Revitalize", None)?;
        t.resolve()?;
        check!(t.g().player(UW).life == 23 && t.g().player(UW).hand.len() == 2);
        t.cast("Shock", Some(Target::Player(UW)))?;
        t.pass()?;
        let offered = t
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Cast { .. }));
        check!(offered == last);
        if offered {
            t.cast("Counterspell", Some(Target::Object(t.g().stack[0].source)))?;
            t.resolve()?;
        } else {
            t.pass()?;
        }
        check!(t.g().player(UW).life == if last { 23 } else { 21 });
        traces.push(t.trace());
    }
    Ok(traces.join(" ; "))
}

#[cfg(test)]
#[test]
fn every_offer_on_real_lines() {
    let mut offers = 0;
    for seed in 1..=3 {
        let mut game = Game::new(seed);
        for id in 0..2048 {
            if game.end().is_some() {
                break;
            }
            let view = game.view();
            let options = game.options();
            assert!(!options.is_empty(), "{seed} {id} {view}");
            for (i, choice) in options.iter().enumerate() {
                let mut sibling = game.clone();
                if let Err(e) = sibling.apply(i) {
                    panic!("{seed} {id} {choice:?} {e}")
                }
                offers += 1;
            }
            assert_eq!(view, game.view());
            assert_eq!(options, game.options());
            let action = common::player::propose(&game, id, &view, &options, 0);
            game.apply(action.index).unwrap();
        }
        assert!(game.end().is_some(), "{seed} hit cap");
    }
    println!("checked {offers} offered actions");
}

#[test]
fn divination_loop_prompt_198() {
    let value: serde_json::Value = serde_json::from_str(&crate::execute("audit", 198, 1)).unwrap();
    assert_eq!(value["trace"][392][2], "PickNumber { n: 0 }");
    assert_eq!(value["status"], "complete");
    assert_eq!(value["replay"], true);
}
