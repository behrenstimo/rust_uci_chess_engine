use chess_engine::{engine::Engine, movegen::moves::{Move, MoveList}};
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

#[test]
fn perft_startpos() {
    let expected_nodes = vec![1, 20, 400, 8902, 197281, 4865609];//, 119060324, 3195901860];
    perft_sequence(STARTPOS_FEN, &expected_nodes);
}

#[test]
fn perft_1() {
    let expected_nodes = vec![1, 48, 2039, 97862, 4085603, 193690690];
    perft_sequence("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - ", &expected_nodes);
}

#[test]
fn perft_2() {
    let expected_nodes = vec![1, 14, 191, 2812, 43238, 674624, 11030083];//, 178633661, 3009794393];
    perft_sequence("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 ", &expected_nodes);
}

#[test]
fn perft_3() {
    let expected_nodes = vec![1, 6, 264, 9467, 422333, 15833292, 706045033];
    perft_sequence("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", &expected_nodes);
}

#[test]
fn perft_4() {
    let expected_nodes = vec![1, 44, 1486, 62379, 2103487, 89941194];
    perft_sequence("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8 ", &expected_nodes);
}

#[test]
fn perft_5() {
    let expected_nodes = vec![1, 46, 2079, 89890, 3894594, 164075551];
    perft_sequence("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10 ", &expected_nodes);
}

#[test]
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

fn perft_sequence(fen: &str, expected_nodes: &Vec<usize>) {
    let mut engine = Engine::new();
    engine.set_position(fen, &NO_MOVES);
    let depth = expected_nodes.capacity();
    let mut nodes = vec![0usize; depth];
    nodes[0] = 1;
    compute_nodes(&mut engine, 1, depth, &mut nodes);

    for i in 0..depth {
        assert_eq!(expected_nodes[i], nodes[i], "Perft mismatch at depth {}", i,);
    }
}

fn compute_nodes(engine: &mut Engine, depth: usize, max_depth: usize, nodes: &mut [usize]) {
    if depth >= max_depth {
        return;
    }

    let mut moves = MoveList {
        moves: [Move(0); 256],
        len: 0,
    };

    engine.get_legal_moves(&mut moves);

    for &mv in moves.moves[..moves.len].iter() {
        let saved = {
            let board = engine.get_board();
            board.make_move(mv)
        };

        nodes[depth] += 1;

        compute_nodes(
            engine,
            depth + 1,
            max_depth,
            nodes,
        );

        {
            let board = engine.get_board();
            board.unmake_move(mv, saved);
        }
    }
}

fn perft_divide(fen: &str, depth: usize) -> Vec<(String, usize)> {
    let mut engine = Engine::new();
    engine.set_position(fen, &NO_MOVES);

    let mut moves = MoveList {
        moves: [Move(0); 256],
        len: 0,
    };
    engine.get_legal_moves(&mut moves);

    let mut results = Vec::with_capacity(moves.len);

    for &mv in moves.moves[..moves.len].iter() {
        let saved = {
            let board = engine.get_board();
            board.make_move(mv)
        };

        let count = if depth > 1 {
            count_nodes(&mut engine, depth - 1)
        } else {
            1
        };

        {
            let board = engine.get_board();
            board.unmake_move(mv, saved);
        }

        results.push((move_to_uci(mv), count));
    }

    results
}

fn count_nodes(engine: &mut Engine, depth: usize) -> usize {
    if depth == 0 {
        return 1;
    }

    let mut moves = MoveList {
        moves: [Move(0); 256],
        len: 0,
    };
    engine.get_legal_moves(&mut moves);

    let mut total = 0;

    for &mv in moves.moves[..moves.len].iter() {
        let saved = {
            let board = engine.get_board();
            board.make_move(mv)
        };

        total += count_nodes(engine, depth - 1);

        {
            let board = engine.get_board();
            board.unmake_move(mv, saved);
        }
    }

    total
}

fn move_to_uci(mv: Move) -> String {
    let from = mv.from() as usize;
    let to = mv.to() as usize;

    let sq_to_str = |sq: usize| -> String {
        let file = (b'a' + (sq % 8) as u8) as char;
        let rank = (b'1' + (sq / 8) as u8) as char;
        format!("{}{}", file, rank)
    };

    let mut s = format!("{}{}", sq_to_str(from), sq_to_str(to));
    if mv.is_promotion() {
        s.push(match mv.promoted() {
            KNIGHT => 'n',
            BISHOP => 'b',
            ROOK => 'r',
            QUEEN => 'q',
            _ => ' ',
        });
    }
    s
}

fn print_divide(fen: &str, depth: usize) {
    let results = perft_divide(fen, depth);
    let total: usize = results.iter().map(|(_, c)| c).sum();

    for (mv_str, count) in &results {
        println!("{}: {}", mv_str, count);
    }
    println!("\nMoves: {}", results.len());
    println!("Total nodes: {}", total);
}