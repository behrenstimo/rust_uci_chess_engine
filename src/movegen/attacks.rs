pub const KNIGHT_ATTACKS: [u64; 64] = generate_knight_attacks();
pub const KING_ATTACKS: [u64; 64] = generate_king_attacks();
pub const WHITE_PAWN_ATTACKS: [u64; 64] = generate_white_pawn_attacks();
pub const BLACK_PAWN_ATTACKS: [u64; 64] = generate_black_pawn_attacks();
pub const PAWN_ATTACKS: [[u64; 64]; 2] = [WHITE_PAWN_ATTACKS, BLACK_PAWN_ATTACKS];
pub const BETWEEN: [[u64; 64]; 64] = generate_between();
pub const LINE: [[u64; 64]; 64] = generate_line();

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

const fn generate_between() -> [[u64; 64]; 64] {
    let mut table = [[0u64; 64]; 64];

    let mut a = 0;
    while a < 64 {
        let mut b = 0;

        while b < 64 {
            table[a][b] = between_squares(a, b);
            b += 1;
        }

        a += 1;
    }

    table
}

const fn between_squares(a: usize, b: usize) -> u64 {
    let af = a % 8;
    let ar = a / 8;

    let bf = b % 8;
    let br = b / 8;

    let df = bf as isize - af as isize;
    let dr = br as isize - ar as isize;

    // Not aligned on a rank, file, or diagonal.
    if df != 0 && dr != 0 && df.abs() != dr.abs() {
        return 0;
    }

    // Same square.
    if df == 0 && dr == 0 {
        return 0;
    }

    let step_file = df.signum();
    let step_rank = dr.signum();

    let mut file = af as isize + step_file;
    let mut rank = ar as isize + step_rank;

    let mut result = 0u64;

    while file != bf as isize || rank != br as isize {
        let square = (rank * 8 + file) as usize;
        result |= 1u64 << square;

        file += step_file;
        rank += step_rank;
    }

    result
}

pub const fn generate_line() -> [[u64; 64]; 64] {
    let mut table = [[0u64; 64]; 64];

    let mut a = 0;

    while a < 64 {
        let mut b = 0;

        while b < 64 {
            if a != b {
                let af = (a % 8) as i32;
                let ar = (a / 8) as i32;

                let bf = (b % 8) as i32;
                let br = (b / 8) as i32;

                let df = bf - af;
                let dr = br - ar;

                let mut step_file = 0;
                let mut step_rank = 0;

                // Same file
                if df == 0 {
                    step_rank = 1;
                }
                // Same rank
                else if dr == 0 {
                    step_file = 1;
                }
                // Same diagonal
                else if abs_i32(df) == abs_i32(dr) {
                    step_file = 1;

                    if df.signum() == dr.signum() {
                        step_rank = 1;
                    } else {
                        step_rank = -1;
                    }
                }

                // Aligned
                if step_file != 0 || step_rank != 0 {
                    let mut line = 0u64;

                    /*
                     * Start from `a` and walk backwards until we reach
                     * the edge of the board.
                     */
                    let mut file = af;
                    let mut rank = ar;

                    while is_on_board(
                        file - step_file,
                        rank - step_rank,
                    ) {
                        file -= step_file;
                        rank -= step_rank;
                    }

                    /*
                     * Now walk across the entire line.
                     */
                    while is_on_board(file, rank) {
                        let sq = (rank * 8 + file) as usize;

                        line |= 1u64 << sq;

                        file += step_file;
                        rank += step_rank;
                    }

                    table[a][b] = line;
                }
            }

            b += 1;
        }

        a += 1;
    }

    table
}

const fn abs_i32(x: i32) -> i32 {
    if x < 0 {
        -x
    } else {
        x
    }
}

const fn is_on_board(file: i32, rank: i32) -> bool {
    file >= 0 && file < 8 && rank >= 0 && rank < 8
}