use crate::board::Board;
use crate::context::Ctx;
use crate::movegen::generate_legal_moves;
use crate::movegen::moves::MoveList;
use crate::uci::GoParams;

pub struct Engine {
    board: Board,
    ctx: Ctx,
    // search_state, transposition table, options, etc. go here
}

pub struct SearchResult {
    pub best_move: String,
    pub ponder_move: Option<String>,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            board: Board::startpos(),
            ctx: Ctx::init(),
        }
    }

    pub fn new_game(&mut self) {
        self.board = Board::startpos();
    }

    pub fn set_position(&mut self, fen: &str, moves: &[String]) {
        self.board = Board::from_fen(fen);
        for mv in moves {
            self.board.make_move_uci(mv);
        }
    }

    pub fn go(&mut self, params: GoParams) -> SearchResult {
        // delegate to search module
        let best_move = crate::search::Search::find_best_move(&self.board, &params, &self.ctx);
        SearchResult { best_move, ponder_move: None }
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
        generate_legal_moves(&self.ctx, &self.board, moves);
    }
}