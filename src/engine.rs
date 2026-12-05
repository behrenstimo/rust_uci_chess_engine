use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::Instant;

use crate::board::Board;
use crate::book::OpeningBook;
use crate::movegen::generate_legal_moves;
use crate::movegen::moves::MoveList;
use crate::search::Search;
use crate::uci::GoParams;

pub struct Engine {
    board: Board,
    search: Search,
    book: OpeningBook,
    /// UCI option `OwnBook`: play moves from the built-in opening book.
    own_book: bool,
}

pub struct SearchResult {
    pub best_move: String,
    pub ponder_move: Option<String>,
    pub score: i32,
    pub nodes: u64,
}

/// Positions of the `bench` command (searched with a cleared TT, so the node count is deterministic).
const BENCH_POSITIONS: &[&str] = &[
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "r1bq1rk1/pp2bppp/2n1pn2/2pp4/3P4/2PBPN2/PP1N1PPP/R2QK2R w KQ - 0 8",
    "6k1/6p1/8/6KQ/1r6/q2b4/8/8 w - - 0 1",
    "8/8/8/4k3/8/8/2R5/4K3 w - - 0 1",
];

pub const BENCH_DEPTH: u32 = 6;

const SEARCH_STACK_SIZE: usize = 64 * 1024 * 1024;

pub struct BenchResult {
    pub nodes: u64,
    pub millis: u64,
}

impl Engine {
    pub fn new() -> Self {
        let search = Search::init();
        Self {
            board: Board::startpos(),
            book: OpeningBook::new(&search.ctx),
            search,
            own_book: true,
        }
    }

    pub fn new_game(&mut self) {
        self.board = Board::startpos();
        self.search.clear();
    }

    pub fn set_position(&mut self, fen: &str, moves: &[String]) {
        self.board = Board::from_fen(fen);
        for mv in moves {
            self.board.make_move_uci(mv);
            self.board.hash = self.board.calculate_hash();
        }
    }

    /// Plays a book move if there is one, otherwise searches.
    /// `go infinite` (analysis) always searches.
    pub fn go(&mut self, params: GoParams) -> SearchResult {
        if self.own_book && !params.infinite {
            if let Some(mv) = self.book.pick(&self.search.ctx, &self.board) {
                return SearchResult { best_move: mv.to_uci(), ponder_move: None, score: 0, nodes: 0 };
            }
        }
        self.search_position(params)
    }

    /// Searches on a separate thread: the recursion (up to MAX_PLY plies with a
    /// MovePicker per node) needs more stack than the 1 MB main thread on Windows has.
    fn search_position(&mut self, params: GoParams) -> SearchResult {
        let (search, board) = (&mut self.search, &mut self.board);
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name("search".into())
                .stack_size(SEARCH_STACK_SIZE)
                .spawn_scoped(scope, move || search.find_best_move(board, &params))
                .expect("failed to start the search thread")
                .join()
                .expect("search thread panicked")
        })
    }

    pub fn stop(&mut self) {
        self.search.stop.store(true, Ordering::Relaxed);
    }

    /// Flag that ends a running search when set. `go` does not reset it;
    /// the UCI loop clears it when it starts a search.
    pub fn stop_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.search.stop)
    }

    /// Searches a fixed set of positions to a fixed depth.
    pub fn bench(&mut self, depth: u32) -> BenchResult {
        let print_info = self.search.print_info;
        self.search.print_info = false;

        let start = Instant::now();
        let mut nodes = 0;
        for fen in BENCH_POSITIONS {
            self.search.clear();
            self.set_position(fen, &[]);
            nodes += self.search_position(GoParams { depth: Some(depth), ..Default::default() }).nodes;
        }

        self.search.print_info = print_info;
        self.search.clear();
        BenchResult { nodes, millis: start.elapsed().as_millis() as u64 }
    }

    pub fn ponder_hit(&mut self) {}

    /// Option names are case-insensitive (UCI).
    pub fn set_option(&mut self, name: &str, value: Option<String>) {
        match name.to_ascii_lowercase().as_str() {
            "ownbook" => {
                if let Some(value) = value {
                    self.own_book = value.eq_ignore_ascii_case("true");
                }
            }
            "hash" => { /* resize TT */ }
            "threads" => { /* configure threads */ }
            _ => {}
        }
    }

    pub fn get_board(&mut self) -> &mut Board {
        &mut self.board
    }

    pub fn get_legal_moves(&mut self, moves: &mut MoveList) {
        generate_legal_moves(&self.search.ctx, &self.board, moves);
    }
}
