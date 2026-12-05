pub enum UciResponse {
    Id { name: String, author: String },
    /// Option declaration after `uci`, e.g. `name OwnBook type check default true`.
    Option(&'static str),
    UciOk,
    ReadyOk,
    BestMove { mv: String, ponder: Option<String> },
    Info(InfoLine),
}

#[derive(Default)]
pub struct InfoLine {
    pub depth: Option<u32>,
    pub score_cp: Option<i32>,
    pub score_mate: Option<i32>,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub time: Option<u64>,
    pub pv: Vec<String>,
}

impl std::fmt::Display for UciResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UciResponse::Id { name, author } => {
                writeln!(f, "id name {name}")?;
                write!(f, "id author {author}")?;
                Ok(())
            }
            UciResponse::Option(option) => write!(f, "option {option}"),
            UciResponse::UciOk => write!(f, "uciok"),
            UciResponse::ReadyOk => write!(f, "readyok"),
            UciResponse::BestMove { mv, ponder } => {
                write!(f, "bestmove {mv}")?;
                if let Some(p) = ponder {
                    write!(f, " ponder {p}")?;
                }
                Ok(())
            }
            UciResponse::Info(info) => {
                write!(f, "info")?;
                if let Some(d) = info.depth { write!(f, " depth {d}")?; }
                if let Some(cp) = info.score_cp { write!(f, " score cp {cp}")?; }
                if let Some(m) = info.score_mate { write!(f, " score mate {m}")?; }
                if let Some(n) = info.nodes { write!(f, " nodes {n}")?; }
                if let Some(nps) = info.nps { write!(f, " nps {nps}")?; }
                if let Some(t) = info.time { write!(f, " time {t}")?; }
                if !info.pv.is_empty() {
                    write!(f, " pv {}", info.pv.join(" "))?;
                }
                Ok(())
            }
        }
    }
}