use chess_engine::uci::{GoParams, UciCommand};

#[test]
fn parse_go() {
    assert_eq!(
        UciCommand::parse("go wtime 1000 btime 2000 winc 10 binc 20 movestogo 5 depth 7 nodes 100 movetime 50"),
        UciCommand::Go(GoParams {
            wtime: Some(1000),
            btime: Some(2000),
            winc: Some(10),
            binc: Some(20),
            movestogo: Some(5),
            depth: Some(7),
            nodes: Some(100),
            movetime: Some(50),
            ..Default::default()
        })
    );
    assert_eq!(
        UciCommand::parse("go infinite"),
        UciCommand::Go(GoParams { infinite: true, ..Default::default() })
    );
}

#[test]
fn parse_position() {
    assert_eq!(
        UciCommand::parse("position startpos moves e2e4 e7e5"),
        UciCommand::Position {
            fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            moves: vec!["e2e4".into(), "e7e5".into()],
        }
    );
    assert_eq!(
        UciCommand::parse("position fen 8/8/4k3/8/8/8/8/4K2R w K - 0 1 moves h1h8"),
        UciCommand::Position { fen: "8/8/4k3/8/8/8/8/4K2R w K - 0 1".into(), moves: vec!["h1h8".into()] }
    );
}

#[test]
fn parse_other_commands() {
    assert_eq!(UciCommand::parse("stop"), UciCommand::Stop);
    assert_eq!(UciCommand::parse("bench"), UciCommand::Bench(None));
    assert_eq!(UciCommand::parse("bench 4"), UciCommand::Bench(Some(4)));
    assert_eq!(
        UciCommand::parse("setoption name Hash value 64"),
        UciCommand::SetOption { name: "Hash".into(), value: Some("64".into()) }
    );
}
