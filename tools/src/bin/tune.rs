//! Texel tuning: finds the evaluation weights that best predict the game results of
//! the data positions, minimizing mean((result - sigmoid(K * eval))^2) with Adam.
//!
//! usage: tune DATA_FILE EPOCHS OUT_PARAMS_RS [MAX_POSITIONS]
//!
//! Starts from the weights compiled into the engine (src/evaluation/params.rs) and writes
//! a complete params.rs. A new evaluation term must also be added to `write_params`.

use std::{fmt::Write as _, io::{BufRead, BufReader}};

use chess_engine::{board::Board, context::Ctx, evaluation::{EvalParams, EvalScore, Evaluation, Trace, FULL_SCALE, MAX_PHASE, PARAMS}};

const LEN: usize = Trace::LEN;

struct Entry {
    start: u32,
    len: u32,
    /// Weight of the middlegame score (phase / MAX_PHASE).
    mg: f64,
    /// Scale of the evaluation (scale / FULL_SCALE).
    scale: f64,
    result: f64,
    /// Search score from White's view (if the data has one).
    score: Option<f64>,
    /// What the evaluation should predict: the result, blended with the search score.
    target: f64,
}

/// Weight of the game result in the target; the rest is the search score.
const RESULT_WEIGHT: f64 = 0.5;

struct Data {
    entries: Vec<Entry>,
    /// (weight index, count) of all entries, entry after entry.
    coeffs: Vec<(u16, i16)>,
}

fn load(path: &str, max: usize) -> Data {
    let ctx = Ctx::init();
    let mut data = Data { entries: Vec::new(), coeffs: Vec::new() };
    let mut max_diff = 0.0f64;
    for line in BufReader::new(std::fs::File::open(path).unwrap()).lines() {
        let line = line.unwrap();
        let mut fields = line.split(" | ");
        let (fen, result, score) = (fields.next().unwrap(), fields.next().unwrap(), fields.next());
        let board = Board::from_fen(fen);
        let traced = Evaluation::trace(&ctx, &board);
        let start = data.coeffs.len() as u32;
        for (i, &count) in traced.trace.as_slice().iter().enumerate() {
            if count != 0 {
                data.coeffs.push((i as u16, count));
            }
        }
        let entry = Entry {
            start,
            len: data.coeffs.len() as u32 - start,
            mg: traced.phase as f64 / MAX_PHASE as f64,
            scale: traced.scale as f64 / FULL_SCALE as f64,
            result: result.trim().parse().unwrap(),
            score: score.map(|s| s.trim().parse().unwrap()),
            target: 0.0,
        };
        if data.entries.len() < 10_000 {
            max_diff = max_diff.max((evaluate(&data, &entry, &initial_weights()) - traced.score as f64).abs());
        }
        data.entries.push(entry);
        if data.entries.len() >= max {
            break;
        }
    }
    eprintln!("{} positions, {:.1} weights used per position, max |float eval - engine eval| = {max_diff:.1}",
        data.entries.len(), data.coeffs.len() as f64 / data.entries.len() as f64);
    data
}

fn initial_weights() -> Vec<[f64; 2]> {
    PARAMS.as_slice().iter().map(|s| [s.mg as f64, s.eg as f64]).collect()
}

