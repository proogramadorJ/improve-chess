# CLAUDE.md

Guia para trabalhar neste repositório.

## O projeto

**Improve Chess** é um aplicativo desktop em Rust para estudar e melhorar no
xadrez: importar partidas (PGN, FEN; futuramente Lichess e Chess.com), navegar e
anotar a notação e analisar com o Stockfish. A interface é inspirada no
ChessBase Reader (tabuleiro à esquerda; notação e engine à direita), em versão
mais simples. Roda em **Linux, Windows e macOS**.

O roadmap e o status estão em [`todo-list.md`](todo-list.md): **marque `[x]` ao
concluir um item** e acrescente novos itens quando surgirem.

## Comandos

```bash
cargo run                                   # abre o app
cargo run -- assets/samples/evergreen.pgn   # abre com um PGN
cargo test --workspace                      # todos os testes
cargo test -p ic-engine -- --ignored        # testes contra o Stockfish real (se instalado)
cargo clippy --workspace --all-targets      # lints (pedantic), deve ficar sem warnings
cargo fmt --all                             # formatação
RUST_LOG=uci=trace cargo run                # mostra o tráfego UCI com a engine
IC_SCREENSHOT=/tmp/shot.ppm cargo run -- arquivo.pgn   # grava a janela e fecha (só debug)
IC_DEV_OPEN=engine cargo run                # abre direto a janela "Configurar engine" (só debug)
IC_DEV_OPEN=promotion cargo run             # abre o seletor de promoção (só debug)
IC_DEV_OPEN=download cargo run              # consulta o GitHub e mostra a confirmação do download (não baixa)
IC_DEV_OPEN=download IC_DEV_CONFIRM=1 cargo run  # baixa e instala de verdade (~80 MB)
IC_DEV_OPEN=analysis IC_DEV_PLY=31 cargo run -- arquivo.pgn  # vai ao lance 31 e inicia a análise (só debug)
IC_DEV_OPEN=accounts cargo run              # abre "Minhas contas" (também: chess_com, game_list, database; só debug)
IC_DB=/tmp/teste.db cargo run               # usa outra base de partidas (testes)
IC_DEV_OPEN=tree IC_DEV_PLY=2 cargo run -- arquivo.pgn  # abre a aba da árvore de aberturas (só debug)
IC_DEV_OPEN=tree_games IC_DEV_PLY=2 IC_DEV_MOVE=c2c3 cargo run -- arquivo.pgn  # lista as partidas do lance e abre a 1ª (só debug)
python3 assets/icon/make_icon.py            # regera o ícone (Pillow)
IC_DEV_OPEN=chess_com IC_DEV_USER=hikaru IC_SCREENSHOT_WAIT=20 IC_SCREENSHOT=/tmp/s.ppm cargo run  # importa o último mês e captura
cargo test -p ic-import -- --ignored        # teste contra a API real do Chess.com (rede)
```

Antes de considerar uma tarefa pronta: `cargo fmt --all`, `cargo clippy
--workspace --all-targets` sem warnings e `cargo test --workspace` passando. O
CI roda isso com `-D warnings` nas três plataformas.

## Arquitetura

Workspace Cargo em `crates/`, com dependências em uma só direção:

```
improve-chess (app, GUI egui/eframe)
  ├── ic-db      (base SQLite)  ──> ic-import
  ├── ic-import  (PGN/FEN, fontes online)  ──┐
  ├── ic-engine  (UCI, Stockfish)          ──┼──> ic-core (modelo de domínio)
  └── ic-core                              ──┘        └── shakmaty (regras)
```

- **`ic-core`** — modelo puro, sem I/O nem GUI. `Game` = `Headers` + árvore de
  lances em arena (`Vec<MoveNode>`, referenciada por `NodeId`; `NodeId::ROOT` é
  a posição inicial). Em cada nó, `children[0]` é a linha principal e os demais
  são variantes. Cada nó guarda a posição *após* o lance e a SAN já calculada.
  Nós excluídos ficam órfãos na arena para manter os `NodeId` estáveis.
  `annotation` separa comandos PGN (`[%clk ...]`) do texto do comentário
  (ficam em `MoveNode::commands` e voltam ao salvar); `player::PlayerProfile`
  reconhece as partidas do usuário (contas por plataforma, deduzida de `Site`;
  nomes de PGN comparados sem ordem/pontuação). `opening::Opening` lê a
  abertura das tags (`Opening` do Lichess, nome extraído de `ECOUrl` do
  Chess.com, `ECO`) e `opening::family` agrupa as variantes.
  `opening_book` embute `assets/openings/*.tsv` (lista do Lichess, CC0) e
  classifica pela posição mais avançada conhecida (hash Zobrist, pega
  transposições); `game_opening`/`opening_at` usam a base e recorrem às tags
  só em partidas que não começam na posição inicial. No app, as aberturas do
  banco ficam em cache (`database_openings`), recalculadas ao carregar/editar.
