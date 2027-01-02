//! Native diagnostic only. Keep allocator instrumentation out of timed probes.
#[allow(dead_code)]
#[path = "../cards.rs"]
mod cards;
use engine::{
    game::{
        deck_loading::create_object_from_card_face,
        engine::{new_game, start_game_with_starting_player},
        printed_cards::install_card_db,
    },
    types::player::PlayerId,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc,
    },
};

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Count = Count;

// SAFETY: delegate each allocation and deallocation unchanged to System.
// Atomic bookkeeping never allocates or unwinds.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() {
            LIVE.fetch_add(layout.size(), Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(p, layout);
    }
}

fn main() {
    let db = Arc::clone(&cards::DECKS);
    const N: usize = 64;
    let mut games = Vec::with_capacity(N);
    let mut forks = Vec::with_capacity(N);
    let base = LIVE.load(Relaxed);
    for i in 0..N {
        let mut state = new_game(i as u64 + 1);
        install_card_db(&mut state, db.clone());
        games.push(state);
    }
    let empty = LIVE.load(Relaxed);
    for state in &mut games {
        for seat in 0..2 {
            for name in common::deck(seat) {
                create_object_from_card_face(state, db.get_face_by_name(name).unwrap(),
                                             PlayerId(seat as u8));
            }
        }
    }
    let dealt = LIVE.load(Relaxed);
    for state in &mut games {
        start_game_with_starting_player(state, PlayerId(0));
    }
    let started = LIVE.load(Relaxed);
    forks.extend(games.iter().cloned());
    let cloned = LIVE.load(Relaxed);
    let state = &games[0];
    let inline = std::mem::size_of_val(state);
    let object = std::mem::size_of_val(state.objects.values().next().unwrap());
    println!("games={N} objects_per_game={} object_bytes={object} state_bytes={inline}", state.objects.len());
    for (stage, live) in [("empty", empty), ("loaded", dealt), ("started", started)] {
        println!("{stage}_bytes_per_game={}", inline + (live - base) / N);
    }
    println!("fork_bytes_per_game={}", inline + (cloned - started) / N);
    // Option<T> occupies inline space even when no card uses this mechanic.
    let card = state.objects.values().next().unwrap();
    macro_rules! fields {
        ($($field:ident),+) => {
            $(
                println!("{} bytes={} populated={}", stringify!($field),
                    std::mem::size_of_val(&card.$field),
                    state.objects.values().filter(|o| o.$field.is_some()).count());
            )+
        };
    }
    fields!(back_face, double_faced_token_alternative, specialize_faces,
        cleave_variant, bestow_form, prototype_form, mutate_form, cleave_form,
        cast_cost_paid_object, additional_cost, prepared, copied_room_halves,
        cast_occurrence, spell_announcement, exile_from_stack_rider, modal);
    std::hint::black_box((&games, &forks));
}
