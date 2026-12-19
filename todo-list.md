# Improve Chess — Lista de funcionalidades

Legenda: `[x]` feito · `[ ]` pendente. Marque os itens conforme forem concluídos.

## Fase 1 — Estrutura base e leitor de partidas

### Projeto e infraestrutura
- [x] Workspace Cargo com crates separados (`ic-core`, `ic-import`, `ic-engine`, `improve-chess`)
- [x] Lints de workspace (clippy pedantic, `unsafe_code = "forbid"`)
- [x] `rustfmt.toml`, `.editorconfig`, `.gitignore`, `.gitattributes`
- [x] CI no GitHub Actions (fmt, clippy, testes, build release) em Linux, Windows e macOS
- [x] `CLAUDE.md` e `README.md` (README em inglês)
- [x] Captura de tela para desenvolvimento (`IC_SCREENSHOT`, só em debug)
- [ ] Definir a licença do projeto (arquivo `LICENSE` + campo `license` no Cargo.toml)
- [ ] Ícone do aplicativo (janela + executável no Windows + bundle no macOS)
- [ ] Pacotes de distribuição: `.msi`/`.exe` (Windows), `.dmg`/`.app` (macOS), AppImage/`.deb` (Linux)
- [ ] Workflow de release que publica os binários das três plataformas

### Modelo de domínio (`ic-core`)
- [x] Árvore de lances com variantes (arena + `NodeId`)
- [x] Cabeçalhos PGN ordenados (Seven Tag Roster)
- [x] Comentários antes/depois do lance e comentário da partida
- [x] NAGs com símbolos (`!`, `?`, `!?`, `±`, `+-`...) e exclusividade por categoria
- [x] FEN: leitura (com validação) e escrita
- [x] Promover variante e excluir a partir de um lance
- [ ] Desfazer/refazer edições
- [ ] Anotações gráficas (setas e casas coloridas — `[%csl]`/`[%cal]`)
- [x] Comandos `[%clk]`/`[%eval]` separados do comentário e preservados ao salvar
- [ ] Exibir o relógio por lance na notação/tabuleiro
- [ ] Suporte a Chess960 na interface

### Importação / exportação (`ic-import`)
- [x] Importar PGN de arquivo (várias partidas, variantes, comentários, NAGs, tag FEN)
- [x] Partidas inválidas não interrompem o arquivo (erros reportados por partida)
- [x] Colar PGN da área de transferência (janela de texto)
- [x] Importar posição FEN
- [x] Exportar a partida atual em PGN (com quebra de linha em 80 colunas)
- [x] Copiar PGN / FEN para a área de transferência
- [ ] Salvar o banco inteiro (todas as partidas carregadas) em PGN
- [ ] Arrastar e soltar arquivo `.pgn` na janela
- [ ] Abrir arquivos grandes em segundo plano com barra de progresso
- [ ] Detectar codificação Latin-1 em PGNs antigos

### Interface (`improve-chess`) — inspirada no ChessBase Reader
- [x] Layout: tabuleiro à esquerda; notação + engine à direita; barra de status com FEN
- [x] Tabuleiro com coordenadas, moldura, último lance, xeque e lances legais
- [x] Fazer lances com clique ou arraste (cria variantes automaticamente)
- [x] Girar tabuleiro (persistido na configuração)
- [x] Notação com cabeçalho (jogadores, Elo, ECO, evento, data)
- [x] Variantes em parágrafos recuados, comentários em azul, lance atual destacado
- [x] Barra de anotações (NAGs), comentário, promover variante, excluir lances
- [x] Navegação: ←/→, Home/End, botões; atalhos Ctrl+O, Ctrl+S, Ctrl+N
- [x] Lista de partidas do PGN carregado com filtro; partida anterior/próxima
- [x] Título da janela com os jogadores
- [x] Seletor de promoção no tabuleiro (dama, cavalo, torre, bispo; Esc cancela)
- [ ] Peças em SVG (conjunto com licença livre) em vez de glifos Unicode
- [ ] Temas de tabuleiro e peças selecionáveis
- [ ] Tema escuro
- [ ] Navegar entre variantes com ↑/↓
- [ ] Menu de contexto na notação (excluir variante, promover, inserir comentário)
- [ ] Editor de cabeçalhos da partida
- [ ] Notação em português (R, D, T, B, C) como opção
- [ ] Painel de abertura (nome ECO a partir da posição)
- [x] Internacionalização: inglês (padrão), português do Brasil e espanhol, em *Settings → Language*
- [x] Detectar o idioma do sistema na primeira execução

