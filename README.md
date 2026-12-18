# Improve Chess

Aplicativo desktop para estudar e melhorar no xadrez: importe partidas, navegue
pela notação com variantes e comentários e analise com o Stockfish. A interface é
inspirada no ChessBase Reader, em versão mais simples.

Roda em **Linux, Windows e macOS**.

## Funcionalidades atuais

- Abrir arquivos PGN (várias partidas, variantes, comentários, NAGs) e colar PGN
- Importar posição FEN; copiar FEN/PGN; salvar a partida em PGN
- Tabuleiro com lances por clique ou arraste (novas variantes são criadas automaticamente)
- Notação no estilo ChessBase, com barra de anotações (`!!`, `!`, `!?`, `±`, `+-`...)
- Análise contínua com Stockfish (MultiPV, avaliação, profundidade, seta do melhor lance)

Veja o roadmap completo em [`todo-list.md`](todo-list.md).

## Requisitos

- Rust 1.97 ou superior (`rustup update`)
- [Stockfish](https://stockfishchess.org/download/) instalado. O app o procura no
  `PATH`, em diretórios comuns e em `engines/` ao lado do executável; também é
  possível informar o caminho em *Engine → Configurar*.

  | Sistema | Instalação sugerida |
  |---|---|
  | Linux | `sudo apt install stockfish` (ou o binário do site) |
  | macOS | `brew install stockfish` |
  | Windows | baixe o `.exe` do site e aponte o caminho em *Engine → Configurar* |

## Executar

```bash
cargo run --release
cargo run --release -- assets/samples/evergreen.pgn
```

## Atalhos

| Tecla | Ação |
|---|---|
| ← / → | lance anterior / próximo |
| Home / End | início / fim da linha |
| Ctrl+O | abrir PGN |
| Ctrl+S | salvar PGN |
| Ctrl+N | nova partida |

## Estrutura

```
crates/
  ic-core/    modelo da partida (árvore de lances, cabeçalhos, NAGs, FEN)
  ic-import/  leitura/escrita de PGN, FEN e fontes online (futuro)
  ic-engine/  protocolo UCI e integração com o Stockfish
  app/        interface gráfica (egui/eframe), binário `improve-chess`
assets/
  fonts/      DejaVu Sans (glifos das peças), com licença
  samples/    PGNs de exemplo
```

## Desenvolvimento

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

Convenções e arquitetura estão em [`CLAUDE.md`](CLAUDE.md).

## Créditos

A fonte [DejaVu Sans](https://dejavu-fonts.github.io/) é distribuída sob a sua
própria licença livre (ver `assets/fonts/DejaVu-LICENSE.txt`).
