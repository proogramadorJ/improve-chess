//! English (default language).

use super::Strings;

pub const STRINGS: Strings = Strings {
    menu_file: "File",
    menu_game: "Game",
    menu_board: "Board",
    menu_engine: "Engine",
    menu_settings: "Settings",
    open_pgn: "Open PGN…",
    paste_pgn: "Paste PGN…",
    import_fen: "Import FEN…",
    save_pgn: "Save game as PGN…",
    copy_pgn: "Copy PGN",
    copy_fen: "Copy FEN",
    quit: "Quit",
    new_game: "New game",
    game_list: "Game list…",
    flip_board: "Flip board",
    show_eval_bar: "Show evaluation bar",
    start_analysis: "Start analysis",
    stop_analysis: "Stop analysis",
    shutdown_engine: "Shut down engine",
    configure_engine: "Configure…",
    language: "Language",

    tb_open: "Open",
    tb_open_hint: "Open PGN",
    tb_paste_pgn: "Paste PGN",
    tb_fen_hint: "Import FEN position",
    tb_save: "Save",
    tb_save_hint: "Save PGN",
    tb_new: "New",
    tb_flip: "Flip",
    hint_first_move: "Start (Home)",
    hint_prev_move: "Previous move (←)",
    hint_next_move: "Next move (→)",
    hint_last_move: "End (End)",
    prev_game: "◀ Previous game",
    next_game: "Next game ▶",
    tb_list: "☰ List",

    copy: "Copy",
    pgn_copied: "PGN copied to the clipboard.",
    fen_copied: "FEN copied to the clipboard.",
    pasted_pgn: "Pasted PGN",
    no_games_found: "No games found.",
    games_loaded: |n| {
        if n == 1 {
            "1 game loaded.".to_owned()
        } else {
            format!("{n} games loaded.")
        }
    },
    games_loaded_with_errors: |ok, failed| {
        let games = if ok == 1 { "game" } else { "games" };
        format!("{ok} {games} loaded, {failed} skipped because of errors.")
    },
    no_valid_games: |e| format!("No valid games: {e}"),
    open_failed: |path, e| format!("Could not open {path}: {e}"),
    game_saved: |path| format!("Game saved to {path}"),
    save_failed: |e| format!("Could not save: {e}"),

    ok: "OK",
    cancel: "Cancel",
    save: "Save",
    comment_title: "Comment",
    comment_hint: "Comment text",
    save_game_title: "Save game",

    engine_settings_title: "Engine settings",
    executable: "Executable:",
    executable_hint: "empty = detect automatically",
    browse: "Browse…",
    stockfish_executable: "Stockfish executable",
    engine: "Engine:",
    identifying: "Identifying…",
    version: "Version:",
    not_reported: "not reported",
    author: "Author:",
    threads: "Threads:",
    hash_mb: "Hash (MB):",
    download_stockfish: "Download Stockfish",
    probe_interrupted: "identification was interrupted",

    analyze: "▶ Analyze",
    stop: "■ Stop",
    fewer_lines: "Fewer lines",
    more_lines: "More lines",
    line_count: |n| {
        if n == 1 {
            "1 line".to_owned()
        } else {
            format!("{n} lines")
        }
    },
    depth: |d, sel| format!("Depth {d}/{sel}"),
    click_analyze: "Click “Analyze” to start Stockfish.",
    insert_line_hint: "Click to add the line up to this move to the game",
    import_chess_com: "Import from Chess.com…",
    chess_com_title: "Import from Chess.com",
    username: "Username",
    my_accounts_hint: "Your accounts (Settings → My accounts)",
    period: "Period",
    period_last_month: "Last month",
    period_months: |n| format!("Last {n} months"),
    period_all: "All games",
    time_control: "Time control",
    tc_bullet: "Bullet",
    tc_blitz: "Blitz",
    tc_rapid: "Rapid",
    tc_daily: "Daily",
    import: "Import",
    import_connecting: "Connecting…",
    import_progress: |done, total, games| {
        format!(
            "Month {done} of {total} downloaded, {games} {}",
            if games == 1 { "game" } else { "games" }
        )
    },
    import_cancelled: "Import cancelled.",
    import_no_games: "No games match the selected period and time control.",
    add_to_my_accounts: "Add to my accounts",
    my_accounts: "My accounts…",
    accounts_title: "My accounts",
    accounts_intro: "Your usernames and names identify your games, whether imported from PGN files, Chess.com or Lichess.",
    accounts_chess_com: "Chess.com usernames",
    accounts_lichess: "Lichess usernames",
    accounts_names: "Names in PGN files (over-the-board games)",
    accounts_names_hint: "e.g. Smith, John",
    accounts_none: "None yet.",
    add: "Add",
    remove: "Remove",
    orient_to_me: "Show my games from my side of the board",
    close: "Close",
    col_me: "You",
    outcome_win: "Win",
    outcome_draw: "Draw",
    outcome_loss: "Loss",
    only_my_games: "Only my games",
    col_opening: "Opening",
    all_openings: "All openings",
    opening_unknown: "No opening info",
    download_stockfish_button: "Download Stockfish…",
    download_title: "Download Stockfish",
    download_checking: "Looking up the latest Stockfish release…",
    download_question: |v| format!("Download Stockfish {v} for this computer?"),
    download_file: "File",
    download_size: "Size",
    download_source: "Source",
    download_destination: "Saved in",
    download_confirm: "Download",
    downloading: |f| format!("Downloading {f}…"),
    download_installing: "Extracting and testing the engine…",
    download_done: |n| format!("{n} is installed and selected."),
    err_download_no_build: "There is no official Stockfish build for this system. Download it from the website.",
    err_download_bad_release: |e| format!("Unexpected answer from GitHub: {e}"),
    err_download_not_in_archive: "The engine was not found inside the downloaded package.",
    err_download_archive: |e| format!("Could not open the package: {e}"),
    err_download_io: |e| format!("Could not save the engine: {e}"),
    err_download_not_engine: |e| format!("The downloaded file did not work as an engine: {e}"),
    engines_list: "Engines",
    engine_in_use: "in use",
    add_engine: "Add engine…",
    add_detected: "Add detected Stockfish",
    remove_engine: "Remove",
    use_engine: "Use this engine",
    engine_name: "Name",
    no_engines: "No engine yet. Add one or download Stockfish.",
    uci_options: "Engine options (UCI)",
    options_after_probe: "The options appear once the engine is identified.",
    no_uci_options: "This engine declares no other options.",
    option_default: |v| {
        if v.is_empty() {
            "Default: (empty)".to_owned()
        } else {
            format!("Default: {v}")
        }
    },
    reset_options: "Restore defaults",
    engine_starting: "Starting the engine…",
    tree_open_games: "Show games",
    tree_open_games_hint: "List the games that reach this position (with the current filter)",
    tree_move_games_hint: "List the games where this move was played",
    position_games: |line| format!("Position after {line}"),
    position_games_start: "Starting position",
    tab_engine: "Engine",
    tab_tree: "Opening tree",
    tree_filter_all: "All games",
    tree_filter_mine: "My games",
    tree_filter_mine_white: "My games as White",
    tree_filter_mine_black: "My games as Black",
    tree_total: |n| {
        if n == 1 {
            "1 game in this position".to_owned()
        } else {
            format!("{n} games in this position")
        }
    },
    tree_col_move: "Move",
    tree_col_games: "Games",
    tree_col_results: "Results",
    tree_col_score: "Score",
    tree_col_last: "Last played",
    tree_results_hint_white: "White wins / draws / Black wins",
    tree_results_hint_mine: "Your wins / draws / losses",
    tree_play_hint: "Play this move on the board",
    tree_empty: "No game in your database reaches this position.",
    tree_beyond_index: "The tree covers the first 30 moves of each game.",
    tree_no_store: "The opening tree uses your game database, which could not be opened.",
    tree_need_profile: "Add your accounts or PGN names so the tree can find your games.",
    my_database: "My database",
    open_my_database: "My database…",
    tb_database: "Database",
    tb_database_hint: "Open the games saved in your database",
    import_pgn_to_db: "Import PGN into my database…",
    save_to_db: "Save to my database",
    add_all_to_db: "Add all to my database",
    game_saved_to_db: "Game saved to your database.",
    game_already_in_db: "This game is already in your database.",
    db_empty: "Your database is empty. Import games from Chess.com or from a PGN file (File menu).",
    period_since_last: |m| format!("Since last import ({m})"),
    import_report: |added, existing| {
        let new = match added {
            0 => "No new games".to_owned(),
            1 => "1 new game imported".to_owned(),
            n => format!("{n} new games imported"),
        };
        if existing == 0 {
            format!("{new}.")
        } else {
            format!(
                "{new}; {existing} {} already in your database.",
                if existing == 1 { "was" } else { "were" }
            )
        }
    },
    import_skipped: |n| format!("{n} with errors ignored."),
    db_unavailable: |e| format!("Could not open your game database: {e}"),
    err_db: |e| format!("Database error: {e}"),
    err_db_not_found: "The game is no longer in the database.",
    err_db_corrupt: |e| format!("A stored game could not be read: {e}"),
    err_db_too_new: "The database was created by a newer version of Improve Chess. Update the app.",
    my_score: |w, d, l| format!("You: +{w} ={d} -{l}"),
    eval_bar_hint: |score, depth| format!("Evaluation: {score} (depth {depth})"),
    eval_bar_no_analysis: "No analysis. Start the engine to see the evaluation.",

    games_window: |name| format!("Games — {name}"),
    filter: "Filter:",
    game_count: |n| {
        if n == 1 {
            "1 game".to_owned()
        } else {
            format!("{n} games")
        }
    },
    col_white: "White",
    col_black: "Black",
    col_result: "Result",
    col_event: "Event",
    col_date: "Date",
    col_moves: "Moves",

    comment_hint_button: "Comment after the move",
    promote: "⬆ Promote",
    promote_hint: "Promote variation",
    delete: "✂ Delete",
    delete_hint: "Delete from this move on",

    err_invalid_fen: |d| format!("Invalid FEN: {d}"),
    err_illegal_position: |d| format!("Illegal position: {d}"),
    err_illegal_move: |mv, fen| format!("Illegal move '{mv}' in position {fen}"),
    err_unknown_node: "Move not found in the game tree.",
    err_io: |e| format!("Read/write error: {e}"),
    err_in_game: |n, e| format!("Game {n}: {e}"),
    err_engine_start: |path, e| format!("Could not start the engine at {path}: {e}"),
    err_engine_io: |e| format!("Communication with the engine failed: {e}"),
    err_engine_timeout: |s| format!("The engine did not answer the UCI handshake within {s}s."),
    err_engine_terminated: "The engine terminated unexpectedly.",
    err_engine_not_found: "Stockfish not found. Set the executable path.",
    err_network: |e| format!("Could not connect: {e}"),
    err_http: |s| format!("The server returned an error (HTTP {s})."),
    err_user_not_found: |u| format!("User \"{u}\" not found."),
    err_invalid_username: |u| format!("Invalid username: \"{u}\"."),
    err_rate_limited: "Too many requests. Wait a minute and try again.",
    err_invalid_response: |e| format!("Unexpected server response: {e}"),
};
