use crate::movegen::{FILE_A, FILE_H, RANK_1, RANK_8};

const ROOK_MAGICS: [u64; 64] = [
    0x8a80104000800020, 0x140002000100040,  0x2801880a0017001,  0x100081001000420,
    0x200020010080420,  0x3001c0002010008,  0x8480008002000100, 0x2080088004402900,
    0x800098204000,     0x2024401000200040, 0x100802000801000,  0x120800800801000,
    0x208808088000400,  0x2802200800400,    0x2200800100020080, 0x801000060821100,
    0x80044006422000,   0x100808020004000,  0x12108a0010204200, 0x140848010000802,
    0x481828014002800,  0x8094004002004100, 0x4010040010010802, 0x20008806104,
    0x100400080208000,  0x2040002120081000, 0x21200680100081,   0x20100080080080,
    0x2000a00200410,    0x20080800400,      0x80088400100102,   0x80004600042881,
    0x4040008040800020, 0x440003000200801,  0x4200011004500,    0x188020010100100,
    0x14800401802800,   0x2080040080800200, 0x124080204001001,  0x200046502000484,
    0x480400080088020,  0x1000422010034000, 0x30200100110040,   0x100021010009,
    0x2002080100110004, 0x202008004008002,  0x20020004010100,   0x2048440040820001,
    0x101002200408200,  0x40802000401080,   0x4008142004410100, 0x2060820c0120200,
    0x1001004080100,    0x20c020080040080,  0x2935610830022400, 0x44440041009200,
    0x280001040802101,  0x2100190040002085, 0x80c0084100102001, 0x4024081001000421,
    0x20030a0244872,    0x12001008414402,   0x2006104900a0804,  0x1004081002402,
];

const BISHOP_MAGICS: [u64; 64] = [
    0x40040844404084,   0x2004208a004208,   0x10190041080202,   0x108060845042010,
    0x581104180800210,  0x2112080446200010, 0x1080820820060210, 0x3c0808410220200,
    0x4050404440404,    0x21001420088,      0x24d0080801082102, 0x1020a0a020400,
    0x40308200402,      0x4011002100800,    0x401484104104005,  0x801010402020200,
    0x400210c3880100,   0x404022024108200,  0x810018200204102,  0x4002801a02003,
    0x85040820080400,   0x810102c808880400, 0xe900410884800,    0x8002020480840102,
    0x220200865090201,  0x2010100a02021202, 0x152048408022401,  0x20080002081110,
    0x4001001021004000, 0x800040400a011002, 0xe4004081011002,   0x1c004001012080,
    0x8004200962a00220, 0x8422100208500202, 0x2000402200300c08, 0x8646020080080080,
    0x80020a0200100808, 0x2010004880111000, 0x623000a080011400, 0x42008c0340209202,
    0x209188240001000,  0x400408a884001800, 0x110400a6080400,   0x1840060a44020800,
    0x90080104000041,   0x201011000808101,  0x1a2208080504f080, 0x8012020600211212,
    0x500861011240000,  0x180806108200800,  0x4000020e01040044, 0x300000261044000a,
    0x802241102020002,  0x20906061210001,   0x5a84841004010310, 0x4010801011c04,
    0xa010109502200,    0x4a02012000,       0x500201010098b028, 0x8040002811040900,
    0x28000010020204,   0x6000020202d0240,  0x8918844842082200, 0x4010011029020020,
];

const ROOK_INDEX_BITS: [u32; 64] = [
    12,11,11,11,11,11,11,12,
    11,10,10,10,10,10,10,11,
    11,10,10,10,10,10,10,11,
    11,10,10,10,10,10,10,11,
    11,10,10,10,10,10,10,11,
    11,10,10,10,10,10,10,11,
    11,10,10,10,10,10,10,11,
    12,11,11,11,11,11,11,12,
];

const BISHOP_INDEX_BITS: [u32; 64] = [
    6,5,5,5,5,5,5,6,
    5,5,5,5,5,5,5,5,
    5,5,7,7,7,7,5,5,
    5,5,7,9,9,7,5,5,
    5,5,7,9,9,7,5,5,
    5,5,7,7,7,7,5,5,
    5,5,5,5,5,5,5,5,
    6,5,5,5,5,5,5,6,
];

pub struct MagicEntry {
    pub mask:   u64,
    pub magic:  u64,
    pub shift:  u32,
    pub offset: u32,
}

#[inline(always)]
fn magic_index(entry: &MagicEntry, occ: u64) -> usize {
    let blocked = occ & entry.mask;
    (blocked.wrapping_mul(entry.magic) >> entry.shift) as usize + entry.offset as usize
}

pub struct MagicTables {
    pub rook_magics:    [MagicEntry; 64],
    pub bishop_magics:  [MagicEntry; 64],
    pub rook_attacks:   Vec<u64>,
    pub bishop_attacks: Vec<u64>,
}