### Engine (`ic-engine`) — Stockfish / UCI
- [x] Parser do protocolo UCI (`info`, `bestmove`, `id`, `option`...)
- [x] Processo da engine com thread leitora e canal (sem bloquear a GUI)
- [x] Sem janela de console no Windows (`CREATE_NO_WINDOW`)
- [x] Detecção automática do Stockfish (PATH, diretórios comuns, pasta `engines/`)
- [x] Análise contínua que troca de posição sem misturar resultados antigos
- [x] MultiPV ajustável (1–10), Threads e Hash configuráveis
- [x] Janela de configuração mostra nome, versão e autor da engine (identificada em segundo plano)
- [x] Painel "Kibitzer": avaliação, profundidade, nós/s, linhas em SAN numeradas
- [x] Seta do melhor lance no tabuleiro
- [x] Teste de integração com engine UCI simulada (roda nas 3 plataformas)
- [x] Enviar `position startpos moves ...` (preserva histórico para regra de repetição)
- [x] Clicar em um lance de uma linha da engine insere a variante até ele na partida
- [x] Corrigido: mudar o nº de linhas e ligar/desligar a engine travava o Stockfish
- [x] Barra de avaliação vertical ao lado do tabuleiro (exibir/ocultar em *Board*, segue o giro do tabuleiro)
- [x] Mostrar a avaliação de mate/vantagem com cores (fundo = lado melhor, borda = tamanho, mate em vermelho; com símbolo)
- [x] Gerenciar várias engines UCI (adicionar/remover, opções UCI genéricas, troca rápida no painel)
- [x] Baixar o Stockfish pelo próprio app (com confirmação do usuário)
- [x] Iniciar a engine em segundo plano (handshake fora da thread da GUI)

## Fase 2 — Análise para melhorar
- [ ] Análise automática da partida inteira (avaliação por lance)
- [ ] Classificar lances: imprecisão / erro / erro grave (por perda de centipeões)
- [ ] Gráfico de avaliação ao longo da partida (clicável)
- [ ] Inserir automaticamente as variantes da engine como anotações
- [ ] Precisão (accuracy) por jogador
- [ ] Relatório da partida (resumo dos erros, fase da partida em que ocorreram)

## Fase 3 — Importação online
- [ ] Trait `GameSource` implementado para o **Lichess** (API pública, PGN por usuário)
- [x] Implementação para o **Chess.com** (API pública de arquivos mensais)
- [x] Filtros: período e ritmo (bullet/blitz/rápida/diária)
- [ ] Filtros: cor e resultado
- [x] Lista de partidas: coluna e filtro por abertura (família), a partir das tags `ECO`/`Opening`/`ECOUrl`
- [x] Base de aberturas embutida (Lichess, CC0): reconhece a abertura pelos lances, com transposições
- [x] Abertura atual no cabeçalho da notação, atualizada a cada lance
- [ ] Árvore de aberturas com as partidas do usuário (lances, frequência e resultado por posição)
- [x] Buscas em thread separada com cancelamento e indicador de progresso
- [x] *Configurações → Minhas contas*: usuários do Chess.com/Lichess e nomes em PGN
- [x] Partidas do usuário reconhecidas: coluna "Você", placar, filtro "Só minhas partidas"
  e tabuleiro do lado dele
- [x] Partidas baixadas gravadas na base local, sem duplicatas
- [x] Importação incremental (só os meses novos desde a última)
- [ ] Token do Lichess opcional (armazenado no cofre do SO, nunca em texto puro)

## Fase 4 — Banco de partidas e treino
- [x] Banco de partidas local (SQLite) com busca por jogador, abertura, resultado
- [x] Edições em partidas da base salvas automaticamente
- [x] Duplo clique na lista abre a partida e fecha a lista; aviso ao importar
- [ ] Excluir partidas da base (com confirmação)
- [ ] Várias bases (abrir/criar outro `.db`)
- [x] Árvore de aberturas a partir das próprias partidas (aba ao lado da engine;
  filtros: todas, minhas, minhas de brancas/pretas)
- [x] Árvore: abrir a lista com as partidas que passam pela posição (ou por um lance),
  já na posição
- [ ] Árvore: filtro por ritmo (bullet, blitz, rápida) e por período
- [ ] Ícone também no executável do Windows (recurso `.ico`) e arquivo `.desktop` no Linux
- [ ] Busca por posição
- [ ] Treino: "encontre o melhor lance" a partir dos próprios erros
- [ ] Repetição espaçada de posições críticas
