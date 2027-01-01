use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let result = std::panic::catch_unwind(|| probe::fidelity(&line))
            .unwrap_or_else(|_| r#"{"error":"ENGINE_CRASH"}"#.to_owned());
        println!("{result}");
    }
}
