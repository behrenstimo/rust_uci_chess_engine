use crate::{board::castlingrights::CastlingRights, evaluation::EvalScore};

#[derive(Clone, Copy)]
pub struct IrreversibleState {
    pub castling:       CastlingRights,
    pub en_passant:     Option<u8>,    
    pub halfmove_clock: u8,            
    pub hash:           u64,           
    pub pawn_key:       u64,
    pub psqt:           EvalScore,
}