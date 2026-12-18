//! Localização do executável do Stockfish de forma multiplataforma.

use std::{
    env,
    path::{Path, PathBuf},
};

/// Nomes de executável comuns, por plataforma.
fn candidate_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &[
            "stockfish.exe",
            "stockfish-windows-x86-64-avx2.exe",
            "stockfish-windows-x86-64.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "stockfish",
            "stockfish-macos-m1-apple-silicon",
            "stockfish-macos-x86-64",
        ]
    } else {
        &[
            "stockfish",
            "stockfish-ubuntu-x86-64-avx2",
            "stockfish-ubuntu-x86-64",
        ]
    }
}

/// Diretórios conhecidos onde o Stockfish costuma ser instalado (além do `PATH`).
fn well_known_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    } else if cfg!(unix) {
        dirs.push(PathBuf::from("/usr/games"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/snap/bin"));
    } else if cfg!(windows)
        && let Some(pf) = env::var_os("ProgramFiles")
    {
        dirs.push(Path::new(&pf).join("Stockfish"));
    }
    // Pasta `engines/` ao lado do executável do programa (distribuição portátil).
    if let Some(exe_dir) = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        dirs.push(exe_dir.join("engines"));
    }
    dirs
}

/// Procura o Stockfish no `PATH` e em diretórios conhecidos.
pub fn find_stockfish() -> Option<PathBuf> {
    let path_dirs = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();

    path_dirs
        .into_iter()
        .chain(well_known_dirs())
        .flat_map(|dir| candidate_names().iter().map(move |name| dir.join(name)))
        .find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}
