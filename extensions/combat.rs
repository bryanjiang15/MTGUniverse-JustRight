//! M0-X1 real-engine probes. Zones are seeded directly. No custom AI or legality shortcuts.
#[cfg(sa)]
fn combat(name: &str, kind: &str, touch: bool, shield: bool) -> (bool, u32, u32) {
    use mtg_engine::{
        card::CounterKind, Action, CardDb, Decision, Game, PlayerId, Step, Target, Zone,
    };
    let (a, b) = (PlayerId(0), PlayerId(1));
    let mut db = CardDb::from_texts([]);
    let dt = if touch { "K:Deathtouch" } else { "" };
    let ind = if shield { "K:Indestructible" } else { "" };
    db.add_custom_card(&format!(
        "Name:{name}\nManaCost:1 B\nTypes:Creature Insect\nPT:1/1\nK:{kind}\n{dt}"
    ));
    db.add_custom_card(&format!(
        "Name:Training Wall\nManaCost:3\nTypes:Creature Wall\nPT:3/3\n{ind}"
    ));
    let mut g = Game::new(2, 42);
    let x = g.create_card(a, db.get(name).unwrap(), Zone::Battlefield);
    let y = g.create_card(b, db.get("Training Wall").unwrap(), Zone::Battlefield);
    g.start_at(2, a, Step::BeginCombat);
    for _ in 0..20 {
        let (p, action) = match g.pending() {
            Decision::DeclareAttackers { .. } => (
                a,
                Action::DeclareAttackers {
                    attackers: vec![(x, Target::Player(b))],
                },
            ),
            Decision::DeclareBlockers { .. } => (
                b,
                Action::DeclareBlockers {
                    blocks: vec![(y, x)],
                },
            ),
            Decision::Priority { player } => (player, Action::Pass),
            other => panic!("unexpected prompt {other:?}"),
        };
        g.submit(p, action).unwrap();
        if g.step == Step::CombatDamage {
            assert_eq!(g.player(a).graveyard.len(), 1);
            assert_eq!(g.player(b).life, 20);
            if !g.player(b).graveyard.is_empty() {
                return (true, 0, 0);
            }
            let o = g.obj(y);
            assert_eq!(o.zone, Zone::Battlefield);
            return (
                false,
                o.counters.get(&CounterKind::M1M1).copied().unwrap_or(0) as u32,
                o.damage as u32,
            );
        }
    }
    panic!("combat cap")
}

#[cfg(phase)]
fn combat(name: &str, kind: &str, touch: bool, shield: bool) -> (bool, u32, u32) {
    use engine::{
        game::{
            combat::AttackTarget,
            scenario::{GameScenario, P0, P1},
        },
        types::{counter::CounterType, keywords::Keyword, phase::Phase, zones::Zone},
    };
    let mut g = GameScenario::new();
    g.at_phase(Phase::PreCombatMain);
    let text = if touch {
        format!("{kind}, deathtouch")
    } else {
        kind.to_owned()
    };
    let x = g
        .add_creature_from_oracle(P0, name, 1, 1, &text)
        .with_subtypes(vec!["Insect"])
        .id();
    let mut wall = g.add_creature(P1, "Training Wall", 3, 3);
    if shield {
        wall.with_keyword(Keyword::Indestructible);
    }
    let y = wall.id();
    let mut game = g.build();
    for seat in [P0, P1] {
        game.state_mut().priority_passing_modes.insert(
            seat, engine::types::game_state::PriorityPassingMode::FullControl);
    }
    game.advance_to_combat();
    game.declare_attackers(&[(x, AttackTarget::Player(P1))])
        .unwrap();
    for _ in 0..8 {
        if !matches!(game.state().waiting_for, engine::types::game_state::WaitingFor::Priority { .. }) {
            break;
        }
        game.pass_holding_team().unwrap();
    }
    game.declare_blockers(&[(y, x)]).unwrap();
    let result = game.combat_damage();
    result.assert_zone_count(P0, Zone::Graveyard, 1);
    result.assert_life_delta(P1, 0);
    if result.zone_count(P1, Zone::Graveyard) == 1 {
        return (true, 0, 0);
    }
    result.assert_zone(&[y], Zone::Battlefield);
    (
        false,
        result.counters(y, CounterType::Minus1Minus1),
        result.damage_marked(y),
    )
}

fn main() {
    let mut failures = 0;
    for (name, kind) in [("Ash Needle", "Wither"), ("Blight Needle", "Infect")] {
        for (touch, shield) in [(true, false), (false, false), (true, true)] {
            let (dead, counters, marked) = combat(name, kind, touch, shield);
            let ok = dead == (touch && !shield) && (dead || (counters, marked) == (1, 0));
            let state = if dead {
                "graveyard".to_owned()
            } else {
                format!("battlefield counters={counters} marked={marked}")
            };
            println!(
                "{} {name} {kind} touch={touch} indestructible={shield} blocker={state}",
                if ok { "PASS" } else { "FAIL" }
            );
            failures += usize::from(!ok);
        }
    }
    if failures != 0 {
        std::process::exit(1);
    }
}
