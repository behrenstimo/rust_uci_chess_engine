use chess_engine::{board::Board, context::Ctx, engine::Engine, movegen::moves::{Move, MoveList}, perft::perft_divide};
pub use chess_engine::uci;

const DEBUG: bool = true;

const STARTPOS_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const STANDARD_FEN: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const ENDGAME_FEN: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const PROMOTION_CAPTURE_FEN: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
const PROMOTION_FEN: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
const MIDDELGAME_FEN: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";
const ILLEGAL_EP_1_FEN: &str = "3k4/8/8/K1Pp3r/8/8/8/8 w - - 0 2";
const ILLEGAL_EP_2_FEN: &str = "8/8/4k3/8/2pP4/8/B5K1/8 b - - 0 1";
const EP_CHECK_FEN: &str = "8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1";
const SHORT_CASTLING_CHECK_FEN: &str = "5k2/8/8/8/8/8/8/4K2R w K - 0 1";
const LONG_CASTLING_CHECK_FEN: &str = "3k4/8/8/8/8/8/8/R3K3 w Q - 0 1";
const CHECK_EVASION_FEN: &str = "r3k2r/p1ppQpb1/bn3np1/2qPN3/1p2P3/2N5/PPPBBPPP/R3K2R b KQkq - 3 2";
const CHECK_FEN: &str = "2kr3r/p1pQqpb1/bn3np1/1p2P3/1p2P3/2N5/PPPBBPPP/R3K2R b KQ - 3 2";

const NO_MOVES: Vec<String> = Vec::new();

#[test]
fn starting_pos() {
    test_sequence(STARTPOS_FEN, 20);
}

#[test]
fn standard_pos() {
    test_sequence(STANDARD_FEN, 48);
}

#[test]
fn endgame_pos() {
    test_sequence(ENDGAME_FEN, 14);
}

#[test]
fn promotion_capture_pos() {
    test_sequence(PROMOTION_CAPTURE_FEN, 6);
}

#[test]
fn promotion_pos() {
    test_sequence(PROMOTION_FEN, 44);
}

#[test]
fn middlegame_pos() {
    test_sequence(MIDDELGAME_FEN, 46);
}

#[test]
fn illegal_ep_1_pos() {
    test_sequence(ILLEGAL_EP_1_FEN, 6);
}

#[test]
fn illegal_ep_2_pos() {
    test_sequence(ILLEGAL_EP_2_FEN, 7);
}

#[test]
fn ep_check_pos() {
    test_sequence(EP_CHECK_FEN, 15);
}

#[test]
fn short_castling_check_pos() {
    test_sequence(SHORT_CASTLING_CHECK_FEN, 15);
}

#[test]
fn long_castling_check_pos() {
    test_sequence(LONG_CASTLING_CHECK_FEN, 16);
}

#[test]
fn check_evasion_pos() {
    test_sequence(CHECK_EVASION_FEN, 2);
}

#[test]
fn check_pos() {
    test_sequence(CHECK_FEN, 7);
}

// Perft node counts are checked in tests/perft_tests.rs.

#[test]
#[ignore = "slow debug helper: ~119M nodes"]
fn perft_print_divide() {
    print_divide(STARTPOS_FEN, 6);
}

#[test]
fn manual_divide() {
    print_divide("8/8/3p4/1Pp4r/1K3R2/6k1/4P1P1/8 w - c6 0 3", 1);
}

#[test]
fn manual_sequence() {
    test_sequence("8/2p5/3p4/KPr5/1R3pPk/4P3/8/8 b - g3 0 2", 19);
}

fn test_sequence(fen: &str, expected_move_count: usize) {
    let mut engine = Engine::new();
    engine.set_position(fen, &NO_MOVES);
    let mut moves = MoveList { moves: [Move(0); 256], len: 0 };
    engine.get_legal_moves(&mut moves);

    if DEBUG {
        let board = engine.get_board();
        println!("{board}");
        for index in 0..moves.len {
            let uci = moves.moves[index].to_uci();
            println!("{uci} ");
        }
    }
    
    assert_eq!(moves.len, expected_move_count);
}

fn print_divide(fen: &str, depth: u32) {
    let ctx = Ctx::init();
    let results = perft_divide(&ctx, &mut Board::from_fen(fen), depth);
    let total: u64 = results.iter().map(|(_, c)| c).sum();

    for (mv_str, count) in &results {
        println!("{}: {}", mv_str, count);
    }
    println!("\nMoves: {}", results.len());
    println!("Total nodes: {}", total);
}