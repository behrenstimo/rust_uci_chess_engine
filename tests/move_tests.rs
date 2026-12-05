use chess_engine::{board::{castlingrights::CastlingRights}, constants::Color, engine::{Engine}, movegen::moves::{Move, MoveList}};
pub use chess_engine::uci;
use rand::Rng;

const STARTPOS_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const PROMOTION_FEN: &str = "8/P7/8/8/8/8/8/4K2k w - - 0 1";
const PROMOTION_CAPTURE_FEN: &str = "1r6/P7/8/8/8/8/8/4K2k w - - 0 1";
const NO_MOVES: Vec<String> = Vec::new();

#[test]
fn normal_moves() {
    test_sequence(STARTPOS_FEN, &["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "g8f6", "e1g1"],);
}

#[test]
fn double_pawn_pushes() {
    test_sequence(STARTPOS_FEN, &["e2e4", "e7e5", "g1f3", "b8c6", "d2d4", "e5d4"]);
}

#[test]
fn kingside_castling() {
    test_sequence(STARTPOS_FEN, &["e2e4", "e7e5", "g1f3", "g8f6", "f1e2", "f8e7", "e1g1", "e8g8"]);
}

#[test]
fn queenside_castling() {
    test_sequence(STARTPOS_FEN, &["d2d4", "d7d5", "c1f4", "c8f5", "b1c3", "b8c6", "d1d2", "d8d7", "e1c1", "e8c8"]);
}

#[test]
fn en_passant() {
    test_sequence(STARTPOS_FEN, &["e2e4", "a7a6", "e4e5", "d7d5", "e5d6"]);
}

#[test]
fn promotion() {
    test_sequence(PROMOTION_FEN, &["a7a8q"]);
    test_sequence(PROMOTION_FEN, &["a7a8r"]);
    test_sequence(PROMOTION_FEN, &["a7a8b"]);
    test_sequence(PROMOTION_FEN, &["a7a8n"]);
}

#[test]
fn promotion_capture() {
    test_sequence(PROMOTION_CAPTURE_FEN, &["a7b8q"]);
    test_sequence(PROMOTION_CAPTURE_FEN, &["a7b8r"]);
    test_sequence(PROMOTION_CAPTURE_FEN, &["a7b8b"]);
    test_sequence(PROMOTION_CAPTURE_FEN, &["a7b8n"]);
}

#[test]
fn random_moves() {
    let mut engine = Engine::new();
    for _i in 0..100 {
        random_move_sequence(&mut engine, STARTPOS_FEN, 100);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BoardState {
    pieces: [[u64; 6]; 2],
    occupied: u64,
    by_color: [u64; 2],
    mailbox: [u8; 64],
    side_to_move: Color,
    castling: CastlingRights,
    en_passant: Option<u8>,
    halfmove_clock: u8,
    fullmove_number: u16,
    hash: u64,
}

fn snapshot(board: &chess_engine::board::Board) -> BoardState {
    BoardState {
        pieces: board.pieces,
        occupied: board.occupied,
        by_color: board.by_color,
        mailbox: board.mailbox,
        side_to_move: board.side_to_move,
        castling: board.castling,
        en_passant: board.en_passant,
        halfmove_clock: board.halfmove_clock,
        fullmove_number: board.fullmove_number,
        hash: board.hash,
    }
}

fn test_sequence(fen: &str, uci_moves: &[&str]) {
    let mut engine = Engine::new();
    engine.set_position(fen, &NO_MOVES);

    let mut irreversible_states = Vec::with_capacity(uci_moves.len());
    let mut snapshots = Vec::with_capacity(uci_moves.len());
    let mut moves = Vec::with_capacity(uci_moves.len());

    for &uci in uci_moves {
        // Generate legal moves while we have a mutable borrow of engine.
        let mv = {
            let move_list = &mut MoveList {
                moves: [Move(0); 256],
                len: 0,
            };

            engine.get_legal_moves(move_list);

            move_list.moves[..move_list.len]
                .iter()
                .copied()
                .find(|mv| mv.to_uci() == uci)
                .unwrap_or_else(|| {
                    panic!("Move {uci} not found")
                })
        };

        // The MoveList borrow is now gone, so we can borrow the board.
        let board = engine.get_board();

        snapshots.push(snapshot(board));
        irreversible_states.push(board.make_move(mv));
        moves.push(mv);
    }

    // Only borrow the board here, after we're finished using engine
    // for move generation.
    let board = engine.get_board();

    for i in (0..moves.len()).rev() {
        board.unmake_move(
            moves[i],
            irreversible_states[i],
        );

        assert_eq!(
            snapshot(board),
            snapshots[i],
            "Board mismatch after unmaking move {} ({})",
            i,
            moves[i].to_uci(),
        );
    }
}

fn random_move_sequence(engine: &mut Engine, fen: &str, depth: usize) {
    engine.set_position(fen, &NO_MOVES);

    let mut irreversible_states = Vec::with_capacity(depth);
    let mut snapshots = Vec::with_capacity(depth);
    let mut moves = Vec::with_capacity(depth);

    for i in 0..depth {
        let move_list = &mut MoveList {moves: [Move(0); 256], len: 0};
        engine.get_legal_moves(move_list);
        let board = engine.get_board();
        snapshots.push(snapshot(board));

        if move_list.len == 0 {
            break;
        }

        let mv = move_list.moves[rand::rng().random_range(0..move_list.len)];
        irreversible_states.push(board.make_move(mv));
        moves.push(mv);

        assert_eq!(board.hash, board.calculate_hash(), "Hash mismatch after making {}", mv.to_uci());
    }

    let board = engine.get_board();

    for i in (0..moves.len()).rev() {
        board.unmake_move(
            moves[i],
            irreversible_states[i],
        );

        assert_eq!(
            snapshot(board),
            snapshots[i],
            "Board mismatch after unmaking move {} ({})",
            i,
            moves[i].to_uci(),
        );
    }
}