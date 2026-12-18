//! Português do Brasil.

use super::Strings;

pub const STRINGS: Strings = Strings {
    menu_file: "Arquivo",
    menu_game: "Partida",
    menu_board: "Tabuleiro",
    menu_engine: "Engine",
    menu_settings: "Configurações",
    open_pgn: "Abrir PGN…",
    paste_pgn: "Colar PGN…",
    import_fen: "Importar FEN…",
    save_pgn: "Salvar partida como PGN…",
    copy_pgn: "Copiar PGN",
    copy_fen: "Copiar FEN",
    quit: "Sair",
    new_game: "Nova partida",
    game_list: "Lista de partidas…",
    flip_board: "Girar tabuleiro",
    show_eval_bar: "Mostrar barra de avaliação",
    start_analysis: "Iniciar análise",
    stop_analysis: "Parar análise",
    shutdown_engine: "Encerrar engine",
    configure_engine: "Configurar…",
    language: "Idioma",

    tb_open: "Abrir",
    tb_open_hint: "Abrir PGN",
    tb_paste_pgn: "Colar PGN",
    tb_fen_hint: "Importar posição FEN",
    tb_save: "Salvar",
    tb_save_hint: "Salvar PGN",
    tb_new: "Nova",
    tb_flip: "Girar",
    hint_first_move: "Início (Home)",
    hint_prev_move: "Lance anterior (←)",
    hint_next_move: "Próximo lance (→)",
    hint_last_move: "Fim (End)",
    prev_game: "◀ Partida anterior",
    next_game: "Próxima partida ▶",
    tb_list: "☰ Lista",

    copy: "Copiar",
    pgn_copied: "PGN copiado para a área de transferência.",
    fen_copied: "FEN copiada para a área de transferência.",
    pasted_pgn: "PGN colado",
    no_games_found: "Nenhuma partida encontrada.",
    games_loaded: |n| {
        if n == 1 {
            "1 partida carregada.".to_owned()
        } else {
            format!("{n} partidas carregadas.")
        }
    },
    games_loaded_with_errors: |ok, failed| {
        let games = if ok == 1 {
            "partida carregada"
        } else {
            "partidas carregadas"
        };
        format!("{ok} {games}, {failed} ignorada(s) por erro.")
    },
    no_valid_games: |e| format!("Nenhuma partida válida: {e}"),
    open_failed: |path, e| format!("Erro ao abrir {path}: {e}"),
    game_saved: |path| format!("Partida salva em {path}"),
    save_failed: |e| format!("Erro ao salvar: {e}"),

    ok: "OK",
    cancel: "Cancelar",
    save: "Salvar",
    comment_title: "Comentário",
    comment_hint: "Texto do comentário",
    save_game_title: "Salvar partida",

    engine_settings_title: "Configurar engine",
    executable: "Executável:",
    executable_hint: "vazio = detectar automaticamente",
    browse: "Procurar…",
    stockfish_executable: "Executável do Stockfish",
    detected: "Detectado:",
    not_found_on_path: "Stockfish não encontrado no PATH",
    engine: "Engine:",
    identifying: "Identificando…",
    version: "Versão:",
    not_reported: "não informada",
    author: "Autor:",
    threads: "Threads:",
    hash_mb: "Hash (MB):",
    download_stockfish: "Baixar o Stockfish",
    probe_interrupted: "a identificação foi interrompida",

    analyze: "▶ Analisar",
    stop: "■ Parar",
    fewer_lines: "Menos linhas",
    more_lines: "Mais linhas",
    line_count: |n| {
        if n == 1 {
            "1 linha".to_owned()
        } else {
            format!("{n} linhas")
        }
    },
    depth: |d, sel| format!("Prof. {d}/{sel}"),
    click_analyze: "Clique em “Analisar” para iniciar o Stockfish.",
    insert_line_hint: "Clique para inserir na partida a linha até este lance",
    eval_bar_hint: |score, depth| format!("Avaliação: {score} (profundidade {depth})"),
    eval_bar_no_analysis: "Sem análise. Inicie a engine para ver a avaliação.",

    games_window: |name| format!("Partidas — {name}"),
    filter: "Filtrar:",
    game_count: |n| {
        if n == 1 {
            "1 partida".to_owned()
        } else {
            format!("{n} partidas")
        }
    },
    col_white: "Brancas",
    col_black: "Pretas",
    col_result: "Resultado",
    col_event: "Evento",
    col_date: "Data",
    col_moves: "Lances",

    comment_hint_button: "Comentário após o lance",
    promote: "⬆ Promover",
    promote_hint: "Promover variante",
    delete: "✂ Excluir",
    delete_hint: "Excluir a partir deste lance",

    err_invalid_fen: |d| format!("FEN inválida: {d}"),
    err_illegal_position: |d| format!("Posição ilegal: {d}"),
    err_illegal_move: |mv, fen| format!("Lance ilegal '{mv}' na posição {fen}"),
    err_unknown_node: "Lance não encontrado na árvore da partida.",
    err_io: |e| format!("Erro de leitura/gravação: {e}"),
    err_in_game: |n, e| format!("Partida {n}: {e}"),
    err_engine_start: |path, e| format!("Não foi possível iniciar a engine em {path}: {e}"),
    err_engine_io: |e| format!("Falha de comunicação com a engine: {e}"),
    err_engine_timeout: |s| format!("A engine não respondeu ao handshake UCI em {s}s."),
    err_engine_terminated: "A engine encerrou inesperadamente.",
    err_engine_not_found: "Stockfish não encontrado. Informe o caminho do executável.",
};
