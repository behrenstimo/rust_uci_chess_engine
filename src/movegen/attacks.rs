pub const KNIGHT_ATTACKS: [u64; 64] = generate_knight_attacks();
pub const KING_ATTACKS: [u64; 64] = generate_king_attacks();
pub const WHITE_PAWN_ATTACKS: [u64; 64] = generate_white_pawn_attacks();
pub const BLACK_PAWN_ATTACKS: [u64; 64] = generate_black_pawn_attacks();
pub const PAWN_ATTACKS: [[u64; 64]; 2] = [WHITE_PAWN_ATTACKS, BLACK_PAWN_ATTACKS];

const fn generate_knight_attacks() -> [u64; 64] {
    let mut table = [0; 64];
    let mut square = 0;

    while square < 64 {
        table[square] = knight_attacks(square as u8);
        square += 1;
    }

    table
}

const fn knight_attacks(square: u8) -> u64 {
    let rank = (square / 8) as i8;
    let file = (square % 8) as i8;

    let mut attacks = 0u64;

    const OFFSETS: [(i8, i8); 8] = [
        ( 1,  2),
        ( 2,  1),
        ( 2, -1),
        ( 1, -2),
        (-1, -2),
        (-2, -1),
        (-2,  1),
        (-1,  2),
    ];

    let mut i = 0;
    while i < 8 {
        let r = rank + OFFSETS[i].1;
        let f = file + OFFSETS[i].0;

        if r >= 0 && r < 8 && f >= 0 && f < 8 {
            attacks |= 1u64 << ((r as u8 * 8) + f as u8);
        }

        i += 1;
    }

    attacks
}

const fn generate_king_attacks() -> [u64; 64] {
    let mut table = [0; 64];
    let mut square = 0;

    while square < 64 {
        table[square] = king_attacks(square as u8);
        square += 1;
    }

    table
}

const fn king_attacks(square: u8) -> u64 {
    let rank = (square / 8) as i8;
    let file = (square % 8) as i8;

    let mut attacks = 0u64;

    const OFFSETS: [(i8, i8); 8] = [
        (-1, -1),
        (-1,  0),
        (-1,  1),
        ( 0, -1),
        ( 0,  1),
        ( 1, -1),
        ( 1,  0),
        ( 1,  1),
    ];

    let mut i = 0;
    while i < 8 {
        let r = rank + OFFSETS[i].1;
        let f = file + OFFSETS[i].0;

        if r >= 0 && r < 8 && f >= 0 && f < 8 {
            attacks |= 1u64 << ((r as u8 * 8) + f as u8);
        }

        i += 1;
    }

    attacks
}

const fn generate_white_pawn_attacks() -> [u64; 64] {
    let mut table = [0; 64];
    let mut square = 0;

    while square < 64 {
        let rank = (square / 8) as i8;
        let file = (square % 8) as i8;

        if rank < 7 {
            if file > 0 {
                table[square] |= 1u64 << (((rank + 1) as u8 * 8) + (file - 1) as u8);
            }
            if file < 7 {
                table[square] |= 1u64 << (((rank + 1) as u8 * 8) + (file + 1) as u8);
            }
        }

        square += 1;
    }

    table
}

const fn generate_black_pawn_attacks() -> [u64; 64] {
    let mut table = [0; 64];
    let mut square = 0;

    while square < 64 {
        let rank = (square / 8) as i8;
        let file = (square % 8) as i8;

        if rank > 0 {
            if file > 0 {
                table[square] |= 1u64 << (((rank - 1) as u8 * 8) + (file - 1) as u8);
            }
            if file < 7 {
                table[square] |= 1u64 << (((rank - 1) as u8 * 8) + (file + 1) as u8);
            }
        }

        square += 1;
    }

    table
}