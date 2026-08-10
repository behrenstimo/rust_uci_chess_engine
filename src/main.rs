mod board;
mod context;
mod engine;
mod movegen;
mod search;
mod uci;

fn main() {
    uci::UciHandler::new().run();
}
