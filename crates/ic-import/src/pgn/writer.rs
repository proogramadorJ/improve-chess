//! Exportação de partidas para PGN.

use std::fmt::Write as _;

use ic_core::{Game, NodeId, headers::SEVEN_TAG_ROSTER};

/// Largura máxima das linhas do movetext, conforme recomendação do padrão PGN.
const MAX_LINE: usize = 80;

/// Serializa uma partida em PGN (cabeçalhos, lances, variantes, comentários e NAGs).
pub fn write_pgn(game: &Game) -> String {
    let mut out = String::new();
    write_headers(game, &mut out);
    out.push('\n');

    let mut tokens = Vec::new();
    if let Some(c) = &game.game_comment {
        push_comment(&mut tokens, c);
    }
    write_line(game, NodeId::ROOT, true, &mut tokens);
    tokens.push(game.headers.result().to_owned());

    wrap(&tokens, &mut out);
    out.push('\n');
    out
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn write_headers(game: &Game, out: &mut String) {
    let h = &game.headers;
    for name in SEVEN_TAG_ROSTER {
        let value = h
            .get(name)
            .unwrap_or(if name == "Result" { "*" } else { "?" });
        let _ = writeln!(out, "[{name} \"{}\"]", escape(value));
    }
    for (name, value) in h.iter() {
        if !SEVEN_TAG_ROSTER
            .iter()
            .any(|t| t.eq_ignore_ascii_case(name))
        {
            let _ = writeln!(out, "[{name} \"{}\"]", escape(value));
        }
    }
}

fn push_comment(tokens: &mut Vec<String>, comment: &str) {
    // Divide o comentário em palavras para que a quebra de linha funcione.
    let cleaned = comment.replace('}', ")");
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    match words.as_slice() {
        [] => {}
        [only] => tokens.push(format!("{{{only}}}")),
        [first, middle @ .., last] => {
            tokens.push(format!("{{{first}"));
            tokens.extend(middle.iter().map(|w| (*w).to_owned()));
            tokens.push(format!("{last}}}"));
        }
    }
}

fn write_move(game: &Game, id: NodeId, force_number: bool, tokens: &mut Vec<String>) {
    let node = game.node(id);
    if let Some(c) = &node.starting_comment {
        push_comment(tokens, c);
    }
    let number = game.move_number(id);
    let san = node.san();
    if game.is_white_move(id) {
        tokens.push(format!("{number}.{san}"));
    } else if force_number || node.starting_comment.is_some() {
        tokens.push(format!("{number}...{san}"));
    } else {
        tokens.push(san.to_owned());
    }
    tokens.extend(node.nags.iter().map(|n| format!("${}", n.0)));
    if let Some(c) = full_comment(game, id) {
        push_comment(tokens, &c);
    }
}

/// Comentário após o lance, com os comandos (`[%clk ...]`) na frente.
fn full_comment(game: &Game, id: NodeId) -> Option<String> {
    let node = game.node(id);
    let mut parts: Vec<String> = node.commands.iter().map(|c| format!("[{c}]")).collect();
    parts.extend(node.comment.clone());
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// `true` se o lance é seguido de um comentário (exige repetir o número depois).
fn has_comment(game: &Game, id: NodeId) -> bool {
    let node = game.node(id);
    node.comment.is_some() || !node.commands.is_empty()
}

/// Escreve a continuação a partir de `parent`, incluindo as variantes.
fn write_line(game: &Game, parent: NodeId, mut force_number: bool, tokens: &mut Vec<String>) {
    let mut cur = parent;
    loop {
        let children = game.node(cur).children();
        let Some((&main, variations)) = children.split_first() else {
            break;
        };
        write_move(game, main, force_number, tokens);
        force_number = has_comment(game, main);

        for &var in variations {
            tokens.push("(".to_owned());
            write_move(game, var, true, tokens);
            write_line(game, var, has_comment(game, var), tokens);
            tokens.push(")".to_owned());
            force_number = true;
        }
        cur = main;
    }
}

/// Junta os tokens respeitando parênteses e a largura máxima de linha.
fn wrap(tokens: &[String], out: &mut String) {
    let mut line_len = 0;
    let mut prev_open = true;
    for tok in tokens {
        let glue = prev_open || tok == ")";
        if !glue {
            if line_len + 1 + tok.len() > MAX_LINE {
                out.push('\n');
                line_len = 0;
            } else {
                out.push(' ');
                line_len += 1;
            }
        }
        out.push_str(tok);
        line_len += tok.len();
        prev_open = tok == "(";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn::read_pgn_str;

    #[test]
    fn writes_simple_game() {
        let mut g = Game::new();
        let e4 = g.add_san(NodeId::ROOT, "e4").unwrap();
        g.add_san(e4, "e5").unwrap();
        g.headers.set("White", "A \"Quote\"");
        let pgn = write_pgn(&g);
        assert!(pgn.contains("[White \"A \\\"Quote\\\"\"]"));
        assert!(pgn.trim_end().ends_with("1.e4 e5 *"));
    }

    #[test]
    fn writes_variations_and_comments() {
        let mut g = Game::new();
        let e4 = g.add_san(NodeId::ROOT, "e4").unwrap();
        let e5 = g.add_san(e4, "e5").unwrap();
        let c5 = g.add_san(e4, "c5").unwrap();
        g.node_mut(c5).comment = Some("Siciliana".into());
        g.add_san(c5, "Nf3").unwrap();
        g.add_san(e5, "Nf3").unwrap();

        let pgn = write_pgn(&g);
        assert!(
            pgn.contains("1.e4 e5 (1...c5 {Siciliana} 2.Nf3) 2.Nf3 *"),
            "{pgn}"
        );
    }

    #[test]
    fn roundtrip_preserves_tree() {
        let src =
            "[Event \"T\"]\n\n{Intro} 1.e4 $1 e5 (1...c5 2.Nf3 (2.c3) d6) 2.Nf3 {ok} Nc6 1-0\n";
        let g1 = read_pgn_str(src).unwrap().games.remove(0);
        let out = write_pgn(&g1);
        let g2 = read_pgn_str(&out).unwrap().games.remove(0);
        assert_eq!(write_pgn(&g2), out);
        assert_eq!(g1.len(), g2.len());
    }
}
