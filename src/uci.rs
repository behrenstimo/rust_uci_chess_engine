mod command;
mod response;

pub use command::{UciCommand, GoParams};
pub use response::{UciResponse, InfoLine};

use crate::engine::{Engine, BENCH_DEPTH};
use std::io::{self, BufRead, Write};
use std::collections::VecDeque;
use std::sync::{Arc, atomic::Ordering, mpsc};

pub struct UciHandler {
    engine: Engine,
}

impl UciHandler {
    pub fn new() -> Self {
        Self { engine: Engine::new() }
    }

    pub fn run(&mut self) {
        // `go` blocks this thread, so stdin is read by a separate thread. It forwards
        // every line and sets the stop flag on "stop"/"quit", which ends a running
        // search immediately.
        let stop = self.engine.stop_handle();
        let reader_stop = Arc::clone(&stop);
        let (sender, receiver) = mpsc::channel::<String>();

        std::thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let stops = is_stop_command(&line);
                // Forward first, then set the flag: see the reset in the loop below.
                if sender.send(line).is_err() {
                    return;
                }
                if stops {
                    reader_stop.store(true, Ordering::Relaxed);
                }
            }
            // stdin closed: behave like "quit".
            let _ = sender.send("quit".into());
            reader_stop.store(true, Ordering::Relaxed);
        });

        let mut pending: VecDeque<String> = VecDeque::new();
        loop {
            let line = match pending.pop_front() {
                Some(line) => line,
                None => match receiver.recv() {
                    Ok(line) => line,
                    Err(_) => break,
                },
            };

            if line.split_whitespace().next() == Some("go") {
                // The search starts now: clear the flag, unless a "stop"/"quit" sent after
                // this "go" is already waiting. A stop the reader has not forwarded yet
                // sets the flag only after this point, so it cannot get lost.
                pending.extend(receiver.try_iter());
                stop.store(pending.iter().any(|l| is_stop_command(l)), Ordering::Relaxed);
            }

            if !self.handle_line(&line) {
                break; // quit
            }
        }
    }

    /// Returns false if the engine should terminate.
    fn handle_line(&mut self, line: &str) -> bool {
        let cmd = UciCommand::parse(line);
        match cmd {
            UciCommand::Uci => {
                self.send(UciResponse::Id {
                    name: if cfg!(feature = "nnue") {
                        concat!("NullpointerEngine NNUE ", env!("CARGO_PKG_VERSION"))
                    } else {
                        concat!("NullpointerEngine ", env!("CARGO_PKG_VERSION"))
                    }.into(),
                    author: "Timo Behrens".into(),
                });
                self.send(UciResponse::Option("name Hash type spin default 32 min 1 max 65536"));
                self.send(UciResponse::Option("name Threads type spin default 1 min 1 max 256"));
                self.send(UciResponse::Option("name OwnBook type check default true"));
                self.send(UciResponse::UciOk);
            }
            UciCommand::IsReady => self.send(UciResponse::ReadyOk),
            UciCommand::UciNewGame => self.engine.new_game(),
            UciCommand::Position { fen, moves } => self.engine.set_position(&fen, &moves),
            UciCommand::Go(params) => {
                let result = self.engine.go(params);
                self.send(UciResponse::BestMove(result.best_move));
            }
            UciCommand::Stop => self.engine.stop(),
            UciCommand::SetOption { name, value } => self.engine.set_option(&name, value),
            UciCommand::Bench(depth) => Self::print_bench(&mut self.engine, depth),
            UciCommand::Quit => return false,
            UciCommand::Unknown(_) => {} // silently ignore per UCI convention
        }
        true
    }

    /// Output format as expected by OpenBench.
    pub fn print_bench(engine: &mut Engine, depth: Option<u32>) {
        let result = engine.bench(depth.unwrap_or(BENCH_DEPTH));
        println!("Nodes searched: {}", result.nodes);
        println!("Nodes/second: {}", result.nodes * 1000 / result.millis.max(1));
        println!("Time: {} ms", result.millis);
    }

    fn send(&self, response: UciResponse) {
        println!("{response}");
        io::stdout().flush().ok();
    }
}

fn is_stop_command(line: &str) -> bool {
    matches!(line.split_whitespace().next(), Some("stop") | Some("quit"))
}
