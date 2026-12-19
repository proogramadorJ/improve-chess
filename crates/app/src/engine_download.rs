//! Baixar o Stockfish oficial (versões publicadas no GitHub) pelo próprio app.
//!
//! Fluxo: [`fetch_release`] consulta a última versão e escolhe o pacote certo
//! para o sistema e a CPU; o usuário confirma (arquivo, tamanho, origem); a
//! [`DownloadJob`] baixa em outra thread, extrai o executável para a pasta de
//! engines do app e confirma que ele responde ao protocolo UCI.

use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
};

use ic_import::{
    ImportError,
    http::{HttpClient, UreqClient},
};

/// Última versão publicada (API do GitHub).
const RELEASES_API: &str =
    "https://api.github.com/repos/official-stockfish/Stockfish/releases/latest";
/// Origem mostrada ao usuário na confirmação.
pub const SOURCE: &str = "github.com/official-stockfish/Stockfish";
/// Limite de tamanho do pacote (os atuais têm ~80 MB).
const MAX_SIZE: u64 = 400 * 1024 * 1024;

#[derive(Debug)]
pub enum DownloadError {
    Network(ImportError),
    /// Não há pacote do Stockfish para este sistema/arquitetura.
    NoBuild,
    /// A resposta do GitHub não tinha o formato esperado.
    BadRelease(String),
    /// O executável não estava no pacote.
    NotInArchive,
    Archive(String),
    Io(std::io::Error),
    /// O arquivo extraído não se comportou como engine UCI.
    NotAnEngine(ic_engine::EngineError),
}

impl From<std::io::Error> for DownloadError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Pacote escolhido para baixar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Versão (`17.1`), tirada da tag `sf_17.1`.
    pub version: String,
    pub asset: String,
    pub url: String,
    pub size: u64,
}

/// Engine instalada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub path: PathBuf,
    /// Nome informado pela engine (`Stockfish 17.1`).
    pub name: String,
}

/// Pacotes adequados a um sistema, do melhor para o mais compatível
/// (sem extensão). `avx2`/`sse41_popcnt`: recursos da CPU x86-64.
///
/// Desde o Stockfish 18 há um pacote "universal" por sistema (escolhe o código
/// da CPU sozinho); os nomes antigos ficam como alternativa.
fn preferred_for(os: &str, arch: &str, avx2: bool, sse41_popcnt: bool) -> Vec<String> {
    let (new, old) = match os {
        "linux" => ("linux", "ubuntu"),
        "windows" => ("windows", "windows"),
        "macos" => ("macos", "macos"),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    match (os, arch) {
        ("macos", "x86_64" | "aarch64") => out.push("stockfish-macos-universal".to_owned()),
        (_, "x86_64") => out.push(format!("stockfish-{new}-x86-64-universal")),
        (_, "aarch64") => out.push(format!("stockfish-{new}-arm64-universal")),
        _ => return Vec::new(),
    }
    match arch {
        "x86_64" => {
            if avx2 {
                out.push(format!("stockfish-{old}-x86-64-avx2"));
            }
            if sse41_popcnt {
                out.push(format!("stockfish-{old}-x86-64-sse41-popcnt"));
            }
            out.push(format!("stockfish-{old}-x86-64"));
        }
        "aarch64" if os == "macos" => out.push("stockfish-macos-m1-apple-silicon".to_owned()),
        _ => {}
    }
    out
}

/// Extensões de pacote aceitas.
const ARCHIVES: [&str; 3] = [".tar.gz", ".tar", ".zip"];

/// Pacotes para este computador.
fn preferred_assets() -> Vec<String> {
    #[cfg(target_arch = "x86_64")]
    let (avx2, sse) = (
        std::arch::is_x86_feature_detected!("avx2"),
        std::arch::is_x86_feature_detected!("sse4.1")
            && std::arch::is_x86_feature_detected!("popcnt"),
    );
    #[cfg(not(target_arch = "x86_64"))]
    let (avx2, sse) = (false, false);
    preferred_for(std::env::consts::OS, std::env::consts::ARCH, avx2, sse)
}

/// Escolhe o pacote na resposta da API (`releases/latest`).
fn parse_release(json: &str, preferred: &[String]) -> Result<Release, DownloadError> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| DownloadError::BadRelease(e.to_string()))?;
    let tag = v["tag_name"].as_str().unwrap_or("");
    let version = tag.trim_start_matches("sf_").to_owned();
    if version.is_empty() {
        return Err(DownloadError::BadRelease("no tag".into()));
    }
    let assets = v["assets"]
        .as_array()
        .ok_or_else(|| DownloadError::BadRelease("no assets".into()))?;
    for want in preferred {
        let found = assets.iter().find(|a| {
            a["name"]
                .as_str()
                .and_then(|n| n.strip_prefix(want.as_str()))
                .is_some_and(|ext| ARCHIVES.contains(&ext))
        });
        if let Some(a) = found {
            return Ok(Release {
                version,
                asset: a["name"].as_str().unwrap_or("").to_owned(),
                url: a["browser_download_url"]
                    .as_str()
                    .ok_or_else(|| DownloadError::BadRelease("no download url".into()))?
                    .to_owned(),
                size: a["size"].as_u64().unwrap_or(0),
            });
        }
    }
    Err(DownloadError::NoBuild)
}

