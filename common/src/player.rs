// The policy has no engine handle. The callback returns only bounded,
// resampled consequences. Action indices are local to a single decision.
use super::{Choice, Engine};
pub struct Request<'a> {
    pub id: usize,
    pub seat: usize,
    pub view: &'a str,
    pub choices: &'a [Choice],
    pub budget: usize,
}
#[derive(Debug, PartialEq)]
pub struct Proposal {
    pub id: usize,
    pub index: usize,
    pub tested: Vec<(usize, i32, Option<String>)>,
    pub fallback: bool,
}
pub trait Player {
    fn decide(
        &self,
        r: Request,
        simulate: &mut dyn FnMut(usize) -> Option<(i32, Option<String>)>,
    ) -> Proposal;
}
pub struct Simple;
pub struct Search;
fn best(c: &[Choice]) -> usize {
    c.iter()
        .enumerate()
        .max_by_key(|(i, v)| (v.rank, std::cmp::Reverse(*i)))
        .unwrap()
        .0
}
impl Player for Simple {
    fn decide(
        &self,
        r: Request,
        _: &mut dyn FnMut(usize) -> Option<(i32, Option<String>)>,
    ) -> Proposal {
        Proposal {
            id: r.id,
            index: best(r.choices),
            tested: vec![],
            fallback: false,
        }
    }
}
impl Player for Search {
    fn decide(
        &self,
        r: Request,
        simulate: &mut dyn FnMut(usize) -> Option<(i32, Option<String>)>,
    ) -> Proposal {
        let mut p = Simple.decide(Request { ..r }, simulate);
        if r.choices.len() == 1 {
            return p;
        }
        let mut order: Vec<_> = (0..r.choices.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(r.choices[i].rank));
        for i in order.into_iter().take(r.budget) {
            if let Some((score, reply)) = simulate(i) {
                p.tested.push((i, score, reply));
            }
        }
        // Keep a material advantage and use the adapter's tactical prior at a short cutoff.
        if let Some(&(index, _, _)) = p
            .tested
            .iter()
            .max_by_key(|(i, s, _)| (10 * s + r.choices[*i].rank, std::cmp::Reverse(*i)))
        {
            p.index = index;
        } else {
            p.fallback = true;
        }
        p
    }
}

pub fn propose<G: Engine>(g: &G, id: usize, view: &str, options: &[Choice], mask: u32) -> Proposal {
    let seat = g.seat();
    let r = Request {
        id,
        seat,
        view,
        choices: options,
        budget: 4,
    };
    let policy: &dyn Player = if mask & (1 << r.seat) != 0 {
        &Search
    } else {
        &Simple
    };
    let _visible = r.view;
    let mut world = None;
    let mut budget = r.budget;
    policy.decide(r, &mut |i| {
        budget = budget.checked_sub(1)?;
        let base = world.get_or_insert_with(|| g.world(73)).as_ref()?;
        let mut branch = base.clone();
        let menu = branch.options();
        if menu != options {
            return None;
        }
        branch.apply(i).ok()?;
        let mut reply = None;
        // Allow a priority pass to reach an opposing window. Never auto-play
        // additional spells for the deciding seat.
        if branch.end().is_none() && branch.seat() == seat {
            let follow = branch.options();
            if let Some(pass) = follow
                .iter()
                .position(|c| c.label.to_ascii_lowercase().contains("pass"))
            {
                branch.apply(pass).ok()?;
            }
        }
        if branch.end().is_none() && branch.seat() != seat {
            let replies = branch.options();
            if replies.is_empty() {
                return None;
            }
            let j = best(&replies);
            branch.apply(j).ok()?;
            reply = Some(replies[j].label.clone());
        }
        Some((branch.score(seat), reply))
    })
}

pub fn accept<G: Engine>(
    g: &mut G,
    id: usize,
    count: usize,
    p: &Proposal,
    cancelled: bool,
    expired: bool,
) -> Result<(), String> {
    if cancelled {
        return Err("cancelled".into());
    }
    if expired {
        return Err("timeout".into());
    }
    if p.id != id {
        return Err("stale".into());
    }
    if p.index >= count {
        return Err("invalid".into());
    }
    g.apply(p.index)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_swap_and_fallback() {
        let choices = [100, 80, 75, 20, 0].map(|rank| Choice::new(rank.to_string(), rank));
        let request = || Request {
            id: 7,
            seat: 0,
            view: "visible",
            choices: &choices,
            budget: 4,
        };
        let mut calls = 0;
        let p = Search.decide(request(), &mut |i| {
            calls += 1;
            Some((if i == 2 { 10000 } else { 0 }, None))
        });
        assert_eq!((calls, p.id, p.index), (4, 7, 2));
        let fallback = Search.decide(request(), &mut |_| None);
        assert!(fallback.fallback);
        assert_eq!(
            fallback.index,
            Simple.decide(request(), &mut |_| unreachable!()).index
        );
    }

    #[test]
    fn deck_counts() {
        for seat in 0..2 {
            assert_eq!(crate::deck(seat).len(), 60)
        }
    }
}
