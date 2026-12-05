//! Tests for Board::make_move / unmake_move / make_move_uci / from_fen and for the
//! consistency between generate_legal_moves and generate_captures.

use chess_engine::{
    board::{castlingrights::CastlingRights, mailbox_color, mailbox_piece, Board},
    constants::*,
    context::Ctx,
    evaluation::Evaluation,
    movegen::{
        generate_captures, generate_legal_moves, is_attacked,
        moves::{Move, MoveList},
    },
};

const STARTPOS: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const POS3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const POS4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
const POS4_MIRRORED: &str = "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1";
const POS5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
const POS6: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";

// ── Helpers ───────────────────────────────────────────────────────────────────

fn legal_moves(ctx: &Ctx, board: &Board) -> Vec<Move> {
    let mut list = MoveList::default();
    generate_legal_moves(ctx, board, &mut list);
    list.moves[..list.len].to_vec()
}

fn find_move(ctx: &Ctx, board: &Board, uci: &str) -> Move {
    legal_moves(ctx, board)
        .into_iter()
        .find(|mv| mv.to_uci() == uci)
        .unwrap_or_else(|| panic!("move {uci} is not legal in\n{board}"))
}

fn play(ctx: &Ctx, board: &mut Board, uci_moves: &str) {
    for uci in uci_moves.split_whitespace() {
        let mv = find_move(ctx, board, uci);
        board.make_move(mv);
    }
}

fn king_sq(board: &Board, color: Color) -> usize {
    board.pieces[color][KING].trailing_zeros() as usize
}

/// Checks that all redundant board representations agree with each other.
fn assert_consistent(ctx: &Ctx, board: &Board) {
    let mut all = 0u64;
    for color in 0..2 {
        let mut color_bb = 0u64;
        for piece in 0..6 {
            let bb = board.pieces[color][piece];
            assert_eq!(all & bb, 0, "overlapping piece bitboards\n{board}");
            all |= bb;
            color_bb |= bb;
        }
        assert_eq!(board.by_color[color], color_bb, "by_color[{color}] out of sync\n{board}");
        assert_eq!(board.pieces[color][KING].count_ones(), 1, "king count\n{board}");
    }
    assert_eq!(board.occupied, all, "occupied out of sync\n{board}");

    for sq in 0..64 {
        let val = board.mailbox[sq];
        if val == EMPTY {
            assert_eq!(all & (1u64 << sq), 0, "mailbox empty but bitboard set on {sq}\n{board}");
        } else {
            let (c, p) = (mailbox_color(val), mailbox_piece(val));
            assert!(board.pieces[c][p] & (1u64 << sq) != 0, "mailbox/bitboard mismatch on {sq}\n{board}");
        }
    }

    assert_eq!(board.hash, board.calculate_hash(), "incremental hash differs\n{board}");
    assert_eq!(board.psqt, Evaluation::psqt(&board.pieces), "incremental evaluation differs\n{board}");
    assert_eq!(board.pawn_key, Board::calculate_pawn_key(&board.pieces), "pawn key differs\n{board}");

    // The side that just moved must not be in check.
    let them = board.side_to_move ^ 1;
    assert!(
        !is_attacked(ctx, board, king_sq(board, them), board.side_to_move, board.occupied),
        "side not to move is in check\n{board}"
    );
}

