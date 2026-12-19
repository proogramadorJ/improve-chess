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
    import_chess_com: "Importar do Chess.com…",
    chess_com_title: "Importar do Chess.com",
    username: "Usuário",
    my_accounts_hint: "Suas contas (Configurações → Minhas contas)",
    period: "Período",
    period_last_month: "Último mês",
    period_months: |n| format!("Últimos {n} meses"),
    period_all: "Todas as partidas",
    time_control: "Ritmo",
    tc_bullet: "Bullet",
    tc_blitz: "Blitz",
    tc_rapid: "Rápida",
    tc_daily: "Diária",
    import: "Importar",
    import_connecting: "Conectando…",
    import_progress: |done, total, games| {
        format!(
            "{done} de {total} meses baixados, {games} {}",
            if games == 1 { "partida" } else { "partidas" }
        )
    },
    import_cancelled: "Importação cancelada.",
    import_no_games: "Nenhuma partida no período e ritmo escolhidos.",
    add_to_my_accounts: "Adicionar às minhas contas",
    my_accounts: "Minhas contas…",
    accounts_title: "Minhas contas",
    accounts_intro: "Seus usuários e nomes identificam as suas partidas, sejam importadas de arquivos PGN, do Chess.com ou do Lichess.",
    accounts_chess_com: "Usuários do Chess.com",
    accounts_lichess: "Usuários do Lichess",
    accounts_names: "Nomes em arquivos PGN (partidas presenciais)",
    accounts_names_hint: "ex.: Silva, Pedro",
    accounts_none: "Nenhum ainda.",
    add: "Adicionar",
    remove: "Remover",
    orient_to_me: "Mostrar minhas partidas do meu lado do tabuleiro",
    close: "Fechar",
    col_me: "Você",
    outcome_win: "Vitória",
    outcome_draw: "Empate",
    outcome_loss: "Derrota",
    only_my_games: "Só minhas partidas",
    col_opening: "Abertura",
    all_openings: "Todas as aberturas",
    opening_unknown: "Sem abertura informada",
    download_stockfish_button: "Baixar o Stockfish…",
    download_title: "Baixar o Stockfish",
    download_checking: "Procurando a versão mais recente do Stockfish…",
    download_question: |v| format!("Baixar o Stockfish {v} para este computador?"),
    download_file: "Arquivo",
    download_size: "Tamanho",
    download_source: "Origem",
    download_destination: "Salvo em",
    download_confirm: "Baixar",
    downloading: |f| format!("Baixando {f}…"),
    download_installing: "Extraindo e testando a engine…",
    download_done: |n| format!("{n} foi instalado e selecionado."),
    err_download_no_build: "Não há versão oficial do Stockfish para este sistema. Baixe pelo site.",
    err_download_bad_release: |e| format!("Resposta inesperada do GitHub: {e}"),
    err_download_not_in_archive: "A engine não foi encontrada no pacote baixado.",
    err_download_archive: |e| format!("Não foi possível abrir o pacote: {e}"),
    err_download_io: |e| format!("Não foi possível salvar a engine: {e}"),
    err_download_not_engine: |e| format!("O arquivo baixado não funcionou como engine: {e}"),
    engines_list: "Engines",
    engine_in_use: "em uso",
    add_engine: "Adicionar engine…",
    add_detected: "Adicionar o Stockfish detectado",
    remove_engine: "Remover",
    use_engine: "Usar esta engine",
    engine_name: "Nome",
    no_engines: "Nenhuma engine cadastrada. Adicione uma ou baixe o Stockfish.",
    uci_options: "Opções da engine (UCI)",
    options_after_probe: "As opções aparecem depois que a engine é identificada.",
    no_uci_options: "Esta engine não declara outras opções.",
    option_default: |v| {
        if v.is_empty() {
            "Padrão: (vazio)".to_owned()
        } else {
            format!("Padrão: {v}")
        }
    },
    reset_options: "Restaurar padrões",
    engine_starting: "Iniciando a engine…",
    tree_open_games: "Ver partidas",
    tree_open_games_hint: "Listar as partidas que chegam a esta posição (com o filtro atual)",
    tree_move_games_hint: "Listar as partidas em que este lance foi jogado",
    position_games: |line| format!("Posição após {line}"),
    position_games_start: "Posição inicial",
    tab_engine: "Engine",
    tab_tree: "Árvore de aberturas",
    tree_filter_all: "Todas as partidas",
    tree_filter_mine: "Minhas partidas",
    tree_filter_mine_white: "Minhas de brancas",
    tree_filter_mine_black: "Minhas de pretas",
    tree_total: |n| {
        if n == 1 {
            "1 partida nesta posição".to_owned()
        } else {
            format!("{n} partidas nesta posição")
        }
    },
    tree_col_move: "Lance",
    tree_col_games: "Partidas",
    tree_col_results: "Resultados",
    tree_col_score: "Pontos",
    tree_col_last: "Última vez",
    tree_results_hint_white: "Vitórias das brancas / empates / vitórias das pretas",
    tree_results_hint_mine: "Suas vitórias / empates / derrotas",
    tree_play_hint: "Jogar este lance no tabuleiro",
    tree_empty: "Nenhuma partida da sua base chega a esta posição.",
    tree_beyond_index: "A árvore cobre os primeiros 30 lances de cada partida.",
    tree_no_store: "A árvore de aberturas usa a sua base de partidas, que não pôde ser aberta.",
    tree_need_profile: "Cadastre suas contas ou nomes em PGN para a árvore achar as suas partidas.",
    my_database: "Minha base",
    open_my_database: "Minha base…",
    tb_database: "Base",
    tb_database_hint: "Abrir as partidas salvas na sua base",
    import_pgn_to_db: "Importar PGN para a minha base…",
    save_to_db: "Salvar na minha base",
    add_all_to_db: "Adicionar todas à minha base",
    game_saved_to_db: "Partida salva na sua base.",
    game_already_in_db: "Esta partida já está na sua base.",
    db_empty: "Sua base está vazia. Importe partidas do Chess.com ou de um arquivo PGN (menu Arquivo).",
    period_since_last: |m| format!("Desde a última importação ({m})"),
    import_report: |added, existing| {
        let new = match added {
            0 => "Nenhuma partida nova".to_owned(),
            1 => "1 partida nova importada".to_owned(),
            n => format!("{n} partidas novas importadas"),
        };
        if existing == 0 {
            format!("{new}.")
        } else {
            format!(
                "{new}; {existing} já {} na sua base.",
                if existing == 1 { "estava" } else { "estavam" }
            )
        }
    },
    import_skipped: |n| format!("{n} com erro ignorada(s)."),
    db_unavailable: |e| format!("Não foi possível abrir a base de partidas: {e}"),
    err_db: |e| format!("Erro na base de partidas: {e}"),
    err_db_not_found: "A partida não está mais na base.",
    err_db_corrupt: |e| format!("Não foi possível ler uma partida salva: {e}"),
    err_db_too_new: "A base foi criada por uma versão mais nova do Improve Chess. Atualize o programa.",
    my_score: |w, d, l| format!("Você: +{w} ={d} -{l}"),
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
    err_network: |e| format!("Não foi possível conectar: {e}"),
    err_http: |s| format!("O servidor respondeu com erro (HTTP {s})."),
    err_user_not_found: |u| format!("Usuário \"{u}\" não encontrado."),
    err_invalid_username: |u| format!("Nome de usuário inválido: \"{u}\"."),
    err_rate_limited: "Muitas requisições. Aguarde um minuto e tente de novo.",
    err_invalid_response: |e| format!("Resposta inesperada do servidor: {e}"),
};
