use crate::board::Board;
use crate::movegen::generate_legal_moves;
use crate::movegen::moves::MoveList;
use crate::search::Search;
use crate::uci::GoParams;

pub struct Engine {
    board: Board,
    search: Search,
    // search_state, transposition table, options, etc. go here
}

pub struct SearchResult {
    pub best_move: String,
    pub ponder_move: Option<String>,
    pub score: i32,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            board: Board::startpos(),
            search: Search::init(),
        }
    }

    pub fn new_game(&mut self) {
        self.board = Board::startpos();
    }

    pub fn set_position(&mut self, fen: &str, moves: &[String]) {
        self.board = Board::from_fen(fen);
        for mv in moves {
            self.board.make_move_uci(mv);
            self.board.hash = self.board.calculate_hash();
        }
    }

    pub fn go(&mut self, params: GoParams) -> SearchResult {
        self.search.find_best_move(&mut self.board, &params)
    }

    pub fn stop(&mut self) {
        // signal search thread to stop, if running
    }

    pub fn ponder_hit(&mut self) {}

    pub fn set_option(&mut self, name: &str, value: Option<String>) {
        match name {
            "Hash" => { /* resize TT */ }
            "Threads" => { /* configure threads */ }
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
