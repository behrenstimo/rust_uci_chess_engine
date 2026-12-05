#[derive(Debug, Clone, PartialEq)]
pub enum UciCommand {
    Uci,
    IsReady,
    UciNewGame,
    Position { fen: String, moves: Vec<String> },
    Go(GoParams),
    Stop,
    Quit,
    SetOption { name: String, value: Option<String> },
    PonderHit,
    /// Non-standard: `bench [depth]` searches a fixed set of positions.
    Bench(Option<u32>),
    Unknown(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GoParams {
    pub wtime: Option<u64>,
    pub btime: Option<u64>,
    pub winc: Option<u64>,
    pub binc: Option<u64>,

    pub depth: Option<u32>,
    pub movestogo: Option<u64>,
    pub movetime: Option<u64>,
    pub nodes: Option<u64>,

    pub mate: Option<u8>,
    pub infinite: bool,
}

impl UciCommand {
    pub fn parse(line: &str) -> Self {
        let line = line.trim();
        let mut tokens = line.split_whitespace();

        match tokens.next() {
            Some("uci") => UciCommand::Uci,
            Some("isready") => UciCommand::IsReady,
            Some("ucinewgame") => UciCommand::UciNewGame,
            Some("stop") => UciCommand::Stop,
            Some("quit") => UciCommand::Quit,
            Some("ponderhit") => UciCommand::PonderHit,
            Some("position") => Self::parse_position(tokens),
            Some("go") => UciCommand::Go(Self::parse_go(tokens)),
            Some("setoption") => Self::parse_setoption(tokens),
            Some("bench") => UciCommand::Bench(tokens.next().and_then(|d| d.parse().ok())),
            _ => UciCommand::Unknown(line.to_string()),
        }
    }

    fn parse_position<'a>(mut tokens: impl Iterator<Item = &'a str>) -> UciCommand {
        let mut fen = String::new();
        let mut moves = Vec::new();
        let mut in_moves = false;

        while let Some(tok) = tokens.next() {
            match tok {
                "startpos" => {
                    fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into();
                }
                "fen" => { /* next tokens until "moves" form the FEN */ }
                "moves" => in_moves = true,
                t if in_moves => moves.push(t.to_string()),
                t => {
                    if !fen.is_empty() { fen.push(' '); }
                    fen.push_str(t);
                }
            }
        }
        UciCommand::Position { fen, moves }
    }

    fn parse_go<'a>(mut tokens: impl Iterator<Item = &'a str>) -> GoParams {
        let mut params = GoParams::default();
        while let Some(tok) = tokens.next() {
            match tok {
                "wtime" => params.wtime = tokens.next().and_then(|v| v.parse().ok()),
                "btime" => params.btime = tokens.next().and_then(|v| v.parse().ok()),
                "winc" => params.winc = tokens.next().and_then(|v| v.parse().ok()),
                "binc" => params.binc = tokens.next().and_then(|v| v.parse().ok()),
                "depth" => params.depth = tokens.next().and_then(|v| v.parse().ok()),
                "movetime" => params.movetime = tokens.next().and_then(|v| v.parse().ok()),
                "movestogo" => params.movestogo = tokens.next().and_then(|v| v.parse().ok()),
                "nodes" => params.nodes = tokens.next().and_then(|v| v.parse().ok()),
                "mate" => params.mate = tokens.next().and_then(|v| v.parse().ok()),
                "infinite" => params.infinite = true,
                _ => {}
            }
        }
        params
    }

    fn parse_setoption<'a>(mut tokens: impl Iterator<Item = &'a str>) -> UciCommand {
        // setoption name <name> value <value>
        let mut name = String::new();
        let mut value = None;
        let mut mode = "";
        while let Some(tok) = tokens.next() {
            match tok {
                "name" => mode = "name",
                "value" => mode = "value",
                t => match mode {
                    "name" => {
                        if !name.is_empty() { name.push(' '); }
                        name.push_str(t);
                    }
                    "value" => {
                        value = Some(value.unwrap_or_default() + t);
                    }
                    _ => {}
                },
            }
        }
        UciCommand::SetOption { name, value }
    }
}