/// Walks the full move tree and validates make/unmake, hashing, the capture
/// generator and make_move_uci at every node.
fn validate_tree(ctx: &Ctx, board: &mut Board, depth: u32) -> u64 {
    assert_consistent(ctx, board);

    let moves = legal_moves(ctx, board);

    // generate_captures must produce exactly the captures of generate_legal_moves
    // (it is only used when not in check, but must be correct there).
    let in_check = is_attacked(ctx, board, king_sq(board, board.side_to_move), board.side_to_move ^ 1, board.occupied);
    if !in_check {
        let mut caps = MoveList::default();
        generate_captures(ctx, board, &mut caps);
        let mut got: Vec<u32> = caps.moves[..caps.len].iter().map(|m| m.0).collect();
        let mut want: Vec<u32> = moves.iter().filter(|m| m.is_capture()).map(|m| m.0).collect();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want, "generate_captures differs from legal captures\n{board}");
    }

    if depth == 0 {
        return 1;
    }

    let mut nodes = 0;
    for mv in moves {
        let before = board.clone();

        let mut via_uci = board.clone();
        via_uci.make_move_uci(&mv.to_uci());

        let state = board.make_move(mv);
        via_uci.hash = via_uci.calculate_hash();
        assert_eq!(*board, via_uci, "make_move_uci differs from make_move for {}\n{before}", mv.to_uci());

        nodes += validate_tree(ctx, board, depth - 1);

        board.unmake_move(mv, state);
        assert_eq!(*board, before, "unmake_move did not restore the board after {}", mv.to_uci());
    }
    nodes
}

// ── Tree validation ───────────────────────────────────────────────────────────

#[test]
fn make_unmake_tree_validation() {
    let ctx = Ctx::init();
    let cases: &[(&str, u32)] = &[
        (STARTPOS, 3),
        (KIWIPETE, 2),
        (POS3, 4),
        (POS4, 3),
        (POS4_MIRRORED, 3),
        (POS5, 2),
        (POS6, 2),
        ("8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1", 4),
        ("r3k2r/8/3Q4/8/8/5q2/8/R3K2R b KQkq - 0 1", 2),
        ("2K2r2/4P3/8/8/8/8/8/3k4 w - - 0 1", 4),
        ("8/8/1P2K3/8/2n5/1q6/8/5k2 b - - 0 1", 3),
        ("3k4/3p4/8/K1P4r/8/8/8/8 b - - 0 1", 4),
    ];
    for &(fen, depth) in cases {
        let mut board = Board::from_fen(fen);
        validate_tree(&ctx, &mut board, depth);
    }
}

// ── make_move details ─────────────────────────────────────────────────────────

