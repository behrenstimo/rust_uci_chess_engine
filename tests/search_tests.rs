//! Search tests through the public Engine API. All searches are shallow (< 1 s in release).

use std::{sync::atomic::Ordering, time::Instant};

use chess_engine::{
    constants::MATE,
    engine::{Engine, SearchResult},
    movegen::moves::MoveList,
    uci::GoParams,
};

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

fn engine_at(fen: &str) -> Engine {
    let mut engine = Engine::new();
    engine.set_position(fen, &[]);
    engine
}

fn search(fen: &str, params: GoParams) -> (Engine, SearchResult) {
    let mut engine = engine_at(fen);
    let result = engine.go(params);
    (engine, result)
}

fn depth(d: u32) -> GoParams {
    GoParams { depth: Some(d), ..Default::default() }
}

fn assert_legal(engine: &mut Engine, uci: &str) {
    let mut moves = MoveList::default();
    engine.get_legal_moves(&mut moves);
    assert!(
        moves.moves[..moves.len].iter().any(|m| m.to_uci() == uci),
        "best move {uci} is not legal"
    );
}

// ── Mate, stalemate, draws ────────────────────────────────────────────────────

#[test]
fn finds_mate_in_one() {
    let (_, r) = search("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", depth(4));
    assert_eq!(r.best_move, "d1d8");
    assert_eq!(r.score, MATE - 1);
}

