pub fn deck(seat: usize) -> Vec<&'static str> {
    include_str!("../../fixtures/decks.tsv")
        .lines()
        .flat_map(|row| {
            let mut cells = row.split('\t');
            let player: usize = cells.next().unwrap().parse().unwrap();
            let count: usize = cells.next().unwrap().parse().unwrap();
            std::iter::repeat_n(
                cells.next().unwrap(),
                if player == seat { count } else { 0 },
            )
        })
        .collect()
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub rank: i32,
}
impl Choice {
    pub fn new(label: impl Into<String>, rank: i32) -> Self {
        Self {
            label: label.into(),
            rank,
        }
    }
}
pub trait Engine: Clone {
    fn new(seed: u32) -> Self;
    fn options(&self) -> Vec<Choice>;
    fn view(&self) -> String;
    fn apply(&mut self, index: usize) -> Result<(), String>;
    fn end(&self) -> Option<String>;
    fn world(&self, seed: u32) -> Option<Self>;
    fn seat(&self) -> usize;
    fn score(&self, seat: usize) -> i32;
}

pub mod player;
mod measure;
pub use measure::measure;
pub use web_time::Instant;
mod trial;
pub use trial::run;
#[cfg(target_arch = "wasm32")]
pub use wasm_bindgen;

#[macro_export]
macro_rules! export {
    ($game:ty, $fixtures:path) => {
        #[cfg(target_arch = "wasm32")]
        use common::wasm_bindgen;
        #[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
        pub fn execute(mode: &str, seed: u32, mask: u32) -> String {
            common::run::<$game>(mode, seed, mask, $fixtures)
        }
    };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn serve(execute: fn(&str, u32, u32) -> String) {
    use std::io::{self, BufRead};
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let mut words = line.split_whitespace();
        let mode = words.next().unwrap();
        let mut num = || words.next().unwrap().parse::<u32>().unwrap();
        let (seed, mask) = (num(), num());
        let row = std::panic::catch_unwind(|| execute(mode, seed, mask))
            .unwrap_or_else(|_| serde_json::json!({"seed":seed,"status":"panic"}).to_string());
        println!("{}", row);
    }
}
