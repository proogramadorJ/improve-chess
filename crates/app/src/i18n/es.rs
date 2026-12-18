//! Español.

use super::Strings;

pub const STRINGS: Strings = Strings {
    menu_file: "Archivo",
    menu_game: "Partida",
    menu_board: "Tablero",
    menu_engine: "Motor",
    menu_settings: "Configuración",
    open_pgn: "Abrir PGN…",
    paste_pgn: "Pegar PGN…",
    import_fen: "Importar FEN…",
    save_pgn: "Guardar partida como PGN…",
    copy_pgn: "Copiar PGN",
    copy_fen: "Copiar FEN",
    quit: "Salir",
    new_game: "Nueva partida",
    game_list: "Lista de partidas…",
    flip_board: "Girar tablero",
    show_eval_bar: "Mostrar barra de evaluación",
    start_analysis: "Iniciar análisis",
    stop_analysis: "Detener análisis",
    shutdown_engine: "Cerrar motor",
    configure_engine: "Configurar…",
    language: "Idioma",

    tb_open: "Abrir",
    tb_open_hint: "Abrir PGN",
    tb_paste_pgn: "Pegar PGN",
    tb_fen_hint: "Importar posición FEN",
    tb_save: "Guardar",
    tb_save_hint: "Guardar PGN",
    tb_new: "Nueva",
    tb_flip: "Girar",
    hint_first_move: "Inicio (Home)",
    hint_prev_move: "Jugada anterior (←)",
    hint_next_move: "Jugada siguiente (→)",
    hint_last_move: "Final (End)",
    prev_game: "◀ Partida anterior",
    next_game: "Partida siguiente ▶",
    tb_list: "☰ Lista",

    copy: "Copiar",
    pgn_copied: "PGN copiado al portapapeles.",
    fen_copied: "FEN copiado al portapapeles.",
    pasted_pgn: "PGN pegado",
    no_games_found: "No se encontraron partidas.",
    games_loaded: |n| {
        if n == 1 {
            "1 partida cargada.".to_owned()
        } else {
            format!("{n} partidas cargadas.")
        }
    },
    games_loaded_with_errors: |ok, failed| {
        let games = if ok == 1 {
            "partida cargada"
        } else {
            "partidas cargadas"
        };
        format!("{ok} {games}, {failed} omitida(s) por errores.")
    },
    no_valid_games: |e| format!("No hay partidas válidas: {e}"),
    open_failed: |path, e| format!("No se pudo abrir {path}: {e}"),
    game_saved: |path| format!("Partida guardada en {path}"),
    save_failed: |e| format!("No se pudo guardar: {e}"),

    ok: "Aceptar",
    cancel: "Cancelar",
    save: "Guardar",
    comment_title: "Comentario",
    comment_hint: "Texto del comentario",
    save_game_title: "Guardar partida",

    engine_settings_title: "Configurar motor",
    executable: "Ejecutable:",
    executable_hint: "vacío = detectar automáticamente",
    browse: "Buscar…",
    stockfish_executable: "Ejecutable de Stockfish",
    detected: "Detectado:",
    not_found_on_path: "Stockfish no encontrado en el PATH",
    engine: "Motor:",
    identifying: "Identificando…",
    version: "Versión:",
    not_reported: "no informada",
    author: "Autor:",
    threads: "Hilos:",
    hash_mb: "Hash (MB):",
    download_stockfish: "Descargar Stockfish",
    probe_interrupted: "la identificación se interrumpió",

    analyze: "▶ Analizar",
    stop: "■ Detener",
    fewer_lines: "Menos líneas",
    more_lines: "Más líneas",
    line_count: |n| {
        if n == 1 {
            "1 línea".to_owned()
        } else {
            format!("{n} líneas")
        }
    },
    depth: |d, sel| format!("Prof. {d}/{sel}"),
    click_analyze: "Haz clic en «Analizar» para iniciar Stockfish.",
    insert_line_hint: "Haz clic para añadir a la partida la línea hasta esta jugada",
    eval_bar_hint: |score, depth| format!("Evaluación: {score} (profundidad {depth})"),
    eval_bar_no_analysis: "Sin análisis. Inicia el motor para ver la evaluación.",

    games_window: |name| format!("Partidas — {name}"),
    filter: "Filtrar:",
    game_count: |n| {
        if n == 1 {
            "1 partida".to_owned()
        } else {
            format!("{n} partidas")
        }
    },
    col_white: "Blancas",
    col_black: "Negras",
    col_result: "Resultado",
    col_event: "Evento",
    col_date: "Fecha",
    col_moves: "Jugadas",

    comment_hint_button: "Comentario después de la jugada",
    promote: "⬆ Promover",
    promote_hint: "Promover variante",
    delete: "✂ Eliminar",
    delete_hint: "Eliminar desde esta jugada",

    err_invalid_fen: |d| format!("FEN no válido: {d}"),
    err_illegal_position: |d| format!("Posición ilegal: {d}"),
    err_illegal_move: |mv, fen| format!("Jugada ilegal '{mv}' en la posición {fen}"),
    err_unknown_node: "Jugada no encontrada en el árbol de la partida.",
    err_io: |e| format!("Error de lectura/escritura: {e}"),
    err_in_game: |n, e| format!("Partida {n}: {e}"),
    err_engine_start: |path, e| format!("No se pudo iniciar el motor en {path}: {e}"),
    err_engine_io: |e| format!("Falló la comunicación con el motor: {e}"),
    err_engine_timeout: |s| format!("El motor no respondió al handshake UCI en {s}s."),
    err_engine_terminated: "El motor se cerró inesperadamente.",
    err_engine_not_found: "Stockfish no encontrado. Indica la ruta del ejecutable.",
};
