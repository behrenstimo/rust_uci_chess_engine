//! Average time of one static evaluation over the positions of a data file.
//! usage: evalbench DATA_FILE
use std::{hint::black_box, time::Instant};
use chess_engine::{board::Board, context::Ctx, evaluation::{Evaluation, PawnTable}};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let ctx = Ctx::init();
    let boards: Vec<Board> = std::fs::read_to_string(path).unwrap().lines().take(20_000)
        .map(|l| Board::from_fen(l.split(" | ").next().unwrap())).collect();
    let mut best = f64::MAX;
    let mut table = PawnTable::new();
    for _ in 0..7 {
        let start = Instant::now();
        let mut sum = 0i64;
        for _ in 0..20 {
            for b in &boards { sum += Evaluation::evaluate(&ctx, black_box(b), &mut table) as i64; }
        }
        black_box(sum);
        best = best.min(start.elapsed().as_nanos() as f64 / (20 * boards.len()) as f64);
    }
    println!("{:.1} ns per evaluation ({} positions)", best, boards.len());
}
