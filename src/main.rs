mod board;
mod engine;
mod movegen;
mod search;
mod uci;

fn main() {
    uci::UciHandler::new().run();
}