#[inline(always)]
fn evaluate(data: &Data, e: &Entry, w: &[[f64; 2]]) -> f64 {
    let (mut mg, mut eg) = (0.0, 0.0);
    for &(i, c) in &data.coeffs[e.start as usize..(e.start + e.len) as usize] {
        mg += w[i as usize][0] * c as f64;
        eg += w[i as usize][1] * c as f64;
    }
    (mg * e.mg + eg * (1.0 - e.mg)) * e.scale
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Mean squared error, and with `grad` its gradient.
fn error(data: &Data, w: &[[f64; 2]], k: f64, grad: Option<&mut Vec<[f64; 2]>>) -> f64 {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = data.entries.len().div_ceil(threads);
    let want_grad = grad.is_some();
    let results: Vec<(f64, Vec<[f64; 2]>)> = std::thread::scope(|s| {
        let handles: Vec<_> = data.entries.chunks(chunk).map(|entries| s.spawn(move || {
            let mut err = 0.0;
            let mut g = if want_grad { vec![[0.0; 2]; LEN] } else { Vec::new() };
            for e in entries {
                let p = sigmoid(k * evaluate(data, e, w));
                let diff = e.target - p;
                err += diff * diff;
                if want_grad {
                    // d/dw of diff^2 = -2 * diff * p * (1 - p) * k * d(eval)/dw
                    let d = -2.0 * diff * p * (1.0 - p) * k * e.scale;
                    let (dmg, deg) = (d * e.mg, d * (1.0 - e.mg));
                    for &(i, c) in &data.coeffs[e.start as usize..(e.start + e.len) as usize] {
                        g[i as usize][0] += dmg * c as f64;
                        g[i as usize][1] += deg * c as f64;
                    }
                }
            }
            (err, g)
        })).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let n = data.entries.len() as f64;
    if let Some(grad) = grad {
        grad.iter_mut().for_each(|g| *g = [0.0; 2]);
        for (_, g) in &results {
            for (a, b) in grad.iter_mut().zip(g) {
                a[0] += b[0] / n;
                a[1] += b[1] / n;
            }
        }
    }
    results.iter().map(|r| r.0).sum::<f64>() / n
}

/// The K for which the current weights fit the results best (golden-section search).
fn find_k(data: &Data, w: &[[f64; 2]]) -> f64 {
    let (mut a, mut b) = (0.0005, 0.02);
    let phi = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..30 {
        let c = b - phi * (b - a);
        let d = a + phi * (b - a);
        if error(data, w, c, None) < error(data, w, d, None) { b = d } else { a = c }
    }
    (a + b) / 2.0
}

/// Moves the average of each piece-square table into the piece value (same evaluation,
/// easier to read). Pawns only count ranks 2-7; kings have no value, their table is centered.
fn normalize(p: &mut EvalParams) {
    for piece in 0..6 {
        let squares: Vec<usize> = if piece == 0 { (8..56).collect() } else { (0..64).collect() };
        for phase in 0..2 {
            let get = |s: &EvalScore| if phase == 0 { s.mg } else { s.eg };
            let mean = squares.iter().map(|&sq| get(&p.psqt[piece][sq])).sum::<i32>() / squares.len() as i32;
            for &sq in &squares {
                let s = &mut p.psqt[piece][sq];
                if phase == 0 { s.mg -= mean } else { s.eg -= mean }
            }
            if piece < 5 {
                let v = &mut p.piece_value[piece];
                if phase == 0 { v.mg += mean } else { v.eg += mean }
            }
        }
    }
}

fn s(x: &EvalScore) -> String {
    format!("s({}, {})", x.mg, x.eg)
}

fn list(xs: &[EvalScore]) -> String {
    format!("[{}]", xs.iter().map(s).collect::<Vec<_>>().join(", "))
}

fn write_params(p: &EvalParams) -> String {
    let mut o = String::new();
    o += "//! Evaluation weights as (middlegame, endgame) pairs in centipawns, tuned on\n";
    o += "//! self-play games (Texel tuning). The piece-square tables are laid out as seen\n";
    o += "//! from White, a8 first.\n\n";
    o += "use super::{EvalParams, EvalScore};\n\n";
    o += "const fn s(mg: i32, eg: i32) -> EvalScore { EvalScore { mg, eg } }\n\n";
    o += "pub const PARAMS: EvalParams = EvalParams {\n";
    writeln!(o, "    piece_value: {},", list(&p.piece_value)).unwrap();
    o += "    psqt: [\n";
    for (piece, name) in ["Pawn", "Knight", "Bishop", "Rook", "Queen", "King"].iter().enumerate() {
        writeln!(o, "        // {name}\n        [").unwrap();
        for row in 0..8 {
            let cells: Vec<String> = (0..8).map(|f| {
                let x = p.psqt[piece][row * 8 + f];
                format!("s({:4}, {:4})", x.mg, x.eg)
            }).collect();
            writeln!(o, "            {},", cells.join(", ")).unwrap();
        }
        o += "        ],\n";
    }
    o += "    ],\n\n";
    writeln!(o, "    passed_pawn: {},", list(&p.passed_pawn)).unwrap();
    writeln!(o, "    passed_own_king_distance: {},", list(&p.passed_own_king_distance)).unwrap();
    writeln!(o, "    passed_enemy_king_distance: {},", list(&p.passed_enemy_king_distance)).unwrap();
    writeln!(o, "    isolated_pawn: {},", s(&p.isolated_pawn)).unwrap();
    writeln!(o, "    doubled_pawn: {},", s(&p.doubled_pawn)).unwrap();
    writeln!(o, "    connected_pawn: {},\n", list(&p.connected_pawn)).unwrap();
    writeln!(o, "    knight_mobility: {},", list(&p.knight_mobility)).unwrap();
    writeln!(o, "    bishop_mobility: {},", list(&p.bishop_mobility)).unwrap();
    writeln!(o, "    rook_mobility: {},", list(&p.rook_mobility)).unwrap();
    writeln!(o, "    queen_mobility: {},", list(&p.queen_mobility)).unwrap();
    writeln!(o, "    bishop_pair: {},", s(&p.bishop_pair)).unwrap();
    writeln!(o, "    rook_open_file: {},", s(&p.rook_open_file)).unwrap();
    writeln!(o, "    rook_semi_open_file: {},\n", s(&p.rook_semi_open_file)).unwrap();
    writeln!(o, "    king_zone_attack: {},", list(&p.king_zone_attack)).unwrap();
    writeln!(o, "    pawn_shield: {},", list(&p.pawn_shield)).unwrap();
    writeln!(o, "    king_open_file: {},", s(&p.king_open_file)).unwrap();
    writeln!(o, "    safe_check: {},\n", list(&p.safe_check)).unwrap();
    writeln!(o, "    threat_by_pawn: {},", list(&p.threat_by_pawn)).unwrap();
    writeln!(o, "    threat_by_minor: {},", list(&p.threat_by_minor)).unwrap();
    writeln!(o, "    threat_by_rook: {},", list(&p.threat_by_rook)).unwrap();
    writeln!(o, "    hanging_piece: {},", s(&p.hanging_piece)).unwrap();
    writeln!(o, "    passed_blocked: {},", list(&p.passed_blocked)).unwrap();
    writeln!(o, "    passed_free: {},", list(&p.passed_free)).unwrap();
    writeln!(o, "    knight_outpost: {},", s(&p.knight_outpost)).unwrap();
    writeln!(o, "    bishop_outpost: {},", s(&p.bishop_outpost)).unwrap();
    writeln!(o, "    minor_behind_pawn: {},", s(&p.minor_behind_pawn)).unwrap();
    writeln!(o, "    bishop_pawns: {},", s(&p.bishop_pawns)).unwrap();
    writeln!(o, "    rook_on_seventh: {},", s(&p.rook_on_seventh)).unwrap();
    writeln!(o, "    backward_pawn: {},", s(&p.backward_pawn)).unwrap();
    writeln!(o, "    threat_by_pawn_push: {},\n", s(&p.threat_by_pawn_push)).unwrap();
    writeln!(o, "    tempo: {},", s(&p.tempo)).unwrap();
    o += "};\n";
    o.replace('\n', "\r\n")
}

/// Weights used in fewer positions than this keep their initial value (too little data).
/// Middlegame weights count a position by its phase, endgame weights by 1 - phase.
const MIN_USES: f64 = 5000.0;

/// Index of the first weight of a field of PARAMS.
fn offset<T>(field: &T) -> usize {
    (field as *const T as usize - &PARAMS as *const EvalParams as usize) / std::mem::size_of::<EvalScore>()
}

/// [mg, eg] = true for weights the tuner may change.
fn tunable(data: &Data) -> Vec<[bool; 2]> {
    let mut uses = vec![[0.0f64; 2]; LEN];
    for e in &data.entries {
        for &(i, _) in &data.coeffs[e.start as usize..(e.start + e.len) as usize] {
            uses[i as usize][0] += e.mg;
            uses[i as usize][1] += 1.0 - e.mg;
        }
    }
    let mut free: Vec<[bool; 2]> = uses.iter().map(|u| [u[0] >= MIN_USES, u[1] >= MIN_USES]).collect();
    // The king distances to passed pawns only matter in the endgame; in the middlegame
    // they would just trade off against the passed pawn bonus.
    for field in [&PARAMS.passed_own_king_distance, &PARAMS.passed_enemy_king_distance] {
        for i in offset(field)..offset(field) + field.len() {
            free[i][0] = false;
        }
    }
    // FREEZE_PSQT=1: keep material and piece-square tables, tune only the other terms.
    if std::env::var("FREEZE_PSQT").is_ok() {
        for i in 0..offset(&PARAMS.passed_pawn) {
            free[i] = [false; 2];
        }
    }
    let frozen = free.iter().filter(|f| !f[0] || !f[1]).count();
    eprintln!("{frozen} of {LEN} weights (partly) frozen");
    free
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (path, epochs, out) = (&args[1], args[2].parse::<usize>().unwrap(), &args[3]);
    let max = args.get(4).map_or(usize::MAX, |m| m.parse().unwrap());

    let mut data = load(path, max);
    for e in &mut data.entries {
        e.target = e.result;
    }
    let mut w = initial_weights();
    let free = tunable(&data);
    let k = find_k(&data, &w);
    for e in &mut data.entries {
        if let Some(score) = e.score {
            e.target = RESULT_WEIGHT * e.result + (1.0 - RESULT_WEIGHT) * sigmoid(k * score);
        }
    }
    eprintln!("K = {k:.6}, initial error {:.6}", error(&data, &w, k, None));

    // Adam
    let (lr, beta1, beta2, eps): (f64, f64, f64, f64) = (1.0, 0.9, 0.999, 1e-8);
    let mut m = vec![[0.0f64; 2]; LEN];
    let mut v = vec![[0.0f64; 2]; LEN];
    let mut grad = vec![[0.0f64; 2]; LEN];
    for epoch in 1..=epochs {
        let err = error(&data, &w, k, Some(&mut grad));
        let (c1, c2) = (1.0 - beta1.powi(epoch as i32), 1.0 - beta2.powi(epoch as i32));
        for i in 0..LEN {
            for j in 0..2 {
                if !free[i][j] {
                    continue;
                }
                m[i][j] = beta1 * m[i][j] + (1.0 - beta1) * grad[i][j];
                v[i][j] = beta2 * v[i][j] + (1.0 - beta2) * grad[i][j] * grad[i][j];
                w[i][j] -= lr * (m[i][j] / c1) / ((v[i][j] / c2).sqrt() + eps);
            }
        }
        if epoch % 100 == 0 || epoch == 1 {
            eprintln!("epoch {epoch}: error {err:.6}");
        }
    }
    eprintln!("final error {:.6}", error(&data, &w, k, None));

    let mut p = PARAMS;
    for (s, x) in p.as_mut_slice().iter_mut().zip(&w) {
        *s = EvalScore { mg: x[0].round() as i32, eg: x[1].round() as i32 };
    }
    if std::env::var("FREEZE_PSQT").is_err() {
        normalize(&mut p);
    }
    std::fs::write(out, write_params(&p)).unwrap();
    eprintln!("written to {out}");
}
