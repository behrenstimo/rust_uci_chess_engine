use std::sync::LazyLock;

use chess_engine::{board::Board, context::Ctx, evaluation::{EvalScore, Evaluation, FULL_SCALE, PARAMS, PawnTable}};

static CTX: LazyLock<Ctx> = LazyLock::new(Ctx::init);

fn eval(fen: &str) -> i32 {
    Evaluation::evaluate(&CTX, &Board::from_fen(fen), &mut PawnTable::new())
}

/// Positions with all kinds of features: openings, middlegames, endgames, passed and
/// isolated pawns, open files, exposed kings, bishop pairs, opposite-colored bishops.
const POSITIONS: &[&str] = &[
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "r1bq1rk1/pp2bppp/2n1pn2/2pp4/3P4/2PBPN2/PP1N1PPP/R2QK2R w KQ - 0 8",
    "6k1/6p1/8/6KQ/1r6/q2b4/8/8 w - - 0 1",
    "8/8/8/4k3/8/8/2R5/4K3 w - - 0 1",
    "2r3k1/1p3pp1/p3p2p/3pP3/P2P4/1P3N2/5PPP/2R3K1 b - - 0 25",
    "r1b2rk1/2q1bppp/p2p1n2/np2p3/3PP3/5N1P/PPBN1PP1/R1BQR1K1 w - - 0 13",
    "8/5pk1/6p1/3B4/1b6/6P1/5PK1/8 w - - 0 40",
    "4k3/8/8/8/8/8/8/4KBN1 w - - 0 1",
    "8/8/4k3/8/2P5/1P6/P7/4K3 b - - 0 1",
    "r2qk2r/ppp2ppp/2n1b3/3pP3/1b1P4/2N2N2/PP3PPP/R2QKB1R w KQkq - 0 9",
    "3r2k1/5ppp/8/8/8/8/1Q3PPP/6K1 w - - 0 30",
    "1k6/1pp5/8/8/8/8/5PP1/6K1 w - - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
];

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
    // A central pawn on e4 is better than on e2.
    let e2 = eval("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1");
    let e4 = eval("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w - - 0 1");
    assert!(e4 > e2, "e4 {e4} <= e2 {e2}");

    // In the middlegame the white king belongs on its back rank, not on e8.
    let e1 = eval("rnbq1bnr/pppppppp/3k4/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1");
    let e8 = eval("rnbqKbnr/pppppppp/3k4/8/8/8/PPPPPPPP/RNBQ1BNR w - - 0 1");
    assert!(e1 > e8, "e1 {e1} <= e8 {e8}");
}

#[test]
fn evaluation_is_symmetric() {
    for fen in POSITIONS {
        assert_eq!(eval(fen), eval(&mirror(fen)), "{fen}");
    }
}

/// The tuner relies on the evaluation being the sum of weight * count over the trace.
#[test]
fn trace_reproduces_the_evaluation() {
    for fen in POSITIONS {
        let board = Board::from_fen(fen);
        let traced = Evaluation::trace(&CTX, &board);

        let (mut mg, mut eg) = (0, 0);
        for (weight, &count) in PARAMS.as_slice().iter().zip(traced.trace.as_slice()) {
            mg += weight.mg * count as i32;
            eg += weight.eg * count as i32;
        }
        let expected = Evaluation::taper(EvalScore { mg, eg }, traced.phase, traced.scale);
        assert_eq!(traced.score, expected, "{fen}");

        let from_white = if board.side_to_move == 0 { eval(fen) } else { -eval(fen) };
        assert_eq!(traced.score, from_white, "{fen}");
    }
}

