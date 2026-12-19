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
    import_chess_com: "Importar de Chess.com…",
    chess_com_title: "Importar de Chess.com",
    username: "Usuario",
    my_accounts_hint: "Tus cuentas (Ajustes → Mis cuentas)",
    period: "Período",
    period_last_month: "Último mes",
    period_months: |n| format!("Últimos {n} meses"),
    period_all: "Todas las partidas",
    time_control: "Ritmo",
    tc_bullet: "Bullet",
    tc_blitz: "Blitz",
    tc_rapid: "Rápida",
    tc_daily: "Diaria",
    import: "Importar",
    import_connecting: "Conectando…",
    import_progress: |done, total, games| {
        format!(
            "{done} de {total} meses descargados, {games} {}",
            if games == 1 { "partida" } else { "partidas" }
        )
    },
    import_cancelled: "Importación cancelada.",
    import_no_games: "Ninguna partida en el período y ritmo elegidos.",
    add_to_my_accounts: "Añadir a mis cuentas",
    my_accounts: "Mis cuentas…",
    accounts_title: "Mis cuentas",
    accounts_intro: "Tus usuarios y nombres identifican tus partidas, ya sean importadas de archivos PGN, de Chess.com o de Lichess.",
    accounts_chess_com: "Usuarios de Chess.com",
    accounts_lichess: "Usuarios de Lichess",
    accounts_names: "Nombres en archivos PGN (partidas presenciales)",
    accounts_names_hint: "ej.: García, Juan",
    accounts_none: "Ninguno todavía.",
    add: "Añadir",
    remove: "Quitar",
    orient_to_me: "Mostrar mis partidas desde mi lado del tablero",
    close: "Cerrar",
    col_me: "Tú",
    outcome_win: "Victoria",
    outcome_draw: "Tablas",
    outcome_loss: "Derrota",
    only_my_games: "Solo mis partidas",
    col_opening: "Apertura",
    all_openings: "Todas las aperturas",
    opening_unknown: "Sin apertura indicada",
    download_stockfish_button: "Descargar Stockfish…",
    download_title: "Descargar Stockfish",
    download_checking: "Buscando la versión más reciente de Stockfish…",
    download_question: |v| format!("¿Descargar Stockfish {v} para este ordenador?"),
    download_file: "Archivo",
    download_size: "Tamaño",
    download_source: "Origen",
    download_destination: "Se guarda en",
    download_confirm: "Descargar",
    downloading: |f| format!("Descargando {f}…"),
    download_installing: "Extrayendo y probando el motor…",
    download_done: |n| format!("{n} se instaló y está seleccionado."),
    err_download_no_build: "No hay versión oficial de Stockfish para este sistema. Descárgala del sitio web.",
    err_download_bad_release: |e| format!("Respuesta inesperada de GitHub: {e}"),
    err_download_not_in_archive: "No se encontró el motor dentro del paquete descargado.",
    err_download_archive: |e| format!("No se pudo abrir el paquete: {e}"),
    err_download_io: |e| format!("No se pudo guardar el motor: {e}"),
    err_download_not_engine: |e| format!("El archivo descargado no funcionó como motor: {e}"),
    engines_list: "Motores",
    engine_in_use: "en uso",
    add_engine: "Añadir motor…",
    add_detected: "Añadir el Stockfish detectado",
    remove_engine: "Quitar",
    use_engine: "Usar este motor",
    engine_name: "Nombre",
    no_engines: "Ningún motor todavía. Añade uno o descarga Stockfish.",
    uci_options: "Opciones del motor (UCI)",
    options_after_probe: "Las opciones aparecen cuando se identifica el motor.",
    no_uci_options: "Este motor no declara otras opciones.",
    option_default: |v| {
        if v.is_empty() {
            "Predeterminado: (vacío)".to_owned()
        } else {
            format!("Predeterminado: {v}")
        }
    },
    reset_options: "Restaurar valores predeterminados",
    engine_starting: "Iniciando el motor…",
    tree_open_games: "Ver partidas",
    tree_open_games_hint: "Listar las partidas que llegan a esta posición (con el filtro actual)",
    tree_move_games_hint: "Listar las partidas en las que se jugó esta jugada",
    position_games: |line| format!("Posición tras {line}"),
    position_games_start: "Posición inicial",
    tab_engine: "Motor",
    tab_tree: "Árbol de aperturas",
    tree_filter_all: "Todas las partidas",
    tree_filter_mine: "Mis partidas",
    tree_filter_mine_white: "Mis partidas con blancas",
    tree_filter_mine_black: "Mis partidas con negras",
    tree_total: |n| {
        if n == 1 {
            "1 partida en esta posición".to_owned()
        } else {
            format!("{n} partidas en esta posición")
        }
    },
    tree_col_move: "Jugada",
    tree_col_games: "Partidas",
    tree_col_results: "Resultados",
    tree_col_score: "Puntos",
    tree_col_last: "Última vez",
    tree_results_hint_white: "Victorias de blancas / tablas / victorias de negras",
    tree_results_hint_mine: "Tus victorias / tablas / derrotas",
    tree_play_hint: "Jugar esta jugada en el tablero",
    tree_empty: "Ninguna partida de tu base llega a esta posición.",
    tree_beyond_index: "El árbol cubre las primeras 30 jugadas de cada partida.",
    tree_no_store: "El árbol de aperturas usa tu base de partidas, que no se pudo abrir.",
    tree_need_profile: "Añade tus cuentas o nombres en PGN para que el árbol encuentre tus partidas.",
    my_database: "Mi base",
    open_my_database: "Mi base…",
    tb_database: "Base",
    tb_database_hint: "Abrir las partidas guardadas en tu base",
    import_pgn_to_db: "Importar PGN a mi base…",
    save_to_db: "Guardar en mi base",
    add_all_to_db: "Añadir todas a mi base",
    game_saved_to_db: "Partida guardada en tu base.",
    game_already_in_db: "Esta partida ya está en tu base.",
    db_empty: "Tu base está vacía. Importa partidas de Chess.com o de un archivo PGN (menú Archivo).",
    period_since_last: |m| format!("Desde la última importación ({m})"),
    import_report: |added, existing| {
        let new = match added {
            0 => "Ninguna partida nueva".to_owned(),
            1 => "1 partida nueva importada".to_owned(),
            n => format!("{n} partidas nuevas importadas"),
        };
        if existing == 0 {
            format!("{new}.")
        } else {
            format!(
                "{new}; {existing} ya {} en tu base.",
                if existing == 1 { "estaba" } else { "estaban" }
            )
        }
    },
    import_skipped: |n| format!("{n} con errores ignorada(s)."),
    db_unavailable: |e| format!("No se pudo abrir la base de partidas: {e}"),
    err_db: |e| format!("Error en la base de partidas: {e}"),
    err_db_not_found: "La partida ya no está en la base.",
    err_db_corrupt: |e| format!("No se pudo leer una partida guardada: {e}"),
    err_db_too_new: "La base fue creada por una versión más reciente de Improve Chess. Actualiza el programa.",
    my_score: |w, d, l| format!("Tú: +{w} ={d} -{l}"),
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
    err_network: |e| format!("No se pudo conectar: {e}"),
    err_http: |s| format!("El servidor respondió con un error (HTTP {s})."),
    err_user_not_found: |u| format!("Usuario \"{u}\" no encontrado."),
    err_invalid_username: |u| format!("Nombre de usuario no válido: \"{u}\"."),
    err_rate_limited: "Demasiadas solicitudes. Espera un minuto y vuelve a intentarlo.",
    err_invalid_response: |e| format!("Respuesta inesperada del servidor: {e}"),
};
