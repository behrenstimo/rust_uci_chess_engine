mod command;
mod response;

pub use command::{UciCommand, GoParams};
pub use response::{UciResponse, InfoLine};

use crate::engine::Engine;
use std::io::{self, BufRead, Write};

pub struct UciHandler {
    engine: Engine,
}

impl UciHandler {
    pub fn new() -> Self {
        Self { engine: Engine::new() }
    }

    pub fn run(&mut self) {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = match line { Ok(l) => l, Err(_) => break };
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
                    name: "My first UCI Engine in Rust 0.1".into(),
                    author: "Timo Behrens".into(),
                });
                self.send(UciResponse::UciOk);
            }
            UciCommand::IsReady => self.send(UciResponse::ReadyOk),
            UciCommand::UciNewGame => self.engine.new_game(),
            UciCommand::Position { fen, moves } => self.engine.set_position(&fen, &moves),
            UciCommand::Go(params) => {
                let result = self.engine.go(params);
                self.send(UciResponse::BestMove {
                    //mv: result.best_move,
                    //ponder: result.ponder_move,
                    mv: "a7a6".to_owned(),
                    ponder: Some("a2a3".to_owned()),
                });
            }
            UciCommand::Stop => self.engine.stop(),
            UciCommand::SetOption { name, value } => self.engine.set_option(&name, value),
            UciCommand::PonderHit => self.engine.ponder_hit(),
            UciCommand::Quit => return false,
            UciCommand::Unknown(_) => {} // silently ignore per UCI convention
        }
        true
    }

    fn send(&self, response: UciResponse) {
        println!("{response}");
        io::stdout().flush().ok();
    }
}