fn fetch_release(http: &dyn HttpClient) -> Result<Release, DownloadError> {
    let preferred = preferred_assets();
    if preferred.is_empty() {
        return Err(DownloadError::NoBuild);
    }
    let response = http.get(RELEASES_API).map_err(DownloadError::Network)?;
    if response.status != 200 {
        return Err(DownloadError::Network(ImportError::Http(response.status)));
    }
    parse_release(&response.body, &preferred)
}

/// `true` para pacotes `.zip` (Windows).
fn is_zip(asset: &str) -> bool {
    Path::new(asset)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// Nome esperado do executável no pacote (`stockfish-ubuntu-x86-64-avx2`).
fn executable_name(asset: &str) -> String {
    let stem = ARCHIVES
        .iter()
        .find_map(|ext| asset.strip_suffix(ext))
        .unwrap_or(asset);
    if is_zip(asset) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    }
}

/// Pode ser o executável? Nome começando com `stockfish`, sem extensão (ou `.exe`).
fn looks_like_engine(name: &str, windows: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("stockfish")
        && if windows {
            Path::new(&lower)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        } else {
            !lower.contains('.')
        }
}

/// Escolhe o executável entre os arquivos do pacote (nome, tamanho, conteúdo):
/// o de nome igual ao do pacote ou, se não houver, o maior que pareça engine.
fn pick_engine(
    files: Vec<(String, u64, Vec<u8>)>,
    wanted: &str,
    windows: bool,
) -> Option<(String, Vec<u8>)> {
    let mut best: Option<(String, u64, Vec<u8>)> = None;
    for (name, size, data) in files {
        if name == wanted {
            return Some((name, data));
        }
        if looks_like_engine(&name, windows) && best.as_ref().is_none_or(|b| size > b.1) {
            best = Some((name, size, data));
        }
    }
    best.map(|(n, _, d)| (n, d))
}

/// Arquivos candidatos do pacote (só os que podem ser a engine são lidos).
fn archive_files(
    archive: &[u8],
    asset: &str,
) -> Result<Vec<(String, u64, Vec<u8>)>, DownloadError> {
    let windows = is_zip(asset);
    let mut files = Vec::new();
    if windows {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))
            .map_err(|e| DownloadError::Archive(e.to_string()))?;
        for i in 0..zip.len() {
            let mut file = zip
                .by_index(i)
                .map_err(|e| DownloadError::Archive(e.to_string()))?;
            let name = file
                .enclosed_name()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
            if let Some(name) = name.filter(|n| file.is_file() && looks_like_engine(n, true)) {
                let mut buf = Vec::new();
                file.read_to_end(&mut buf)?;
                files.push((name, file.size(), buf));
            }
        }
        return Ok(files);
    }
    let reader: Box<dyn Read + '_> = if Path::new(asset)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"))
    {
        Box::new(flate2::read::GzDecoder::new(archive))
    } else {
        Box::new(archive)
    };
    let mut tar = tar::Archive::new(reader);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let name = entry
            .path()?
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        let is_file = entry.header().entry_type().is_file();
        if let Some(name) = name.filter(|n| is_file && looks_like_engine(n, false)) {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            files.push((name, entry.size(), buf));
        }
    }
    Ok(files)
}

/// Extrai o executável do pacote para `dest` e o torna executável.
fn extract(archive: &[u8], asset: &str, dest: &Path) -> Result<PathBuf, DownloadError> {
    let files = archive_files(archive, asset)?;
    let (name, data) = pick_engine(files, &executable_name(asset), is_zip(asset))
        .ok_or(DownloadError::NotInArchive)?;
    std::fs::create_dir_all(dest)?;
    let path = dest.join(name);
    std::fs::write(&path, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(path)
}

/// Baixa, extrai e testa a engine.
fn install(
    http: &dyn HttpClient,
    release: &Release,
    engines_dir: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
) -> Result<Installed, DownloadError> {
    let bytes = http
        .download(&release.url, MAX_SIZE, progress)
        .map_err(DownloadError::Network)?;
    let dest = engines_dir.join(format!("stockfish-{}", release.version));
    let path = extract(&bytes, &release.asset, &dest)?;
    let id = ic_engine::probe::probe(&path).map_err(DownloadError::NotAnEngine)?;
    tracing::info!("installed {} at {}", id.full_name, path.display());
    Ok(Installed {
        path,
        name: id.full_name,
    })
}

/// Etapa do download, para a janela.
#[derive(Debug)]
pub enum Step {
    /// Consultando a última versão.
    Checking,
    /// Aguardando a confirmação do usuário.
    Confirm(Release),
    Downloading(Release),
    /// Extraindo e testando.
    Installing,
    Done(Installed),
    Failed(DownloadError),
}

enum Msg {
    Release(Result<Release, DownloadError>),
    Downloaded,
    Done(Result<Installed, DownloadError>),
}

/// Download em segundo plano: a GUI nunca espera a rede.
#[derive(Debug)]
pub struct DownloadJob {
    pub step: Step,
    pub engines_dir: PathBuf,
    rx: Option<mpsc::Receiver<Msg>>,
    received: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Msg")
    }
}