#[test]
fn en_passant_square_only_set_when_capturable() {
    let ctx = Ctx::init();

    // No black pawn can capture on e3 -> no ep square.
    let mut board = Board::startpos();
    play(&ctx, &mut board, "e2e4");
    assert_eq!(board.en_passant, None);

    // Black pawn on d4 attacks e3 -> ep square must be set.
    let mut board = Board::from_fen("rnbqkbnr/ppp1pppp/8/8/3p4/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    play(&ctx, &mut board, "e2e4");
    assert_eq!(board.en_passant, Some(20)); // e3
    assert!(legal_moves(&ctx, &board).iter().any(|m| m.is_en_passant()));
}

#[test]
fn hash_ignores_uncapturable_en_passant_square() {
    let with_ep = Board::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    let without = Board::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
    assert_eq!(with_ep.en_passant, None);
    assert_eq!(with_ep.hash, without.hash);
}

#[test]
fn transposition_has_same_hash() {
    let ctx = Ctx::init();
    let mut a = Board::startpos();
    let mut b = Board::startpos();
    play(&ctx, &mut a, "g1f3 g8f6 b1c3 b8c6 e2e4");
    play(&ctx, &mut b, "b1c3 b8c6 g1f3 g8f6 e2e4");
    assert_eq!(a.hash, b.hash);

    let mut c = Board::startpos();
    play(&ctx, &mut c, "g1f3 g8f6 f3g1 f6g8");
    assert_eq!(c.hash, Board::startpos().hash);
}

#[test]
fn halfmove_and_fullmove_counters() {
    let ctx = Ctx::init();
    let mut board = Board::startpos();
    play(&ctx, &mut board, "g1f3");
    assert_eq!((board.halfmove_clock, board.fullmove_number), (1, 1));
    play(&ctx, &mut board, "g8f6");
    assert_eq!((board.halfmove_clock, board.fullmove_number), (2, 2));
    play(&ctx, &mut board, "e2e4");
    assert_eq!((board.halfmove_clock, board.fullmove_number), (0, 2));
    play(&ctx, &mut board, "f6e4");
    assert_eq!((board.halfmove_clock, board.fullmove_number), (0, 3));
}

#[test]
fn castling_rights_are_updated() {
    let ctx = Ctx::init();
    const FEN: &str = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";

    // Rook captures rook in the corner: both queenside rights are lost.
    let mut board = Board::from_fen(FEN);
    play(&ctx, &mut board, "a1a8");
    assert_eq!(board.castling, CastlingRights(WHITE_KINGSIDE | BLACK_KINGSIDE));

    // King move: both own rights are lost.
    let mut board = Board::from_fen(FEN);
    play(&ctx, &mut board, "e1f1");
    assert_eq!(board.castling, CastlingRights(BLACK_KINGSIDE | BLACK_QUEENSIDE));

    // Castling: rook ends up on f8, black rights lost.
    let mut board = Board::from_fen(FEN);
    play(&ctx, &mut board, "a1b1 e8g8");
    assert_eq!(board.castling, CastlingRights(WHITE_KINGSIDE));
    assert_eq!(board.mailbox[61], (1 << 3) | ROOK as u8); // f8
    assert_eq!(board.mailbox[63], EMPTY); // h8
}

#[test]
fn promotions_place_correct_piece() {
    let ctx = Ctx::init();
    for (uci, piece) in [("a7b8q", QUEEN), ("a7b8r", ROOK), ("a7b8b", BISHOP), ("a7b8n", KNIGHT)] {
        let mut board = Board::from_fen("1r6/P7/8/8/8/8/8/4K2k w - - 0 1");
        let mv = find_move(&ctx, &board, uci);
        assert!(mv.is_promotion() && mv.is_capture());
        assert_eq!(mv.promoted(), piece);
        let before = board.clone();
        let state = board.make_move(mv);
        assert_eq!(board.mailbox[57], piece as u8); // b8, white
        assert_eq!(board.pieces[WHITE][PAWN], 0);
        assert_eq!(board.pieces[BLACK][ROOK], 0);
        assert_consistent(&ctx, &board);
        board.unmake_move(mv, state);
        assert_eq!(board, before);
    }
}

// ── FEN parsing ───────────────────────────────────────────────────────────────

#[test]
fn from_fen_startpos_equals_startpos() {
    assert_eq!(Board::from_fen(STARTPOS), Board::startpos());
}

#[test]
fn from_fen_drops_impossible_castling_rights() {
    // No rooks at all.
    let board = Board::from_fen("4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1");
    assert_eq!(board.castling, CastlingRights::NONE);

    // White king not on e1, black h8 rook missing.
    let board = Board::from_fen("r3k3/8/8/8/8/8/8/R4K1R w KQkq - 0 1");
    assert_eq!(board.castling, CastlingRights(BLACK_QUEENSIDE));
}

// ── Move encoding ─────────────────────────────────────────────────────────────

#[test]
fn move_encoding_roundtrip() {
    let mv = Move::new(12, 28, QUIET | DOUBLE_PUSH, 0);
    assert_eq!((mv.from(), mv.to()), (12, 28));
    assert!(mv.is_double_push() && !mv.is_capture() && !mv.is_promotion());
    assert_eq!(mv.to_uci(), "e2e4");

    let mv = Move::new(48, 57, CAPTURE | PROMOTE_KNIGHT, (1 << 3) | ROOK as u8);
    assert!(mv.is_capture() && mv.is_promotion() && !mv.is_en_passant());
    assert_eq!((mv.captured(), mv.promoted()), (ROOK, KNIGHT));
    assert_eq!(mv.to_uci(), "a7b8n");

    for (flag, piece, ch) in [
        (PROMOTE_QUEEN, QUEEN, 'q'),
        (PROMOTE_ROOK, ROOK, 'r'),
        (PROMOTE_BISHOP, BISHOP, 'b'),
        (PROMOTE_KNIGHT, KNIGHT, 'n'),
    ] {
        let mv = Move::new(52, 60, flag, 0);
        assert_eq!(mv.promoted(), piece);
        assert!(mv.to_uci().ends_with(ch));
    }

    let ep = Move::new(36, 43, CAPTURE | EN_PASSANT, PAWN as u8);
    assert!(ep.is_en_passant() && ep.is_capture());
    let castle = Move::new(4, 6, CASTLING, 0);
    assert!(castle.is_castling() && !castle.is_capture());
}

// ── Repetition / fifty-move rule ──────────────────────────────────────────────

#[test]
fn repetition_is_detected() {
    let ctx = Ctx::init();
    let mut board = Board::startpos();
    play(&ctx, &mut board, "g1f3 g8f6 f3g1");
    assert!(!board.is_repetition());
    play(&ctx, &mut board, "f6g8");
    assert!(board.is_repetition()); // start position again
    assert!(board.is_draw());

    // Unmaking a move restores the history.
    let mv = find_move(&ctx, &board, "b1c3");
    let state = board.make_move(mv);
    assert!(!board.is_repetition());
    board.unmake_move(mv, state);
    assert!(board.is_repetition());
    assert_eq!(board.history.len(), 4);
}

#[test]
fn repetition_after_pawn_move() {
    let ctx = Ctx::init();
    let mut board = Board::startpos();
    play(&ctx, &mut board, "e2e4 g8f6 g1f3");
    assert!(!board.is_repetition());
    // Knights go back: the position after 1.e4 (Black to move) repeats.
    play(&ctx, &mut board, "f6g8 f3g1");
    assert!(board.is_repetition());
    // Only the side to move matters as well: with White to move it is new.
    play(&ctx, &mut board, "b8c6");
    assert!(!board.is_repetition());
}

#[test]
fn uci_moves_fill_the_history() {
    let mut board = Board::startpos();
    for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
        board.make_move_uci(mv);
    }
    assert!(board.is_repetition());
}