- **`ic-import`** — `pgn::read_pgn` (visitor do `pgn-reader`, tolera partidas
  inválidas e devolve os erros em `ParsedGames::errors`), `pgn::write_pgn`,
  `fen::import_fen`, o trait `source::GameSource` (síncrono, com callback de
  progresso que pode cancelar) e `chesscom::ChessCom` (API pública: um mês por
  requisição, **em série** — em paralelo o Chess.com responde 429). O HTTP fica
  atrás de `http::HttpClient`; os testes usam um servidor falso, e o real é
  `ureq` + `rustls` com `ring` (sem OpenSSL/CMake em nenhum SO).
- **`ic-engine`** — `uci` (parser puro, testável), `process::EngineProcess`
  (processo + thread leitora + `mpsc`; um `Notifier` acorda a GUI),
  `analyzer::Analyzer` (recebe `SearchPosition` = posição inicial + lances,
  enviada como `position startpos moves ...` para valer a regra de repetição; análise contínua com **no máximo uma busca por vez**:
  nunca envie `go` ou `setoption` enquanto o `bestmove` da busca anterior não
  chegou — o Stockfish trava com `go` durante `go infinite` e responde
  `readyok` *antes* do `bestmove`, então `isready` não indica fim de busca), `options` (lê `option name ... type ...`; Threads/Hash/MultiPV/Ponder e `UCI_*`
  ficam com o app, as demais aparecem na janela de engines e são aplicadas por
  `Analyzer::with_options`), `discovery` (procura o Stockfish por SO), `probe` (identifica
  nome/versão/autor via handshake UCI; bloqueante, chamar fora da thread da GUI).
- **`ic-db`** — `GameStore` (SQLite via `rusqlite` com `bundled`, sem
  dependência do sistema). Cada partida é guardada como PGN + colunas
  indexadas (jogadores, data, ECO/abertura do `opening_book`); `external_id`
  único evita duplicatas (`Link` do Chess.com, `Site` do Lichess ou hash do
  PGN). `positions` guarda a chave Zobrist dos primeiros `INDEXED_PLIES`
  meios-lances da linha principal (base da árvore de aberturas,
  `tree::opening_tree`, que conta resultados pela perspectiva pedida e
  filtra partidas); `import_marks` guarda o último mês importado por
  usuário (importação incremental). Migrações por `PRAGMA user_version` em
  `schema.rs`: **nunca altere uma migração publicada**, acrescente outra.
- **`improve-chess`** (`crates/app`) — `app.rs` tem o estado e o layout;
  `ui/` tem os componentes (`board`, `eval_bar`, `notation`, `engine_panel`,
  `dialogs`, `game_list`, `online_import`, `accounts`), que **não alteram o estado diretamente**: devolvem uma ação
  (`NotationAction`, `EngineAction`, `Option<Move>`) que o `app.rs` aplica.
  `config.rs` persiste a configuração em TOML no diretório do SO (`directories`),
  inclusive o perfil do jogador e as engines (`engines` + `active_engine`; o
  antigo `engine_path` é convertido ao carregar). `library.rs` é a coleção exibida na lista (arquivo aberto em memória ou a
  base, carregando cada partida sob demanda); `app/collection.rs` abre,
  importa e grava (partidas da base são salvas ao trocar de partida e ao
  fechar). `engine_download.rs` baixa o Stockfish oficial (última versão do
  GitHub, pacote escolhido por SO/CPU, `.tar.gz`/`.zip`) para `engines/` no
  diretório de dados, só depois da confirmação do usuário. `online.rs` roda a importação online em uma
  thread (canal + `AtomicBool` de cancelamento); a GUI nunca bloqueia na rede.
  `i18n/` tem os textos da interface nos três idiomas (ver abaixo).

## Idiomas da interface (obrigatório)

A interface **sempre** deve suportar os três idiomas: **inglês (padrão)**,
**português do Brasil** e **espanhol**. O usuário escolhe em
*Settings → Language*; a escolha fica em `config.toml` (`language = "en" | "pt-BR" | "es"`).
Na primeira execução (sem `config.toml`), `Language::system()` usa o idioma do
SO (crate `sys-locale`; português de qualquer região vira pt-BR, idiomas sem
tradução viram inglês) e a configuração já é gravada.

