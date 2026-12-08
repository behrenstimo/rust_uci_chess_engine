use crate::{constants::*, uci::GoParams};

#[derive(Debug, Clone, Copy)]
pub struct TimeControl {
    pub remaining: u64,
    pub increment: u64,
    pub moves_to_go: Option<u64>,
}

/// Time reserved per move for GUI/communication delays (ms).
const MOVE_OVERHEAD: u64 = 20;

pub struct SearchLimits {
    /// Hard limit (ms): the running iteration is aborted.
    pub movetime: Option<u64>,
    /// Soft limit (ms): no new iteration is started after it.
    pub soft_time: Option<u64>,
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub mate: Option<u8>,

    pub infinite: bool,
}

impl SearchLimits {
    pub fn init(params: &GoParams, side_to_move: Color) -> Self {
        let time_control = match side_to_move {
            WHITE => params.wtime.map(|remaining| TimeControl {
                remaining,
                increment: params.winc.unwrap_or(0),
                moves_to_go: params.movestogo,
            }),

            BLACK => params.btime.map(|remaining| TimeControl {
                remaining,
                increment: params.binc.unwrap_or(0),
                moves_to_go: params.movestogo,
            }),

            _ => None,
        };

        let (movetime, soft_time) = match (params.movetime, time_control) {
            // Fixed time per move: use all of it.
            (Some(movetime), _) => (Some(movetime), None),
            (None, Some(tc)) => {
                let optimum = Self::calculate_time(tc);
                // Never use more than half of the remaining time on one move.
                let maximum = (tc.remaining / 2).saturating_sub(MOVE_OVERHEAD).max(1);
                let hard = (optimum * 3).min(maximum).max(1);
                // An iteration usually takes longer than all previous ones together, so a
                // new one is only started before 60% of the optimum. The search scales this
                // by how stable the best move and the score are (see Search::find_best_move).
                let soft = (optimum * 3 / 5).min(hard);
                (Some(hard), Some(soft))
            }
            (None, None) => (None, None),
        };

        SearchLimits {
            movetime,
            soft_time,
            depth: params.depth,
            nodes: params.nodes,
            mate: params.mate,
            infinite: params.infinite
        }
    }

    pub fn empty() -> Self {
        SearchLimits {
            movetime:
            Option::None,
            soft_time: None,
            depth: Option::None,
            nodes: Option::None,
            mate: Option::None,
            infinite: false
        }
    }

    fn calculate_time(tc: TimeControl) -> u64 {
        // Without "movestogo", plan for 20 more moves. Games usually last longer, but the
        // stability scaling stops most searches well before the optimum, and the share of
        // the shrinking clock gets smaller every move. In self-play 20 beat 30 by ~26 Elo
        // (800 games); 15 was no better than 20.
        let moves_to_go = tc.moves_to_go.unwrap_or(20);

        let base = tc.remaining / moves_to_go;
        let increment_bonus = tc.increment * 3 / 4;

        base + increment_bonus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(params: GoParams) -> SearchLimits {
        SearchLimits::init(&params, WHITE)
    }

    #[test]
    fn fixed_movetime_has_no_soft_limit() {
        let l = limits(GoParams { movetime: Some(500), wtime: Some(60_000), ..Default::default() });
        assert_eq!((l.movetime, l.soft_time), (Some(500), None));
    }

    #[test]
    fn clock_time_is_split_into_soft_and_hard_limit() {
        // 60 s / 20 moves = 3000 ms optimum.
        let l = limits(GoParams { wtime: Some(60_000), btime: Some(1), ..Default::default() });
        assert_eq!((l.soft_time, l.movetime), (Some(1_800), Some(9_000)));

        // Black's clock is used for Black.
        let l = SearchLimits::init(&GoParams { wtime: Some(1), btime: Some(60_000), ..Default::default() }, BLACK);
        assert_eq!(l.movetime, Some(9_000));
    }

    #[test]
    fn never_uses_more_than_half_the_remaining_time() {
        // Large increment, almost no time left.
        let l = limits(GoParams { wtime: Some(1_000), winc: Some(5_000), ..Default::default() });
        assert!(l.movetime.unwrap() <= 500 - MOVE_OVERHEAD);
        assert!(l.soft_time.unwrap() <= l.movetime.unwrap());

        let l = limits(GoParams { wtime: Some(10), ..Default::default() });
        assert_eq!(l.movetime, Some(1));
    }

    #[test]
    fn no_time_given() {
        let l = limits(GoParams { depth: Some(5), ..Default::default() });
        assert_eq!((l.movetime, l.soft_time, l.depth), (None, None, Some(5)));
    }
}