impl MagicTables {
    pub fn init() -> Self {
        let mut rook_attacks   = vec![0u64; 102400];
        let mut bishop_attacks = vec![0u64; 5248];

        let rook_magics   = init_magics(false, &mut rook_attacks);
        let bishop_magics = init_magics(true,  &mut bishop_attacks);

        Self { rook_magics, bishop_magics, rook_attacks, bishop_attacks }
    }

    #[inline(always)]
    pub fn bishop_attacks(&self, sq: usize, occ: u64) -> u64 {
        self.bishop_attacks[magic_index(&self.bishop_magics[sq], occ)]
    }

    #[inline(always)]
    pub fn rook_attacks(&self, sq: usize, occ: u64) -> u64 {
        self.rook_attacks[magic_index(&self.rook_magics[sq], occ)]
    }

    #[inline(always)]
    pub fn queen_attacks(&self, sq: usize, occ: u64) -> u64 {
        self.rook_attacks(sq, occ) | self.bishop_attacks(sq, occ)
    }
}

fn init_magics(bishop: bool, attack_table: &mut Vec<u64>) -> [MagicEntry; 64] {
    // MagicEntry has no Default, build as array of MaybeUninit then transmute
    let mut entries: [std::mem::MaybeUninit<MagicEntry>; 64] =
        unsafe { std::mem::MaybeUninit::uninit().assume_init() };

    let mut offset = 0u32;

    for sq in 0..64usize {
        let mask = if bishop {
            bishop_mask(sq)
        } else {
            rook_mask(sq)
        };

        let index_bits = if bishop {
            BISHOP_INDEX_BITS[sq]
        } else {
            ROOK_INDEX_BITS[sq]
        };

        let magic = if bishop {
            BISHOP_MAGICS[sq]
        } else {
            ROOK_MAGICS[sq]
        };

        let shift = 64 - index_bits;
        let size  = 1usize << index_bits;

        entries[sq].write(MagicEntry { mask, magic, shift, offset });

        // Enumerate all subsets of the mask (Carry-Rippler trick)
        let mut occ = 0u64;
        loop {
            let attacks = if bishop {
                bishop_attacks_slow(sq, occ)
            } else {
                rook_attacks_slow(sq, occ)
            };

            let idx = (occ.wrapping_mul(magic) >> shift) as usize + offset as usize;
            attack_table[idx] = attacks;

            // Carry-Rippler: enumerate all subsets of mask
            occ = occ.wrapping_sub(mask) & mask;
            if occ == 0 { break; }
        }

        offset += size as u32;
    }

    unsafe { std::mem::transmute(entries) }
}

// ── Mask generation (edges excluded — they don't affect sliding) ──────────────

fn rook_mask(sq: usize) -> u64 {
    let rank = (sq / 8) as u64;
    let file = (sq % 8) as u64;

    // Rays along rank and file, excluding edges and the square itself
    let rank_mask = (0xFFu64 << (rank * 8)) & !FILE_A & !FILE_H;
    let file_mask = (FILE_A << file)        & !RANK_1 & !RANK_8;

    (rank_mask | file_mask) & !(1u64 << sq)
}

fn bishop_mask(sq: usize) -> u64 {
    let mut mask = 0u64;
    let rank = (sq / 8) as i32;
    let file = (sq % 8) as i32;

    // All four diagonals, excluding board edges
    for (dr, df) in [(1,1),(1,-1),(-1,1),(-1,-1)] {
        let (mut r, mut f) = (rank + dr, file + df);
        // Stop one before the edge (edge squares don't block — they are always attacked through)
        while r > 0 && r < 7 && f > 0 && f < 7 {
            mask |= 1u64 << (r * 8 + f);
            r += dr; f += df;
        }
    }
    mask
}

// ── Reference (slow) attack generation used only during table init ────────────

fn rook_attacks_slow(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let rank = (sq / 8) as i32;
    let file = (sq % 8) as i32;

    for (dr, df) in [(1,0),(-1,0),(0,1),(0,-1)] {
        let (mut r, mut f) = (rank + dr, file + df);
        while r >= 0 && r < 8 && f >= 0 && f < 8 {
            let s = (r * 8 + f) as usize;
            attacks |= 1u64 << s;
            if occ & (1u64 << s) != 0 { break; } // blocked
            r += dr; f += df;
        }
    }
    attacks
}

fn bishop_attacks_slow(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let rank = (sq / 8) as i32;
    let file = (sq % 8) as i32;

    for (dr, df) in [(1,1),(1,-1),(-1,1),(-1,-1)] {
        let (mut r, mut f) = (rank + dr, file + df);
        while r >= 0 && r < 8 && f >= 0 && f < 8 {
            let s = (r * 8 + f) as usize;
            attacks |= 1u64 << s;
            if occ & (1u64 << s) != 0 { break; } // blocked
            r += dr; f += df;
        }
    }
    attacks
}