#[test]
fn pawn_structure_is_recognized() {
    // White: b2+b3 doubled and isolated, e4 isolated and passed, g2+h3 connected and passed.
    // Black: a7 isolated, not passed (b2/b3 are in front of it).
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/p7/8/8/4P3/1P5P/1P4P1/4K3 w - - 0 1")).trace;
    assert_eq!(t.isolated_pawn, 3 - 1);
    assert_eq!(t.doubled_pawn, 1);
    assert_eq!(t.connected_pawn, [0, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(t.passed_pawn, [0, 1, 1, 1, 0, 0, 0, 0]);
    // e4: the square in front (e5) is 4 squares from the white king (e1), 3 from the black one (e8).
    assert_eq!(t.passed_own_king_distance[3], 4);
    assert_eq!(t.passed_enemy_king_distance[3], 3);
}

#[test]
fn piece_activity_is_recognized() {
    // White rooks: a1 on a half-open file (black pawn a7), h1 on an open file; two bishops.
    // The black rook a8 stands behind its own pawn.
    let t = Evaluation::trace(&CTX, &Board::from_fen("r3k3/p7/8/8/8/8/8/R1B1KB1R w - - 0 1")).trace;
    assert_eq!((t.rook_open_file, t.rook_semi_open_file, t.bishop_pair), (1, 1, 1));

    // Knight d4: of its 8 squares, f5 is attacked by the pawn e6 (e6 itself counts).
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/4p3/8/3N4/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.knight_mobility[7], 1);
    assert_eq!(t.knight_mobility.iter().map(|&n| n.abs()).sum::<i16>(), 1);
}

#[test]
fn king_safety_is_recognized() {
    // Knight g5 and queen h5 both hit f7 and h7 next to the black king.
    let t = Evaluation::trace(&CTX, &Board::from_fen("6k1/5ppp/8/6NQ/8/8/5PPP/6K1 w - - 0 1")).trace;
    assert_eq!(t.king_zone_attack, [0, 2, 0, 0, 2, 0]);
    assert_eq!((t.pawn_shield, t.king_open_file), ([0, 0], 0));

    // Without the knight a single attacker does not count. Without g2 the white king
    // stands on a file without own pawns and has one shield pawn less.
    let t = Evaluation::trace(&CTX, &Board::from_fen("6k1/5ppp/8/7Q/8/8/5P1P/6K1 w - - 0 1")).trace;
    assert_eq!(t.king_zone_attack, [0; 6]);
    assert_eq!((t.pawn_shield, t.king_open_file), ([-1, 0], 1));
}

#[test]
fn drawish_endgames_are_scaled_down() {
    let scale = |fen: &str| Evaluation::trace(&CTX, &Board::from_fen(fen)).scale;
    // Cannot force mate.
    assert_eq!(scale("8/8/4k3/8/8/8/8/4KB2 w - - 0 1"), 0);
    assert_eq!(scale("8/8/4k3/8/8/8/8/3NKN2 w - - 0 1"), 0);
    assert_eq!(eval("8/8/4k3/8/8/8/8/3NKN2 w - - 0 1"), 0);
    // Rook against bishop.
    assert_eq!(scale("8/8/4k3/4b3/8/8/8/3RK3 w - - 0 1"), FULL_SCALE / 8);
    // Opposite-colored bishops (e6 light, c3 dark) with an extra pawn.
    assert_eq!(scale("8/5k2/4b1p1/8/2P5/1PB5/5K2/8 w - - 0 1"), FULL_SCALE / 2);
    // Same-colored bishops, and normal positions, are not scaled.
    assert_eq!(scale("8/5k2/3b2p1/8/2P5/1PB5/5K2/8 w - - 0 1"), FULL_SCALE);
    assert_eq!(scale("8/8/4k3/8/8/8/8/3QK3 w - - 0 1"), FULL_SCALE);
    assert_eq!(scale("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"), FULL_SCALE);
}

#[test]
fn pawn_table_gives_the_same_evaluation() {
    let mut table = PawnTable::new();
    for _ in 0..2 {
        for fen in POSITIONS {
            let board = Board::from_fen(fen);
            let cached = Evaluation::evaluate(&CTX, &board, &mut table);
            assert_eq!(cached, eval(fen), "{fen}");
        }
    }
}

#[test]
fn threats_are_recognized() {
    // The pawn e4 attacks the knight d5, which nothing defends.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/3n4/4P3/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.threat_by_pawn, [0, 1, 0, 0, 0, 0]);
    assert_eq!(t.hanging_piece, 1);

    // The knight f5 attacks the rook d6 and the bishop e7 (defended by the king).
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/4b3/3r4/5N2/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.threat_by_minor, [0, 0, 1, 1, 0, 0]);

    // The queen d1 can check the king e8 safely from e2, h5 and a4; d8 is covered by the king.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/8/8/8/8/3QK3 w - - 0 1")).trace;
    assert_eq!(t.safe_check, [0, 0, 0, 0, 3, 0]);
}

#[test]
fn blocked_passed_pawn_is_recognized() {
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/4n3/4P3/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.passed_blocked[4], 1);
}

#[test]
fn outposts_are_recognized() {
    // The knight d5 is protected by e4 and no black pawn can attack it.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/3N4/4P3/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.knight_outpost, 1);
    // c7-c6 would drive it away.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/2p5/8/3N4/4P3/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.knight_outpost, 0);
    // The same for Black: knight d4 protected by e5.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/4p3/3n4/8/8/4K3 b - - 0 1")).trace;
    assert_eq!(t.knight_outpost, -1);
}

#[test]
fn piece_placement_terms_are_recognized() {
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/8/8/4P3/4N3/4K3 w - - 0 1")).trace;
    assert_eq!(t.minor_behind_pawn, 1);

    // The dark-squared bishop c1 with pawns on a2 (light) and b2 (dark).
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/8/8/8/PP6/2B1K3 w - - 0 1")).trace;
    assert_eq!(t.bishop_pawns, 1);

    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/R7/8/8/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.rook_on_seventh, 1);
    let t = Evaluation::trace(&CTX, &Board::from_fen("8/R7/4k3/8/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.rook_on_seventh, 0);
}

#[test]
fn backward_pawn_is_recognized() {
    // d3 has no pawn beside or behind it on c/e, and c5 controls d4. e4 is supported by d3.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/2p5/4P3/3P4/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.backward_pawn, 1);
    // Without c5, d3-d4 is possible.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/8/4P3/3P4/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.backward_pawn, 0);
}

#[test]
fn pawn_push_threat_is_recognized() {
    // e2-e3 would attack the knight d4.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/8/3n4/8/4P3/4K3 w - - 0 1")).trace;
    assert_eq!(t.threat_by_pawn_push, 1);
    // e3 is covered by the bishop and not defended.
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/7b/8/3n4/8/4P3/7K w - - 0 1")).trace;
    assert_eq!(t.threat_by_pawn_push, 0);
}

#[test]
fn free_passed_pawn_is_recognized() {
    let t = Evaluation::trace(&CTX, &Board::from_fen("4k3/8/8/4P3/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.passed_free[4], 1);
    // e6 is covered by the king.
    let t = Evaluation::trace(&CTX, &Board::from_fen("8/4k3/8/4P3/8/8/8/4K3 w - - 0 1")).trace;
    assert_eq!(t.passed_free[4], 0);
}
