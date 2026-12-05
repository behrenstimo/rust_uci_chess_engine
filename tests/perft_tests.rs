//! Perft regression tests.
//!
//! The default tests stay below a few million nodes per position so the whole file
//! finishes in well under a second with `cargo test --release`.
//! Deeper runs are `#[ignore]`d: `cargo test --release --test perft_tests -- --ignored`

use std::time::Instant;

use chess_engine::{board::Board, context::Ctx, perft::perft};

const STARTPOS: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const POS3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const POS4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
const POS4_MIRRORED: &str = "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1";
const POS5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
const POS6: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";

/// (fen, depth, expected nodes) – positions targeting one special rule each.
const TRICKY: &[(&str, u32, u64)] = &[
    ("3k4/3p4/8/K1P4r/8/8/8/8 b - - 0 1", 6, 1_134_888),        // illegal ep (rank pin)
    ("8/8/4k3/8/2p5/8/B2P2K1/8 w - - 0 1", 6, 1_015_133),       // illegal ep (diagonal pin)
    ("8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1", 6, 1_440_467),      // ep capture gives check
    ("5k2/8/8/8/8/8/8/4K2R w K - 0 1", 6, 661_072),             // short castling gives check
    ("3k4/8/8/8/8/8/8/R3K3 w Q - 0 1", 6, 803_711),             // long castling gives check
    ("r3k2r/1b4bq/8/8/8/8/7B/R3K2R w KQkq - 0 1", 4, 1_274_206), // castling rights
    ("r3k2r/8/3Q4/8/8/5q2/8/R3K2R b KQkq - 0 1", 4, 1_720_476), // castling prevented
    ("2K2r2/4P3/8/8/8/8/8/3k4 w - - 0 1", 6, 3_821_001),        // promote out of check
    ("8/8/1P2K3/8/2n5/1q6/8/5k2 b - - 0 1", 5, 1_004_658),      // discovered check
    ("4k3/1P6/8/8/8/8/K7/8 w - - 0 1", 6, 217_342),             // promote to give check
    ("8/P1k5/K7/8/8/8/8/8 w - - 0 1", 6, 92_683),               // under-promote to give check
    ("K1k5/8/P7/8/8/8/8/8 w - - 0 1", 6, 2_217),                // self stalemate
    ("8/k1P5/8/1K6/8/8/8/8 w - - 0 1", 7, 567_584),             // stalemate & checkmate
    ("8/8/2k5/5q2/5n2/8/5K2/8 b - - 0 1", 4, 23_527),           // stalemate & checkmate
];

fn check(ctx: &Ctx, fen: &str, expected: &[u64]) {
    let mut board = Board::from_fen(fen);
    for (i, &nodes) in expected.iter().enumerate() {
        let depth = i as u32 + 1;
        assert_eq!(perft(ctx, &mut board, depth), nodes, "perft mismatch: {fen} depth {depth}");
    }
}

#[test]
fn perft_startpos() {
    check(&Ctx::init(), STARTPOS, &[20, 400, 8_902, 197_281, 4_865_609]);
}

#[test]
fn perft_kiwipete() {
    check(&Ctx::init(), KIWIPETE, &[48, 2_039, 97_862, 4_085_603]);
}

#[test]
fn perft_pos3() {
    check(&Ctx::init(), POS3, &[14, 191, 2_812, 43_238, 674_624]);
}

#[test]
fn perft_pos4() {
    let ctx = Ctx::init();
    check(&ctx, POS4, &[6, 264, 9_467, 422_333]);
    check(&ctx, POS4_MIRRORED, &[6, 264, 9_467, 422_333]);
}

#[test]
fn perft_pos5() {
    check(&Ctx::init(), POS5, &[44, 1_486, 62_379, 2_103_487]);
}

#[test]
fn perft_pos6() {
    check(&Ctx::init(), POS6, &[46, 2_079, 89_890, 3_894_594]);
}

#[test]
fn perft_tricky_positions() {
    let ctx = Ctx::init();
    for &(fen, depth, expected) in TRICKY {
        let mut board = Board::from_fen(fen);
        assert_eq!(perft(&ctx, &mut board, depth), expected, "perft mismatch: {fen} depth {depth}");
    }
}

// ── Slow tests (run explicitly with --ignored, in release mode) ────────────────

#[test]
#[ignore = "slow: ~650M nodes"]
fn perft_deep() {
    let ctx = Ctx::init();
    let cases: &[(&str, u32, u64)] = &[
        (STARTPOS, 6, 119_060_324),
        (KIWIPETE, 5, 193_690_690),
        (POS3, 7, 178_633_661),
        (POS4, 5, 15_833_292),
        (POS5, 5, 89_941_194),
        (POS6, 5, 164_075_551),
    ];
    for &(fen, depth, expected) in cases {
        let mut board = Board::from_fen(fen);
        assert_eq!(perft(&ctx, &mut board, depth), expected, "perft mismatch: {fen} depth {depth}");
    }
}

/// Prints the perft speed. Run with:
/// `cargo test --release --test perft_tests perft_bench -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn perft_bench() {
    let ctx = Ctx::init();
    let cases: &[(&str, u32)] = &[(STARTPOS, 6), (KIWIPETE, 5), (POS3, 6), (POS4, 5), (POS5, 5), (POS6, 5)];

    let mut total_nodes = 0;
    let start = Instant::now();
    for &(fen, depth) in cases {
        let mut board = Board::from_fen(fen);
        let t = Instant::now();
        let nodes = perft(&ctx, &mut board, depth);
        let secs = t.elapsed().as_secs_f64();
        println!("{nodes:>12} nodes  {secs:>6.3}s  {:>6.1} Mnps  {fen}", nodes as f64 / secs / 1e6);
        total_nodes += nodes;
    }
    let secs = start.elapsed().as_secs_f64();
    println!("total {total_nodes} nodes in {secs:.3}s = {:.1} Mnps", total_nodes as f64 / secs / 1e6);

    // Without bulk counting every leaf is played with make/unmake, like in the search.
    let t = Instant::now();
    let mut nodes = 0;
    for &(fen, depth) in &[(STARTPOS, 5), (KIWIPETE, 4), (POS5, 4), (POS6, 4)] {
        nodes += perft_no_bulk(&ctx, &mut Board::from_fen(fen), depth);
    }
    let secs = t.elapsed().as_secs_f64();
    println!("no bulk: {nodes} nodes in {secs:.3}s = {:.1} Mnps", nodes as f64 / secs / 1e6);
}

fn perft_no_bulk(ctx: &Ctx, board: &mut Board, depth: u32) -> u64 {
    use chess_engine::movegen::{generate_legal_moves, moves::MoveList};
    if depth == 0 {
        return 1;
    }
    let mut moves = MoveList::default();
    generate_legal_moves(ctx, board, &mut moves);
    let mut nodes = 0;
    for &mv in &moves.moves[..moves.len] {
        let state = board.make_move(mv);
        nodes += perft_no_bulk(ctx, board, depth - 1);
        board.unmake_move(mv, state);
    }
    nodes
}
