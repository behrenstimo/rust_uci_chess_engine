//! Converts datagen output to the training data of the bullet NNUE trainer (trainer/):
//! reads lines `<fen> | <result> | <score>` (both from White's view), shuffles all
//! positions and writes them in bullet's binary ChessBoard format (32 bytes each).
//!
//! Usage: to_bullet OUT_FILE IN_FILE...

use std::{fs::File, io::{BufRead, BufReader, BufWriter}};

use bulletformat::{BulletFormat, ChessBoard};
use rand::{SeedableRng, rngs::SmallRng, seq::SliceRandom};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: to_bullet OUT_FILE IN_FILE...");
        std::process::exit(1);
    }

    let mut boards = Vec::new();
    let mut bad = 0usize;
    for path in &args[2..] {
        let file = File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        for line in BufReader::new(file).lines() {
            let line = line.expect("read error");
            let fields: Vec<&str> = line.split('|').map(str::trim).collect();
            // bullet's text format has score and result the other way round.
            let parsed = match fields[..] {
                [fen, result, score] => format!("{fen} | {score} | {result}").parse::<ChessBoard>().ok(),
                _ => None,
            };
            match parsed {
                Some(board) => boards.push(board),
                None => bad += 1,
            }
        }
        eprintln!("{path}: {} positions so far", boards.len());
    }

    // Results are stored from the side to move's view: 0 loss, 1 draw, 2 win.
    let mut results = [0usize; 3];
    for board in &boards {
        results[board.result_idx()] += 1;
    }
    eprintln!("{} positions ({bad} lines skipped); side to move wins {}, draws {}, loses {}",
        boards.len(), results[2], results[1], results[0]);

    boards.shuffle(&mut SmallRng::seed_from_u64(0x5eed));

    let out = &args[1];
    let mut writer = BufWriter::new(File::create(out).unwrap_or_else(|e| panic!("{out}: {e}")));
    ChessBoard::write_to_bin(&mut writer, &boards).expect("write error");
    eprintln!("wrote {out}");
}
