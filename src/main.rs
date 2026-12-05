use chess_engine::*;

fn main() {
    // `chess_engine bench [depth]` runs the benchmark and exits.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("bench") {
        let mut engine = engine::Engine::new();
        uci::UciHandler::print_bench(&mut engine, args.get(2).and_then(|d| d.parse().ok()));
        return;
    }

    uci::UciHandler::new().run();
}
