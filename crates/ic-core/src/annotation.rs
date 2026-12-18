//! Comandos embutidos em comentários PGN (`[%clk 0:03:00]`, `[%eval 0.17]`...).
//!
//! Chess.com e Lichess anotam cada lance com o relógio. Esses comandos são
//! separados do texto do comentário (para não poluir a notação) e mantidos
//! no nó, para serem gravados de volta ao salvar o PGN.

/// Separa um comentário em (texto, comandos). Cada comando é guardado sem os
/// colchetes, com o `%` (ex.: `%clk 0:03:00`).
pub fn split_commands(comment: &str) -> (String, Vec<String>) {
    let mut text = String::new();
    let mut commands = Vec::new();
    let mut rest = comment;
    while let Some(start) = rest.find("[%") {
        let Some(len) = rest[start..].find(']') else {
            break;
        };
        text.push_str(&rest[..start]);
        let command = rest[start + 1..start + len].trim();
        if !command.is_empty() {
            commands.push(command.to_owned());
        }
        rest = &rest[start + len + 1..];
    }
    text.push_str(rest);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (text, commands)
}

/// Tempo restante no relógio (`%clk h:mm:ss[.d]`), em décimos de segundo.
pub fn clock_tenths(commands: &[String]) -> Option<u64> {
    let value = commands
        .iter()
        .find_map(|c| c.strip_prefix("%clk "))?
        .trim();
    let (hms, frac) = value.split_once('.').unwrap_or((value, "0"));
    let mut seconds = 0u64;
    for part in hms.split(':') {
        seconds = seconds * 60 + part.parse::<u64>().ok()?;
    }
    let tenths = frac
        .chars()
        .next()
        .and_then(|c| c.to_digit(10))
        .unwrap_or(0);
    Some(seconds * 10 + u64::from(tenths))
}

/// Formata um tempo em décimos de segundo (`2:58.8`, `1:02:03`).
pub fn format_clock(tenths: u64) -> String {
    let seconds = tenths / 10;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else if seconds < 60 {
        format!("{m}:{s:02}.{}", tenths % 10)
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_and_commands() {
        let (text, cmds) = split_commands("[%clk 0:02:58.8] Bom lance [%eval 0.3]  aqui");
        assert_eq!(text, "Bom lance aqui");
        assert_eq!(cmds, ["%clk 0:02:58.8", "%eval 0.3"]);
        let (text, cmds) = split_commands("[%clk 0:03:00]");
        assert_eq!(text, "");
        assert_eq!(clock_tenths(&cmds), Some(1800));
    }

    #[test]
    fn unterminated_command_is_kept_as_text() {
        let (text, cmds) = split_commands("texto [%clk 0:01");
        assert_eq!(text, "texto [%clk 0:01");
        assert_eq!(cmds.len(), 0);
    }

    #[test]
    fn clock_parsing_and_formatting() {
        let c = |s: &str| clock_tenths(&[format!("%clk {s}")]);
        assert_eq!(c("0:02:58.8"), Some(1788));
        assert_eq!(c("1:02:03"), Some(37_230));
        assert_eq!(c("lixo"), None);
        assert_eq!(format_clock(1788), "2:58");
        assert_eq!(format_clock(37_230), "1:02:03");
        assert_eq!(format_clock(95), "0:09.5");
    }
}