- Nenhum texto visível ao usuário pode ficar fixo no código: todo texto vem de
  `crate::i18n::Strings` (`self.tr()` no `app.rs`; os componentes de `ui/`
  recebem `tr: &Strings`).
- Para adicionar um texto: crie o campo em `crates/app/src/i18n/mod.rs` e
  preencha-o em **`en.rs`, `pt_br.rs` e `es.rs`**. Faltar um idioma é erro de
  compilação — nunca contorne isso (ex.: copiando o texto em inglês para os
  outros arquivos sem traduzir).
- Textos com valores (contagens, caminhos) são campos `fn(...) -> String`, para
  cada idioma tratar plural e ordem das palavras.
- Erros das bibliotecas (`CoreError`, `ImportError`, `EngineError`) têm
  `Display` em inglês; para mostrar ao usuário, use `tr.core_error(..)`,
  `tr.import_error(..)` ou `tr.engine_error(..)`. Ao criar uma variante de erro,
  adicione a tradução correspondente.
- Janelas com título traduzido precisam de um id fixo
  (`.id(egui::Id::unique("..."))`), senão a posição se perde ao trocar de idioma.
- Notação dos lances (SAN), símbolos de NAG e tags PGN não são traduzidos.
- Ao mudar textos da interface, confira os três idiomas (ex.: com
  `IC_SCREENSHOT`) para ver se nada estoura o layout.

## Convenções

- Rust edition 2024, MSRV 1.97 (`rust-version` no `Cargo.toml` do workspace).
- Dependências declaradas **só** em `[workspace.dependencies]`; os crates usam
  `dep.workspace = true`.
- Erros: `thiserror` nas bibliotecas (`CoreError`, `ImportError`,
  `EngineError`), `anyhow` apenas no binário. Nada de `unwrap()`/`expect()` fora
  de testes, exceto invariantes documentadas.
- Sem `unsafe` (`unsafe_code = "forbid"`).
- Idiomas do projeto:
  - interface: inglês, português do Brasil e espanhol (ver seção acima);
  - `CLAUDE.md`, `todo-list.md`, doc comments e comentários no código: **português**;
  - **`README.md` e mensagens de commit: inglês** (commits no imperativo,
    ex.: `Add promotion picker to the board`);
  - mensagens de log (`tracing`) e `Display` dos erros: inglês;
  - identificadores no código: inglês.
- Testes unitários no próprio módulo (`#[cfg(test)]`); testes de integração em
  `crates/<crate>/tests/`. Regras de xadrez e parsing ficam nos crates de
  biblioteca, para poderem ser testadas sem GUI.
- Os componentes de UI são funções que recebem dados e retornam ações; evite
  colocar lógica de domínio em `ui/`.

## Multiplataforma

- Use `std::path`/`PathBuf` e `directories` para caminhos; nunca concatene `/`.
- Código específico de SO fica atrás de `cfg!(...)`/`#[cfg(...)]` (ex.:
  `CREATE_NO_WINDOW` no Windows em `process.rs`, `windows_subsystem` em `main.rs`).
- Diálogos de arquivo usam `rfd` com o backend XDG portal no Linux (sem GTK).
- A fonte DejaVu Sans é embutida (`assets/fonts/`) para os glifos das peças e
  símbolos de NAG funcionarem igual nos três sistemas. Evite emojis nos rótulos:
  as fontes de emoji do egui não estão habilitadas.
- O Stockfish **não** é distribuído com o app; é localizado no PATH, em
  diretórios comuns ou em `engines/` ao lado do executável, ou configurado
  pelo usuário em *Engine → Configurar*.

## APIs das dependências (versões recentes)

- **egui/eframe 0.38**: `eframe::App::ui(&mut self, ui, frame)` (não `update`);
  painéis com `egui::Panel::{left,right,top,bottom}(id).show(ui, ...)` e
  `egui::CentralPanel::default_margins()` / `no_frame()`; menus com
  `egui::MenuBar::new().ui(ui, ...)`.
- **pgn-reader 0.29**: `Visitor` com tipos associados `Tags`, `Movetext`,
  `Output`; os métodos retornam `ControlFlow` (`Break` encerra a partida atual).
- **shakmaty 0.30**: roque é `Move::Castle { king, rook }` e `m.to()` é a casa
  da torre; para a casa do rei use `m.to_uci(CastlingMode::Standard)`.

Em caso de dúvida, consulte o código-fonte em `~/.cargo/registry/src/`.
