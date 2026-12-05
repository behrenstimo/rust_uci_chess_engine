use chess_engine::{board::Board, evaluation::Evaluation};

fn eval(fen: &str) -> i32 {
    Evaluation::evaluate(&Board::from_fen(fen))
}

/// Mirrors a FEN vertically and swaps the colors (ignores castling/ep).
fn mirror(fen: &str) -> String {
    let mut parts = fen.split_whitespace();
    let ranks: Vec<String> = parts.next().unwrap().split('/').rev()
        .map(|r| r.chars().map(|c| if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() }).collect())
        .collect();
    let side = if parts.next().unwrap() == "w" { "b" } else { "w" };
    format!("{} {side} - - 0 1", ranks.join("/"))
}

#[test]
fn piece_square_tables_have_the_right_orientation() {
    // A central pawn on e4 is better than on e2 (PeSTO: +17 vs -15 in the middlegame).
    let e2 = eval("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1");
    let e4 = eval("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w - - 0 1");
    assert!(e4 > e2, "e4 {e4} <= e2 {e2}");

    // In the middlegame the white king belongs on its back rank (e1: +8), not on e8 (-56).
    let e1 = eval("rnbq1bnr/pppppppp/3k4/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1");
    let e8 = eval("rnbqKbnr/pppppppp/3k4/8/8/8/PPPPPPPP/RNBQ1BNR w - - 0 1");
    assert!(e1 > e8, "e1 {e1} <= e8 {e8}");
}

#[test]
fn evaluation_is_symmetric() {
    for fen in [
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b - - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    ] {
        assert_eq!(eval(fen), eval(&mirror(fen)), "{fen}");
    }
    assert_eq!(eval("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1"), 0);
}
