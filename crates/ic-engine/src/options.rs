//! Opções declaradas pela engine (`option name ... type ...`), para montar a
//! tela de configuração de qualquer engine UCI.

/// Tipo e valores de uma opção.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionKind {
    Check {
        default: bool,
    },
    Spin {
        default: i64,
        min: i64,
        max: i64,
    },
    Combo {
        default: String,
        choices: Vec<String>,
    },
    /// Ação sem valor (ex.: `Clear Hash`).
    Button,
    Text {
        default: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UciOption {
    pub name: String,
    pub kind: OptionKind,
}

/// Opções que o app controla por conta própria (não aparecem na lista genérica).
pub const MANAGED: [&str; 4] = ["Threads", "Hash", "MultiPV", "Ponder"];

impl UciOption {
    /// Valor padrão como texto (o formato de `setoption ... value`).
    pub fn default_value(&self) -> Option<String> {
        match &self.kind {
            OptionKind::Check { default } => Some(default.to_string()),
            OptionKind::Spin { default, .. } => Some(default.to_string()),
            OptionKind::Combo { default, .. } | OptionKind::Text { default } => {
                Some(default.clone())
            }
            OptionKind::Button => None,
        }
    }

    /// `true` se o app já cuida desta opção (ver [`MANAGED`]) ou se ela é
    /// interna do protocolo (`UCI_*`).
    pub fn is_managed(&self) -> bool {
        MANAGED.iter().any(|m| m.eq_ignore_ascii_case(&self.name)) || self.name.starts_with("UCI_")
    }

    /// Corrige um valor salvo para o tipo da opção (`None` se não serve).
    pub fn normalize(&self, value: &str) -> Option<String> {
        let value = value.trim();
        match &self.kind {
            OptionKind::Check { .. } => match value.to_ascii_lowercase().as_str() {
                "true" => Some("true".into()),
                "false" => Some("false".into()),
                _ => None,
            },
            OptionKind::Spin { min, max, .. } => value
                .parse::<i64>()
                .ok()
                .map(|v| v.clamp(*min, *max).to_string()),
            OptionKind::Combo { choices, .. } => choices
                .iter()
                .find(|c| c.eq_ignore_ascii_case(value))
                .cloned(),
            OptionKind::Button => None,
            OptionKind::Text { .. } => Some(value.to_owned()),
        }
    }
}

/// Lê a declaração que vem depois de `option` (`name Hash type spin default 16 min 1 max 33554432`).
///
/// Nomes e valores podem ter espaços: cada campo vai até a próxima palavra-chave.
pub fn parse_option(decl: &str) -> Option<UciOption> {
    const KEYWORDS: [&str; 6] = ["name", "type", "default", "min", "max", "var"];
    let mut fields: Vec<(&str, String)> = Vec::new();
    for word in decl.split_whitespace() {
        if KEYWORDS.contains(&word) {
            fields.push((word, String::new()));
        } else if let Some((_, value)) = fields.last_mut() {
            if !value.is_empty() {
                value.push(' ');
            }
            value.push_str(word);
        }
    }
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    };
    let name = get("name").filter(|n| !n.is_empty())?.to_owned();
    // O Stockfish usa `<empty>` para texto vazio.
    let default = get("default").unwrap_or("").replace("<empty>", "");
    let kind = match get("type")? {
        "check" => OptionKind::Check {
            default: default.eq_ignore_ascii_case("true"),
        },
        "spin" => {
            let num = |key| get(key).and_then(|v| v.parse::<i64>().ok());
            let (min, max) = (
                num("min").unwrap_or(i64::MIN),
                num("max").unwrap_or(i64::MAX),
            );
            OptionKind::Spin {
                default: default.parse().unwrap_or(min).clamp(min, max),
                min,
                max,
            }
        }
        "combo" => OptionKind::Combo {
            choices: fields
                .iter()
                .filter(|(k, _)| *k == "var")
                .map(|(_, v)| v.clone())
                .collect(),
            default,
        },
        "button" => OptionKind::Button,
        "string" => OptionKind::Text { default },
        _ => return None,
    };
    Some(UciOption { name, kind })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stockfish_options() {
        let hash = parse_option("name Hash type spin default 16 min 1 max 33554432").unwrap();
        assert_eq!(hash.name, "Hash");
        assert_eq!(
            hash.kind,
            OptionKind::Spin {
                default: 16,
                min: 1,
                max: 33_554_432
            }
        );
        assert!(hash.is_managed());

        let clear = parse_option("name Clear Hash type button").unwrap();
        assert_eq!(
            (clear.name.as_str(), &clear.kind),
            ("Clear Hash", &OptionKind::Button)
        );

        let nnue = parse_option("name EvalFile type string default nn-1c0000000000.nnue").unwrap();
        assert_eq!(
            nnue.default_value().as_deref(),
            Some("nn-1c0000000000.nnue")
        );

        let empty = parse_option("name Debug Log File type string default <empty>").unwrap();
        assert_eq!(empty.default_value().as_deref(), Some(""));

        let style =
            parse_option("name Style type combo default Normal var Solid var Normal var Risky")
                .unwrap();
        assert_eq!(
            style.kind,
            OptionKind::Combo {
                default: "Normal".into(),
                choices: vec!["Solid".into(), "Normal".into(), "Risky".into()]
            }
        );

        let wdl = parse_option("name UCI_ShowWDL type check default false").unwrap();
        assert!(wdl.is_managed());
        assert!(parse_option("name Broken").is_none());
        assert!(parse_option("type spin default 1").is_none());
    }

    #[test]
    fn normalizes_saved_values() {
        let spin = parse_option("name Skill Level type spin default 20 min 0 max 20").unwrap();
        assert_eq!(spin.normalize("35").as_deref(), Some("20"));
        assert_eq!(spin.normalize("abc"), None);
        let check = parse_option("name Ponder type check default false").unwrap();
        assert_eq!(check.normalize("TRUE").as_deref(), Some("true"));
        let combo =
            parse_option("name Style type combo default Normal var Solid var Normal").unwrap();
        assert_eq!(combo.normalize("solid").as_deref(), Some("Solid"));
        assert_eq!(combo.normalize("Wild"), None);
    }
}
