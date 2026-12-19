//! Processo de uma engine UCI.
//!
//! A saída da engine é lida em uma thread dedicada e entregue por um canal
//! (`std::sync::mpsc`), de modo que a GUI nunca bloqueia esperando a engine.

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    EngineError,
    options::{UciOption, parse_option},
    uci::{UciMessage, parse_line},
};

/// Tempo máximo para a engine responder `uciok`/`readyok`.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Função chamada pela thread leitora a cada nova mensagem (ex.: `ctx.request_repaint`).
pub type Notifier = Arc<dyn Fn() + Send + Sync>;

/// Evento produzido pela thread leitora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Message(UciMessage),
    /// A engine fechou a saída padrão (encerrou ou travou).
    Terminated,
}

/// Uma engine UCI em execução.
pub struct EngineProcess {
    path: PathBuf,
    name: String,
    author: String,
    /// Opções declaradas no handshake.
    options: Vec<UciOption>,
    child: Child,
    stdin: ChildStdin,
    events: Receiver<EngineEvent>,
}

impl std::fmt::Debug for EngineProcess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineProcess")
            .field("path", &self.path)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl EngineProcess {
    /// Inicia a engine e realiza o handshake UCI (`uci` → `uciok`, `isready` → `readyok`).
    pub fn spawn(path: impl AsRef<Path>, notifier: Option<Notifier>) -> Result<Self, EngineError> {
        let path = path.as_ref();
        let mut cmd = Command::new(path);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            // Algumas engines procuram arquivos (redes NNUE, livros) no próprio diretório.
            cmd.current_dir(dir);
        }
        Self::spawn_command(cmd, notifier)
    }

    /// Como [`Self::spawn`], mas com um [`Command`] já configurado (argumentos,
    /// variáveis de ambiente...). stdin/stdout/stderr são sobrescritos.
    pub fn spawn_command(
        mut cmd: Command,
        notifier: Option<Notifier>,
    ) -> Result<Self, EngineError> {
        let path = PathBuf::from(cmd.get_program());
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Evita abrir uma janela de console para a engine.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|source| EngineError::Spawn {
            path: path.clone(),
            source,
        })?;
        let stdin = child.stdin.take().ok_or(EngineError::Terminated)?;
        let stdout = child.stdout.take().ok_or(EngineError::Terminated)?;

        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("uci-reader".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    tracing::trace!(target: "uci", "<< {line}");
                    if tx.send(EngineEvent::Message(parse_line(&line))).is_err() {
                        return;
                    }
                    if let Some(n) = &notifier {
                        n();
                    }
                }
                let _ = tx.send(EngineEvent::Terminated);
                if let Some(n) = &notifier {
                    n();
                }
            })?;

        let mut engine = Self {
            path,
            name: String::from("Engine UCI"),
            author: String::new(),
            options: Vec::new(),
            child,
            stdin,
            events: rx,
        };
        engine.handshake()?;
        Ok(engine)
    }

    fn handshake(&mut self) -> Result<(), EngineError> {
        self.send("uci")?;
        self.wait_for(|m| matches!(m, UciMessage::UciOk))?;
        self.sync()
    }

    /// Envia `isready` e espera `readyok`.
    pub fn sync(&mut self) -> Result<(), EngineError> {
        self.send("isready")?;
        self.wait_for(|m| matches!(m, UciMessage::ReadyOk))
    }

    /// Bloqueia até receber uma mensagem que satisfaça `pred` (com timeout).
    fn wait_for(&mut self, pred: impl Fn(&UciMessage) -> bool) -> Result<(), EngineError> {
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(EngineEvent::Message(msg)) => {
                    match &msg {
                        UciMessage::IdName(n) => n.clone_into(&mut self.name),
                        UciMessage::IdAuthor(a) => a.clone_into(&mut self.author),
                        UciMessage::Option(decl) => {
                            if let Some(opt) = parse_option(decl) {
                                self.options.push(opt);
                            }
                        }
                        _ => {}
                    }
                    if pred(&msg) {
                        return Ok(());
                    }
                }
                Ok(EngineEvent::Terminated) | Err(RecvTimeoutError::Disconnected) => {
                    return Err(EngineError::Terminated);
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(EngineError::HandshakeTimeout(HANDSHAKE_TIMEOUT));
                }
            }
        }
    }

    /// Envia um comando cru para a engine.
    pub fn send(&mut self, command: &str) -> Result<(), EngineError> {
        tracing::trace!(target: "uci", ">> {command}");
        writeln!(self.stdin, "{command}")?;
        self.stdin.flush()?;
        Ok(())
    }

    pub fn set_option(
        &mut self,
        name: &str,
        value: impl std::fmt::Display,
    ) -> Result<(), EngineError> {
        self.send(&format!("setoption name {name} value {value}"))
    }

    /// Próximo evento disponível, sem bloquear.
    pub fn try_recv(&self) -> Option<EngineEvent> {
        match self.events.try_recv() {
            Ok(ev) => Some(ev),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(EngineEvent::Terminated),
        }
    }

    /// Nome informado pela engine (`id name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    /// Opções declaradas pela engine (`option name ...`).
    pub fn options(&self) -> &[UciOption] {
        &self.options
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for EngineProcess {
    fn drop(&mut self) {
        let _ = self.send("stop");
        let _ = self.send("quit");
        // Dá um instante para a engine sair sozinha antes de forçar.
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
