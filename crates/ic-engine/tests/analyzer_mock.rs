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
///
/// Reproduz dois comportamentos reais do Stockfish que já causaram bugs:
/// - após `stop`, o `bestmove` chega com atraso — um `isready` enviado logo
///   depois é respondido **antes** dele;
/// - `go` ou `setoption` durante uma busca travam a engine (ela para de
///   responder), como o Stockfish faz com `go` durante `go infinite`.
#[test]
fn mock_engine_entry() {
    use std::sync::mpsc::{self, RecvTimeoutError};

    if std::env::var_os(MOCK_ENV).is_none() {
        return;
    }
    let mut out = std::io::stdout();
    // O libtest escreve "test mock_engine_entry ... " sem quebra de linha;
    // encerramos essa linha para não corromper a primeira resposta UCI.
    writeln!(out).unwrap();

    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut say = |text: &str| {
        writeln!(out, "{text}").unwrap();
        out.flush().unwrap();
    };
    let mut white_to_move = true;
    let mut multipv = 1u32;
    let mut searching = false;
    let mut bestmove_due = false;
    let mut hung = false;
    loop {
        let line = match rx.recv_timeout(Duration::from_millis(30)) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if hung {
            if line.as_deref() == Some("quit") {
                return;
            }
            continue;
        }
        let Some(line) = line else {
            // Nenhum comando novo: entrega o `bestmove` atrasado.
            if bestmove_due {
                say(if white_to_move {
                    "bestmove e2e4"
                } else {
                    "bestmove e7e5"
                });
                bestmove_due = false;
                searching = false;
            }
            continue;
        };
        match line.split_whitespace().next() {
            Some("uci") => say("id name MockFish 1.0\nid author Testes\n\
                 option name Threads type spin default 1 min 1 max 64\n\
                 option name Skill Level type spin default 20 min 0 max 20\nuciok"),
            Some("isready") => say("readyok"),
            Some("setoption" | "go") if searching => hung = true,
            Some("setoption") => {
                if let Some(v) = line.strip_prefix("setoption name MultiPV value ") {
                    multipv = v.trim().parse().unwrap();
                }
            }
            Some("position") => {
                // `startpos`/`fen ... w|b` + número de lances depois de `moves`.
                let (base, moves) = line.split_once(" moves ").unwrap_or((&line, ""));
                let start_white = base.contains("startpos") || base.contains(" w ");
                let odd = moves.split_whitespace().count() % 2 == 1;
                white_to_move = start_white != odd;
            }
            Some("go") => {
                searching = true;
                let moves: &[&str] = if white_to_move {
                    &["e2e4", "d2d4", "g1f3"]
                } else {
                    &["e7e5", "d7d5", "g8f6"]
                };
                let cp = if white_to_move { 30 } else { -25 };
                for k in 1..=multipv.min(3) {
                    let pv = moves[k as usize - 1];
                    say(&format!(
                        "info depth 5 seldepth 7 multipv {k} score cp {cp} nodes 1000 nps 50000 time 20 pv {pv}"
                    ));
                }
            }
            Some("stop") if searching => bestmove_due = true,
            Some("quit") => return,
            _ => {}
        }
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
    let names: Vec<&str> = id.options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Threads", "Skill Level"]);
    assert!(id.options[0].is_managed() && !id.options[1].is_managed());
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

fn settings(multipv: u32) -> AnalysisSettings {
    AnalysisSettings {
        threads: 1,
        hash_mb: 16,
        multipv,
    }
}

fn after(pos: &Chess, san: &str) -> Chess {
    let mv = san.parse::<San>().unwrap().to_move(pos).unwrap();
    pos.clone().play(mv).unwrap()
}

/// Regressão: mudar MultiPV e ligar/desligar a análise várias vezes travava o
/// Stockfish ("did not answer the UCI handshake within 10s").
#[test]
fn multipv_changes_and_toggling_never_overlap_searches() {
    let mut analyzer = Analyzer::new(spawn_mock(), settings(1)).unwrap();
    let start = Chess::default();

    analyzer.analyze(start.clone()).unwrap();
    poll_until(&mut analyzer, |a| a.lines().len() == 1);

    // Mais linhas durante a busca: para, aplica a opção e recomeça.
    analyzer.set_multipv(3).unwrap();
    poll_until(&mut analyzer, |a| a.lines().len() == 3);
    let first_moves: Vec<_> = analyzer
        .lines()
        .iter()
        .map(|l| l.pv_san[0].clone())
        .collect();
    assert_eq!(first_moves, ["e4", "d4", "Nf3"]);

    // Liga/desliga rapidamente e muda as linhas no meio, sem esperar a engine.
    for _ in 0..3 {
        analyzer.stop().unwrap();
        analyzer.set_multipv(2).unwrap();
        analyzer.analyze(start.clone()).unwrap();
        analyzer.stop().unwrap();
        analyzer.analyze(start.clone()).unwrap();
        analyzer.set_multipv(1).unwrap();
        analyzer.set_multipv(2).unwrap();
    }
    poll_until(&mut analyzer, |a| a.lines().len() == 2);

    // A engine continua respondendo e troca de posição normalmente.
    let pos = after(&start, "e4");
    analyzer.analyze(pos.clone()).unwrap();
    poll_until(&mut analyzer, |a| {
        a.position() == Some(&pos) && a.lines().len() == 2
    });
    assert_eq!(analyzer.lines()[0].pv_san, ["e5"]);

    analyzer.stop().unwrap();
    poll_until(&mut analyzer, |a| !a.is_searching());
}

#[test]
fn multipv_change_while_idle_applies_to_next_search() {
    let mut analyzer = Analyzer::new(spawn_mock(), settings(1)).unwrap();
    analyzer.set_multipv(2).unwrap();
    analyzer.analyze(Chess::default()).unwrap();
    poll_until(&mut analyzer, |a| a.lines().len() == 2);
}

#[test]
fn multipv_change_after_stop_does_not_restart() {
    let mut analyzer = Analyzer::new(spawn_mock(), settings(1)).unwrap();
    analyzer.analyze(Chess::default()).unwrap();
    poll_until(&mut analyzer, |a| !a.lines().is_empty());
    analyzer.stop().unwrap();
    analyzer.set_multipv(3).unwrap();
    poll_until(&mut analyzer, |a| !a.is_searching());
    std::thread::sleep(Duration::from_millis(100));
    analyzer.poll().unwrap();
    assert!(
        !analyzer.is_searching(),
        "a análise parada não deve recomeçar"
    );
}

/// Mesmo cenário de estresse contra o Stockfish real (se instalado).
/// Rode com `cargo test -p ic-engine -- --ignored`.
#[test]
#[ignore = "requer o Stockfish instalado"]
fn real_stockfish_survives_multipv_changes_and_toggling() {
    let Some(path) = ic_engine::discovery::find_stockfish() else {
        eprintln!("Stockfish não encontrado; teste ignorado");
        return;
    };
    let engine = EngineProcess::spawn(path, None).unwrap();
    let mut analyzer = Analyzer::new(engine, settings(1)).unwrap();
    let start = Chess::default();
    let e4 = after(&start, "e4");

    analyzer.analyze(start.clone()).unwrap();
    poll_until(&mut analyzer, |a| !a.lines().is_empty());
    for i in 0..10u32 {
        analyzer.set_multipv(1 + i % 4).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        analyzer.poll().unwrap();
        analyzer.stop().unwrap();
        analyzer
            .analyze(if i % 2 == 0 {
                e4.clone()
            } else {
                start.clone()
            })
            .unwrap();
        analyzer.poll().unwrap();
    }
    analyzer.set_multipv(3).unwrap();
    analyzer.analyze(e4.clone()).unwrap();
    poll_until(&mut analyzer, |a| {
        a.position() == Some(&e4) && a.lines().len() == 3
    });
    analyzer.stop().unwrap();
    poll_until(&mut analyzer, |a| !a.is_searching());
}
