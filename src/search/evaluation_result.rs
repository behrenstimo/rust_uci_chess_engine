use crate::movegen::moves::Move;

pub struct EvaluationResult {
    pub best_move: Move,
    pub score: i32,
}