#[test]
fn fifty_move_rule() {
    let board = Board::from_fen("8/8/8/4k3/8/8/8/R3K3 w - - 99 80");
    assert!(!board.is_draw());
    let board = Board::from_fen("8/8/8/4k3/8/8/8/R3K3 w - - 100 80");
    assert!(board.is_draw());
}

#[test]
fn search_repetition_needs_threefold_before_root() {
    let ctx = Ctx::init();
    let mut board = Board::startpos();
    play(&ctx, &mut board, "g1f3 g8f6 f3g1 f6g8");
    // Second occurrence of the start position, both in the game: no draw yet.
    let root = board.history.len();
    assert!(board.is_repetition());
    assert!(!board.is_search_repetition(root));

    // Repeated inside the search (after the root): draw.
    play(&ctx, &mut board, "b1c3 b8c6 c3b1 c6b8");
    assert!(board.is_search_repetition(root));

    // Third occurrence, root after it: draw by threefold repetition.
    assert!(board.is_search_repetition(board.history.len()));
}

#[test]
fn null_move_passes_the_turn() {
    let ctx = Ctx::init();
    let mut board = Board::startpos();
    // f7f5 leaves a capturable en passant square for the pawn on e5.
    play(&ctx, &mut board, "e2e4 d7d5 e4e5 f7f5");
    assert!(board.en_passant.is_some());
    let before = board.clone();

    let state = board.make_null_move();
    assert_eq!(board.side_to_move, BLACK);
    assert_eq!(board.en_passant, None);
    assert_eq!(board.hash, board.calculate_hash());
    assert!(!board.is_repetition());

    board.unmake_null_move(state);
    assert_eq!(board, before);
}
