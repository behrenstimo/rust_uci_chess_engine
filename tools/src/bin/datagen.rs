//! Self-play data for tuning: plays games at a fixed node count from random opening
//! lines (plus a few random moves) and writes quiet positions with the game result.
//!
//! usage: datagen OUT_FILE GAMES THREADS NODES OPENINGS_TSV
//! Output lines: "<fen> | <result from White's view: 1.0, 0.5, 0.0> | <search score from White's view>"

use std::{fs::File, io::{BufWriter, Write}, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};

use chess_engine::{board::Board, constants::*, context::Ctx, evaluation::Evaluation, movegen::{generate_legal_moves, is_attacked, moves::MoveList}, search::Search, uci::GoParams};
use rand::{rngs::SmallRng, Rng, SeedableRng};

fn fen(board: &Board) -> String {
    let mut s = String::new();
    for rank in (0..8).rev() {
        let mut empty = 0;
        for file in 0..8 {
            let sq = rank * 8 + file;
            let v = board.mailbox[sq];
            if v == EMPTY {
                empty += 1;
                continue;
            }
            if empty > 0 { s.push_str(&empty.to_string()); empty = 0; }
            let c = b"pnbrqk"[(v & 7) as usize] as char;
            s.push(if (v >> 3) as usize == WHITE { c.to_ascii_uppercase() } else { c });
        }
        if empty > 0 { s.push_str(&empty.to_string()); }
        if rank > 0 { s.push('/'); }
    }
    s.push_str(if board.side_to_move == WHITE { " w - - 0 1" } else { " b - - 0 1" });
    s
}

fn in_check(ctx: &Ctx, board: &Board) -> bool {
    let us = board.side_to_move;
    let king = board.pieces[us][KING].trailing_zeros() as usize;
    is_attacked(ctx, board, king, us ^ 1, board.occupied)
}

fn play_game(ctx: &Ctx, search: &mut Search, rng: &mut SmallRng, openings: &[Vec<String>], nodes: u64) -> Vec<(String, f32, i32)> {

    'retry: loop {
        let mut board = Board::startpos();
        let line = &openings[rng.random_range(0..openings.len())];
        let plies = rng.random_range(2..=line.len().min(12));
        for mv in &line[..plies] {
            board.make_move_uci(mv);
        }
        for _ in 0..rng.random_range(2..=4) {
            let mut moves = MoveList::default();
            generate_legal_moves(ctx, &board, &mut moves);
            if moves.len == 0 { continue 'retry; }
            let mv = moves.moves[rng.random_range(0..moves.len)];
            board.make_move(mv);
        }
        board.hash = board.calculate_hash();
        search.clear();

        let mut positions = Vec::new();
        let mut winning_plies = 0; // plies in a row with |score| >= 1000 for the same side (White's view sign)
        let mut last_sign = 0;
        let result: f32;
        let mut ply = 0;
        loop {
            let mut moves = MoveList::default();
            generate_legal_moves(ctx, &board, &mut moves);
            let checked = in_check(ctx, &board);
            if moves.len == 0 {
                result = if !checked { 0.5 } else if board.side_to_move == WHITE { 0.0 } else { 1.0 };
                break;
            }
            if board.is_draw() || ply >= 400 {
                result = 0.5;
                break;
            }
            if board.pieces[WHITE][PAWN] | board.pieces[BLACK][PAWN] == 0 && Evaluation::trace(ctx, &board).scale == 0 {
                result = 0.5;
                break;
            }

            let r = search.find_best_move(&mut board, &GoParams { nodes: Some(nodes), ..Default::default() });
            let mv = board.parse_uci_move(&r.best_move);
            let white_score = if board.side_to_move == WHITE { r.score } else { -r.score };

            if !checked && !mv.is_capture() && !mv.is_promotion() && r.score.abs() < 2000 {
                positions.push((fen(&board), white_score));
            }

            let sign = if white_score >= 1000 { 1 } else if white_score <= -1000 { -1 } else { 0 };
            winning_plies = if sign != 0 && sign == last_sign { winning_plies + 1 } else if sign != 0 { 1 } else { 0 };
            last_sign = sign;
            if winning_plies >= 6 {
                result = if sign > 0 { 1.0 } else { 0.0 };
                break;
            }

            board.make_move(mv);
            ply += 1;
        }
        return positions.into_iter().map(|(f, s)| (f, result, s)).collect();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (out, games, threads, nodes) = (&args[1], args[2].parse::<usize>().unwrap(), args[3].parse::<usize>().unwrap(), args[4].parse::<u64>().unwrap());
    let openings: Arc<Vec<Vec<String>>> = Arc::new(
        std::fs::read_to_string(&args[5]).unwrap().lines()
            .map(|l| l.rsplit('\t').next().unwrap().split_whitespace().map(String::from).collect::<Vec<_>>())
            .filter(|l| l.len() >= 2)
            .collect(),
    );
    let writer = Arc::new(Mutex::new(BufWriter::new(File::create(out).unwrap())));
    let played = Arc::new(AtomicUsize::new(0));
    let positions = Arc::new(AtomicUsize::new(0));
    let start = std::time::Instant::now();

    let handles: Vec<_> = (0..threads).map(|t| {
        let (openings, writer, played, positions) = (openings.clone(), writer.clone(), played.clone(), positions.clone());
        std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            let mut rng = SmallRng::seed_from_u64(0x5EED + t as u64 * 7919 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64);
            let mut search = Search::init();
            let ctx = Ctx::init();
            search.print_info = false;
            while played.fetch_add(1, Ordering::Relaxed) < games {
                let data = play_game(&ctx, &mut search, &mut rng, &openings, nodes);
                let n = positions.fetch_add(data.len(), Ordering::Relaxed) + data.len();
                let mut w = writer.lock().unwrap();
                for (fen, result, score) in data {
                    writeln!(w, "{fen} | {result:.1} | {score}").unwrap();
                }
                let g = played.load(Ordering::Relaxed);
                if g % 500 == 0 {
                    w.flush().unwrap();
                    eprintln!("{g} games, {n} positions, {:.0} s", start.elapsed().as_secs_f64());
                }
            }
        }).unwrap()
    }).collect();
    for h in handles { h.join().unwrap(); }
    writer.lock().unwrap().flush().unwrap();
    eprintln!("done: {} positions in {:.0} s", positions.load(Ordering::Relaxed), start.elapsed().as_secs_f64());
}