#[test]
fn finds_mate_in_two() {
    // Depth 6, not the minimal 4: forward pruning (futility, late move pruning) may skip
    // the quiet mating moves in the non-PV nodes of shallower searches (depth 4 with the
    // handcrafted evaluation, depth 5 with the NNUE).
    let (mut engine, r) = search("k7/8/2K5/8/8/8/8/7R w - - 0 1", depth(6));
    assert_eq!(r.score, MATE - 3, "best move {}", r.best_move);
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn no_legal_moves_at_root() {
    let (_, mated) = search("k7/1Q6/1K6/8/8/8/8/8 b - - 0 1", depth(3));
    assert_eq!((mated.best_move.as_str(), mated.score), ("0000", -MATE));

    let (_, stalemate) = search("k7/8/1Q6/8/8/8/8/7K b - - 0 1", depth(3));
    assert_eq!((stalemate.best_move.as_str(), stalemate.score), ("0000", 0));
}

#[test]
fn fifty_move_rule_is_a_draw() {
    let (_, r) = search("8/8/8/4k3/8/8/8/R3K3 w - - 99 80", depth(4));
    assert_eq!(r.score, 0);
    // Also when the 100th half move leads directly into the quiescence search.
    let (_, r) = search("8/8/8/4k3/8/8/8/R3K3 w - - 99 80", depth(1));
    assert_eq!(r.score, 0);

    let (_, r) = search("8/8/8/4k3/8/8/8/R3K3 w - - 0 80", depth(4));
    assert!(r.score > 300, "score {}", r.score);
}

#[test]
fn perpetual_check_is_a_draw() {
    // White is far behind in material but can give perpetual check (Qe8+ Kh7 Qh5+ Kg8).
    let (_, r) = search("6k1/6p1/8/6KQ/1r6/q2b4/8/8 w - - 0 1", depth(6));
    assert_eq!(r.score, 0, "best move {}", r.best_move);
    assert_eq!(r.best_move, "h5e8");
}

// ── Quiescence search ─────────────────────────────────────────────────────────

#[test]
fn captures_hanging_queen() {
    let (_, r) = search("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", depth(2));
    assert_eq!(r.best_move, "d1d5");
}

#[test]
fn avoids_losing_capture() {
    // Qxd5 loses the queen to cxd5.
    let (_, r) = search("4k3/8/2p5/3p4/8/8/8/3QK3 w - - 0 1", depth(3));
    assert_ne!(r.best_move, "d1d5");
}

// ── Limits ────────────────────────────────────────────────────────────────────

#[test]
fn movetime_is_respected() {
    let mut engine = engine_at(KIWIPETE);
    let start = Instant::now();
    let r = engine.go(GoParams { movetime: Some(100), ..Default::default() });
    let elapsed = start.elapsed().as_millis();
    assert!(elapsed < 1000, "search took {elapsed} ms");
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn node_limit_is_respected() {
    let mut engine = engine_at(KIWIPETE);
    let r = engine.go(GoParams { nodes: Some(5_000), ..Default::default() });
    // Limits are checked every 2048 nodes.
    assert!(r.nodes < 5_000 + 2_048 + 64, "searched {} nodes", r.nodes);
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn clock_time_is_respected() {
    let mut engine = engine_at(KIWIPETE);
    let start = Instant::now();
    let r = engine.go(GoParams { wtime: Some(2_000), btime: Some(2_000), ..Default::default() });
    // 2000 ms / 30 moves: hard limit ~133 ms.
    let elapsed = start.elapsed().as_millis();
    assert!(elapsed < 600, "search took {elapsed} ms");
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn infinite_search_waits_for_stop() {
    // Checkmated: every iteration ends immediately, yet "bestmove" must wait for "stop".
    let mut engine = engine_at("k7/1Q6/1K6/8/8/8/8/8 b - - 0 1");
    let stop = engine.stop_handle();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        stop.store(true, Ordering::Relaxed);
    });
    let start = Instant::now();
    let r = engine.go(GoParams { infinite: true, ..Default::default() });
    let elapsed = start.elapsed().as_millis();
    stopper.join().unwrap();
    assert!((200..2_000).contains(&elapsed), "returned after {elapsed} ms");
    assert_eq!(r.best_move, "0000");
}

#[test]
fn stop_flag_still_returns_a_legal_move() {
    let mut engine = engine_at(KIWIPETE);
    engine.stop_handle().store(true, Ordering::Relaxed);
    let start = Instant::now();
    let r = engine.go(depth(20));
    assert!(start.elapsed().as_millis() < 1000);
    assert_legal(&mut engine, &r.best_move);
}

// ── Opening book ──────────────────────────────────────────────────────────────

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[test]
fn book_varies_the_opening() {
    let mut engine = Engine::new();
    let mut first_moves = std::collections::HashSet::new();
    for _ in 0..200 {
        engine.set_position(START, &[]);
        // Without the book a depth 30 search would not finish in time.
        let r = engine.go(depth(30));
        assert_eq!(r.nodes, 0, "{} is not a book move", r.best_move);
        first_moves.insert(r.best_move);
    }
    // Rare first moves (1.g4, 1.Nh3, ...) are in the book, but the engine does not play them.
    assert!(first_moves.len() >= 3, "{first_moves:?}");
    for mv in &first_moves {
        assert!(["e2e4", "d2d4", "c2c4", "g1f3"].contains(&mv.as_str()), "{mv}");
    }
}

#[test]
fn book_follows_the_game() {
    let mut engine = Engine::new();
    // Deep in the Najdorf (English attack), and a reply to a rare move.
    let lines = [
        "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 c1e3 e7e5 d4b3",
        "g2g4",
    ];
    for line in lines {
        let moves: Vec<String> = line.split_whitespace().map(String::from).collect();
        engine.set_position(START, &moves);
        let r = engine.go(depth(30));
        assert_eq!(r.nodes, 0, "{} is not a book move after {line}", r.best_move);
        assert_legal(&mut engine, &r.best_move);
    }
}

#[test]
fn book_can_be_disabled() {
    let mut engine = Engine::new();
    engine.set_option("OwnBook", Some("false".into()));
    engine.set_position(START, &[]);
    assert!(engine.go(depth(3)).nodes > 0);

    engine.set_option("OwnBook", Some("true".into()));
    assert_eq!(engine.go(depth(3)).nodes, 0);
    // Analysis always searches.
    let stop = engine.stop_handle();
    stop.store(true, Ordering::Relaxed);
    assert!(engine.go(GoParams { infinite: true, ..Default::default() }).nodes > 0);
}

// ── General ───────────────────────────────────────────────────────────────────

#[test]
fn best_moves_are_legal() {
    let fens = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        KIWIPETE,
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1",
    ];
    for fen in fens {
        let (mut engine, r) = search(fen, depth(4));
        assert_legal(&mut engine, &r.best_move);
    }
}

#[test]
fn search_does_not_change_the_position() {
    let mut engine = engine_at(KIWIPETE);
    let before = engine.get_board().clone();
    engine.go(depth(4));
    assert_eq!(*engine.get_board(), before);
}

#[test]
fn bench_is_deterministic() {
    let mut engine = Engine::new();
    let first = engine.bench(3).nodes;
    let second = engine.bench(3).nodes;
    assert!(first > 0);
    assert_eq!(first, second);
}

// ── Threads and hash ──────────────────────────────────────────────────────────

#[test]
fn multithreaded_search_is_correct() {
    let mut engine = engine_at(KIWIPETE);
    engine.set_option("Threads", Some("4".into()));
    let before = engine.get_board().clone();
    let r = engine.go(depth(8));
    assert_legal(&mut engine, &r.best_move);
    assert_eq!(*engine.get_board(), before);

    engine.set_position("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", &[]);
    let r = engine.go(depth(6));
    assert_eq!((r.best_move.as_str(), r.score), ("d1d8", MATE - 1));

    // Fewer threads again, and a new game clears all of them.
    engine.set_option("Threads", Some("2".into()));
    engine.new_game();
    engine.set_position(KIWIPETE, &[]);
    let r = engine.go(depth(6));
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn multithreaded_search_stops_in_time() {
    let mut engine = engine_at(KIWIPETE);
    engine.set_option("Threads", Some("4".into()));
    let start = Instant::now();
    let r = engine.go(GoParams { movetime: Some(300), ..Default::default() });
    assert!(start.elapsed().as_millis() < 1000, "searched {} ms", start.elapsed().as_millis());
    assert!(r.nodes > 0);
    assert_legal(&mut engine, &r.best_move);
}

#[test]
fn hash_size_can_be_changed() {
    let mut engine = engine_at(KIWIPETE);
    engine.set_option("Threads", Some("2".into()));
    for mb in ["1", "64", "not a number"] {
        engine.set_option("Hash", Some(mb.into()));
        let r = engine.go(depth(6));
        assert_legal(&mut engine, &r.best_move);
    }
}

#[test]
fn bench_ignores_threads() {
    let mut engine = Engine::new();
    let single = engine.bench(3).nodes;
    engine.set_option("Threads", Some("4".into()));
    assert_eq!(engine.bench(3).nodes, single);
}
