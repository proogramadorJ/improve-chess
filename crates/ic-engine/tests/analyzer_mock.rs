//! Testes de integração do `Analyzer` contra uma engine UCI simulada.
//!
//! O próprio binário de teste faz o papel da engine: quando a variável
//! `IC_MOCK_UCI` está definida, o teste `mock_engine_entry` executa um loop UCI
//! mínimo em stdin/stdout. Assim o teste funciona em Linux, macOS e Windows sem
//! precisar do Stockfish instalado.

use std::{
    io::{BufRead, Write},
    process::Command,
    time::{Duration, Instant},
};

use ic_engine::{AnalysisSettings, Analyzer, EngineProcess, Score};
use shakmaty::{Chess, Position, san::San};

const MOCK_ENV: &str = "IC_MOCK_UCI";

/// Ponto de entrada da engine simulada (no-op em execuções normais).
#[test]
fn mock_engine_entry() {
    if std::env::var_os(MOCK_ENV).is_none() {
        return;
    }
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    // O libtest escreve "test mock_engine_entry ... " sem quebra de linha;
    // encerramos essa linha para não corromper a primeira resposta UCI.
    writeln!(out).unwrap();
    let mut white_to_move = true;
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let reply = match line.split_whitespace().next() {
            Some("uci") => "id name MockFish 1.0\nid author Testes\nuciok".to_owned(),
            Some("isready") => "readyok".to_owned(),
            Some("position") => {
                white_to_move = line.contains(" w ");
                continue;
            }
            Some("go") => {
                let (cp, pv) = if white_to_move {
                    (30, "e2e4")
                } else {
                    (-25, "e7e5")
                };
                format!(
                    "info depth 5 seldepth 7 multipv 1 score cp {cp} nodes 1000 nps 50000 time 20 pv {pv}"
                )
            }
            Some("stop") => {
                let mv = if white_to_move { "e2e4" } else { "e7e5" };
                format!("bestmove {mv}")
            }
            Some("quit") => std::process::exit(0),
            _ => continue,
        };
        writeln!(out, "{reply}").unwrap();
        out.flush().unwrap();
    }
}

/// Executável que roda este mesmo binário de teste como engine.
fn spawn_mock() -> EngineProcess {
    // A saída extra do libtest ("running 1 test"...) é ignorada pelo parser UCI.
    EngineProcess::spawn_command(mock_command(), None).expect("falha ao iniciar engine simulada")
}

fn poll_until(analyzer: &mut Analyzer, mut done: impl FnMut(&Analyzer) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(analyzer) {
        assert!(Instant::now() < deadline, "timeout aguardando a engine");
        analyzer.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn mock_command() -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args([
        "--exact",
        "mock_engine_entry",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(MOCK_ENV, "1");
    cmd
}

#[test]
fn probe_reads_name_and_version() {
    let id = ic_engine::probe::probe_command(mock_command()).unwrap();
    assert_eq!(id.name_and_version(), ("MockFish", Some("1.0")));
    assert_eq!(id.author, "Testes");
}

#[test]
fn probe_reports_missing_executable() {
    let err = ic_engine::probe::probe("/caminho/que/nao/existe/stockfish").unwrap_err();
    assert!(matches!(err, ic_engine::EngineError::Spawn { .. }));
}

#[test]
fn handshake_reads_engine_name() {
    let engine = spawn_mock();
    assert_eq!(engine.name(), "MockFish 1.0");
    assert_eq!(engine.author(), "Testes");
}

#[test]
fn analyzes_and_switches_position_without_stale_lines() {
    let settings = AnalysisSettings {
        threads: 1,
        hash_mb: 16,
        multipv: 1,
    };
    let mut analyzer = Analyzer::new(spawn_mock(), settings).unwrap();

    let start = Chess::default();
    analyzer.analyze(start.clone()).unwrap();
    poll_until(&mut analyzer, |a| !a.lines().is_empty());
    let line = &analyzer.lines()[0];
    assert_eq!(line.pv_san, ["e4"]);
    assert_eq!(line.score, Score::Cp(30));
    assert_eq!(line.depth, 5);

    // Troca de posição durante a busca: deve parar, descartar e recomeçar.
    let mv = "e4".parse::<San>().unwrap().to_move(&start).unwrap();
    let after_e4 = start.play(mv).unwrap();
    analyzer.analyze(after_e4.clone()).unwrap();
    assert!(
        analyzer.lines().is_empty(),
        "linhas antigas devem ser descartadas"
    );

    poll_until(&mut analyzer, |a| !a.lines().is_empty());
    assert_eq!(analyzer.position(), Some(&after_e4));
    let line = &analyzer.lines()[0];
    assert_eq!(line.pv_san, ["e5"]);
    // Score normalizado para o ponto de vista das brancas.
    assert_eq!(line.score, Score::Cp(25));

    analyzer.stop().unwrap();
    poll_until(&mut analyzer, |a| !a.is_searching());
}