impl DownloadJob {
    /// Começa consultando a última versão.
    pub fn check(engines_dir: PathBuf, ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = fetch_release(&UreqClient::new());
            let _ = tx.send(Msg::Release(result));
            ctx.request_repaint();
        });
        Self {
            step: Step::Checking,
            engines_dir,
            rx: Some(rx),
            received: Arc::default(),
            total: Arc::default(),
            cancel: Arc::default(),
        }
    }

    /// O usuário confirmou: baixa e instala.
    pub fn confirm(&mut self, ctx: &egui::Context) {
        let Step::Confirm(release) = &self.step else {
            return;
        };
        let release = release.clone();
        let (tx, rx) = mpsc::channel();
        let (received, total, cancel) = (
            Arc::clone(&self.received),
            Arc::clone(&self.total),
            Arc::clone(&self.cancel),
        );
        let dir = self.engines_dir.clone();
        let ctx = ctx.clone();
        let job_release = release.clone();
        std::thread::spawn(move || {
            let mut last_repaint = 0;
            let mut progress = |got: u64, all: Option<u64>| {
                received.store(got, Ordering::Relaxed);
                total.store(all.unwrap_or(0), Ordering::Relaxed);
                // Redesenha a cada ~1 MB para a barra andar sem sobrecarregar.
                if got - last_repaint > 1 << 20 {
                    last_repaint = got;
                    ctx.request_repaint();
                }
                !cancel.load(Ordering::Relaxed)
            };
            let http = UreqClient::new();
            let result = install(&http, &job_release, &dir, &mut |got, all| {
                let go_on = progress(got, all);
                if go_on && all.is_some_and(|a| got >= a) {
                    let _ = tx.send(Msg::Downloaded);
                }
                go_on
            });
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.step = Step::Downloading(release);
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Bytes recebidos e total (0 se desconhecido).
    pub fn progress(&self) -> (u64, u64) {
        (
            self.received.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    /// Recolhe as mensagens da thread. Devolve a engine quando instalada.
    pub fn poll(&mut self) -> Option<Installed> {
        let rx = self.rx.as_ref()?;
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Release(Ok(r)) => self.step = Step::Confirm(r),
                Msg::Release(Err(e)) | Msg::Done(Err(e)) => self.step = Step::Failed(e),
                Msg::Downloaded => self.step = Step::Installing,
                Msg::Done(Ok(installed)) => {
                    self.step = Step::Done(installed.clone());
                    self.rx = None;
                    return Some(installed);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_builds_for_each_system() {
        assert_eq!(
            preferred_for("linux", "x86_64", true, true),
            [
                "stockfish-linux-x86-64-universal",
                "stockfish-ubuntu-x86-64-avx2",
                "stockfish-ubuntu-x86-64-sse41-popcnt",
                "stockfish-ubuntu-x86-64"
            ]
        );
        assert_eq!(
            preferred_for("windows", "x86_64", false, true),
            [
                "stockfish-windows-x86-64-universal",
                "stockfish-windows-x86-64-sse41-popcnt",
                "stockfish-windows-x86-64"
            ]
        );
        assert_eq!(
            preferred_for("macos", "aarch64", false, false),
            [
                "stockfish-macos-universal",
                "stockfish-macos-m1-apple-silicon"
            ]
        );
        assert_eq!(
            preferred_for("linux", "aarch64", false, false),
            ["stockfish-linux-arm64-universal"]
        );
        assert_eq!(preferred_for("freebsd", "x86_64", true, true).len(), 0);
        assert_eq!(
            executable_name("stockfish-windows-x86-64-avx2.zip"),
            "stockfish-windows-x86-64-avx2.exe"
        );
        assert_eq!(
            executable_name("stockfish-linux-x86-64-universal.tar.gz"),
            "stockfish-linux-x86-64-universal"
        );
    }

    #[test]
    fn current_release_layout_is_recognized() {
        // Nomes do Stockfish 19 (pacotes "universal", .tar.gz).
        let json = r#"{"tag_name":"sf_19","assets":[
            {"name":"stockfish-android-arm64-universal.tar.gz","size":1,"browser_download_url":"u1"},
            {"name":"stockfish-linux-x86-64-universal.tar.gz","size":81388977,"browser_download_url":"u2"},
            {"name":"stockfish-macos-universal.tar.gz","size":3,"browser_download_url":"u3"},
            {"name":"stockfish-windows-x86-64-universal.zip","size":4,"browser_download_url":"u4"}]}"#;
        let r = parse_release(json, &preferred_for("linux", "x86_64", true, true)).unwrap();
        assert_eq!(r.version, "19");
        assert_eq!(r.asset, "stockfish-linux-x86-64-universal.tar.gz");
        assert_eq!(r.url, "u2");
        let r = parse_release(json, &preferred_for("macos", "aarch64", false, false)).unwrap();
        assert_eq!(r.asset, "stockfish-macos-universal.tar.gz");
        let r = parse_release(json, &preferred_for("windows", "x86_64", true, true)).unwrap();
        assert_eq!(r.url, "u4");
    }

    const RELEASE: &str = r#"{"tag_name":"sf_17.1","assets":[
        {"name":"stockfish-ubuntu-x86-64.tar","size":80000000,
         "browser_download_url":"https://github.com/x/stockfish-ubuntu-x86-64.tar"},
        {"name":"stockfish-ubuntu-x86-64-avx2.tar","size":81000000,
         "browser_download_url":"https://github.com/x/stockfish-ubuntu-x86-64-avx2.tar"},
        {"name":"stockfish-windows-x86-64-avx2.zip","size":79000000,
         "browser_download_url":"https://github.com/x/stockfish-windows-x86-64-avx2.zip"}]}"#;

    #[test]
    fn chooses_the_best_available_asset() {
        let prefs = preferred_for("linux", "x86_64", true, true);
        let r = parse_release(RELEASE, &prefs).unwrap();
        assert_eq!(r.version, "17.1");
        assert_eq!(r.asset, "stockfish-ubuntu-x86-64-avx2.tar");
        assert_eq!(r.size, 81_000_000);
        // Sem AVX2 cai no pacote genérico (o sse41-popcnt não existe aqui).
        let prefs = preferred_for("linux", "x86_64", false, true);
        assert_eq!(
            parse_release(RELEASE, &prefs).unwrap().asset,
            "stockfish-ubuntu-x86-64.tar"
        );
        let prefs = preferred_for("macos", "aarch64", false, false);
        assert!(matches!(
            parse_release(RELEASE, &prefs),
            Err(DownloadError::NoBuild)
        ));
        assert!(matches!(
            parse_release("{", &prefs),
            Err(DownloadError::BadRelease(_))
        ));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ic-dl-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn extracts_the_executable_from_tar_and_zip() {
        // .tar como o oficial: pasta `stockfish/` com o binário e o código-fonte.
        let mut tar = tar::Builder::new(Vec::new());
        for (name, body) in [
            ("stockfish/src/Makefile", &b"all:"[..]),
            (
                "stockfish/stockfish-ubuntu-x86-64-avx2",
                &b"\x7fELF engine"[..],
            ),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, name, body).unwrap();
        }
        let bytes = tar.into_inner().unwrap();
        let dir = temp_dir("tar");
        let path = extract(&bytes, "stockfish-ubuntu-x86-64-avx2.tar", &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"\x7fELF engine");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        // Nome diferente do pacote: usa o maior arquivo que parece a engine.
        let path = extract(&bytes, "stockfish-ubuntu-x86-64.tar", &dir).unwrap();
        assert!(path.ends_with("stockfish-ubuntu-x86-64-avx2"));
        let _ = std::fs::remove_dir_all(&dir);

        // .tar.gz (Stockfish 18+), sem nenhum executável: erro claro.
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &bytes).unwrap();
        let gz = gz.finish().unwrap();
        let path = extract(&gz, "stockfish-linux-x86-64-universal.tar.gz", &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"\x7fELF engine");
        let mut empty = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(3);
        h.set_cksum();
        empty
            .append_data(&mut h, "stockfish/README.md", &b"doc"[..])
            .unwrap();
        let empty = empty.into_inner().unwrap();
        assert!(matches!(
            extract(&empty, "stockfish-linux-x86-64-universal.tar", &dir),
            Err(DownloadError::NotInArchive)
        ));
        let _ = std::fs::remove_dir_all(dir);

        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("stockfish/stockfish-windows-x86-64-avx2.exe", opts)
            .unwrap();
        std::io::Write::write_all(&mut zip, b"MZ engine").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let dir = temp_dir("zip");
        let path = extract(&bytes, "stockfish-windows-x86-64-avx2.zip", &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"MZ engine");
        let _ = std::fs::remove_dir_all(dir);
    }
}
