pub struct Zobrist {
    pub piece: [[[u64; 64]; 6]; 2],
    pub side: u64,
    pub castling: [u64; 16],
    pub ep_file: [u64; 8],
}

const fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);

    let mut z = *state;

    z = (z ^ (z >> 30))
        .wrapping_mul(0xBF58476D1CE4E5B9);

    z = (z ^ (z >> 27))
        .wrapping_mul(0x94D049BB133111EB);

    z ^ (z >> 31)
}

pub const fn generate_zobrist() -> Zobrist {
    let mut seed = 0x1234_5678_9ABC_DEF0u64;

    let mut piece = [[[0u64; 64]; 6]; 2];

    let mut color = 0;
    while color < 2 {
        let mut piece_type = 0;

        while piece_type < 6 {
            let mut sq = 0;

            while sq < 64 {
                piece[color][piece_type][sq] =
                    splitmix64(&mut seed);

                sq += 1;
            }

            piece_type += 1;
        }

        color += 1;
    }

    let side = splitmix64(&mut seed);

    let mut castling = [0u64; 16];

    let mut rights = 0;
    while rights < 16 {
        castling[rights] = splitmix64(&mut seed);
        rights += 1;
    }

    let mut ep_file = [0u64; 8];

    let mut file = 0;
    while file < 8 {
        ep_file[file] = splitmix64(&mut seed);
        file += 1;
    }

    Zobrist {
        piece,
        side,
        castling,
        ep_file,
    }
}