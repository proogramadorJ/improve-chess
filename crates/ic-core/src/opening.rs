//! Abertura de uma partida, a partir dos cabeçalhos PGN.
//!
//! - Lichess e muitas bases: tag `Opening` (`Sicilian Defense: Najdorf Variation`).
//! - Chess.com: o nome vem na URL da tag `ECOUrl`
//!   (`.../openings/Caro-Kann-Defense-Two-Knights-Attack-3...dxe4-4.Nxe4`).
//! - Em ambos: código ECO (`B90`) na tag `ECO`.
//!
//! A "família" agrupa as variantes (`Sicilian Defense`, `Queen's Gambit Declined`).

use crate::Headers;

/// Abertura informada nos cabeçalhos.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Opening {
    /// Código ECO (`B90`), se houver.
    pub eco: Option<String>,
    /// Nome completo (`Sicilian Defense: Najdorf Variation`), se houver.
    pub name: Option<String>,
}

impl Opening {
    pub fn from_headers(headers: &Headers) -> Self {
        let tag = |name: &str| {
            headers
                .get(name)
                .map(str::trim)
                .filter(|v| !v.is_empty() && *v != "?")
        };
        let name = tag("Opening")
            .map(str::to_owned)
            .or_else(|| tag("ECOUrl").and_then(name_from_chess_com_url));
        Self {
            eco: tag("ECO").map(str::to_owned),
            name,
        }
    }

    /// Família da abertura (`None` se não há nome).
    pub fn family(&self) -> Option<&str> {
        self.name.as_deref().map(family)
    }

    /// Texto para exibir: `B90 Sicilian Defense: Najdorf Variation`.
    pub fn label(&self) -> String {
        match (&self.eco, &self.name) {
            (Some(e), Some(n)) => format!("{e} {n}"),
            (Some(s), None) | (None, Some(s)) => s.clone(),
            (None, None) => String::new(),
        }
    }
}

/// Palavras que encerram o nome de uma família (`... Defense`, `... Gambit`).
const FAMILY_ENDINGS: [&str; 8] = [
    "Opening",
    "Defense",
    "Defence",
    "Game",
    "Gambit",
    "Countergambit",
    "Attack",
    "System",
];

/// Família de um nome de abertura.
///
/// Com `:` (padrão do Lichess), é o que vem antes. Sem `:`, vai até a primeira
/// palavra como "Defense"/"Gambit", incluindo um "Accepted"/"Declined" seguinte.
pub fn family(name: &str) -> &str {
    if let Some((family, _)) = name.split_once(':') {
        return family.trim();
    }
    let name = name.trim();
    // Nomes do Chess.com que põem a variante antes da família.
    if name.contains("Sicilian Defense") {
        return "Sicilian Defense";
    }
    if name.starts_with("Ruy Lopez") {
        return "Ruy Lopez";
    }
    // (início em bytes, palavra sem vírgula)
    let mut words = Vec::new();
    let mut pos = 0;
    for w in name.split(' ') {
        words.push((pos, w.trim_end_matches(',')));
        pos += w.len() + 1;
    }
    for (k, &(start, word)) in words.iter().enumerate() {
        if FAMILY_ENDINGS.contains(&word) {
            let mut end = start + word.len();
            if let Some(&(next, w)) = words.get(k + 1)
                && matches!(w, "Accepted" | "Declined")
            {
                end = next + w.len();
            }
            return &name[..end];
        }
    }
    name
}

/// Palavras que a URL do Chess.com perde (apóstrofo e hífen).
const URL_FIXES: [(&str, &str); 10] = [
    ("Birds", "Bird's"),
    ("Kings", "King's"),
    ("Queens", "Queen's"),
    ("Bishops", "Bishop's"),
    ("Petrovs", "Petrov's"),
    ("Alekhines", "Alekhine"),
    ("Caro Kann", "Caro-Kann"),
    ("Nimzo Indian", "Nimzo-Indian"),
    ("Bogo Indian", "Bogo-Indian"),
    ("Nimzo Larsen", "Nimzo-Larsen"),
];

/// `.../openings/Modern-Defense-with-1-e4-2.d4-Bg7` → `Modern Defense`.
fn name_from_chess_com_url(url: &str) -> Option<String> {
    let slug = url.trim_end_matches('/').rsplit('/').next()?;
    // Os lances vêm depois de `...` ou de um token começando por dígito.
    let slug = slug.split("...").next()?;
    let mut words: Vec<&str> = slug
        .split('-')
        .take_while(|w| !w.starts_with(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .collect();
    while words.last() == Some(&"with") {
        words.pop();
    }
    if words.is_empty() {
        return None;
    }
    let mut name = words.join(" ");
    for (from, to) in URL_FIXES {
        name = replace_words(&name, from, to);
    }
    Some(name)
}

/// Troca `from` por `to` apenas em palavras inteiras.
fn replace_words(text: &str, from: &str, to: &str) -> String {
    let padded = format!(" {text} ");
    padded
        .replace(&format!(" {from} "), &format!(" {to} "))
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(tags: &[(&str, &str)]) -> Opening {
        let mut h = Headers::default();
        for (k, v) in tags {
            h.set(*k, *v);
        }
        Opening::from_headers(&h)
    }

    const URL: &str = "https://www.chess.com/openings/";

    #[test]
    fn chess_com_url_names() {
        let n = |slug: &str| name_from_chess_com_url(&format!("{URL}{slug}"));
        assert_eq!(
            n("Caro-Kann-Defense-Two-Knights-Attack-3...dxe4-4.Nxe4-Nf6").as_deref(),
            Some("Caro-Kann Defense Two Knights Attack")
        );
        assert_eq!(
            n("English-Opening-Great-Snake-Variation...3.Bg2-d6").as_deref(),
            Some("English Opening Great Snake Variation")
        );
        assert_eq!(
            n("Modern-Defense-with-1-e4-2.d4-Bg7").as_deref(),
            Some("Modern Defense")
        );
        assert_eq!(
            n("Queens-Pawn-Opening...2.g3-g6").as_deref(),
            Some("Queen's Pawn Opening")
        );
        assert_eq!(n("Four-Knights-Game").as_deref(), Some("Four Knights Game"));
        assert_eq!(
            n("Kings-Indian-Defense-Normal-Variation...8.Bd3").as_deref(),
            Some("King's Indian Defense Normal Variation")
        );
        assert_eq!(n("1.e4"), None);
    }

    #[test]
    fn families() {
        assert_eq!(
            family("Sicilian Defense: Najdorf Variation"),
            "Sicilian Defense"
        );
        assert_eq!(
            family("Caro-Kann Defense Two Knights Attack"),
            "Caro-Kann Defense"
        );
        assert_eq!(
            family("Queen's Gambit Declined Exchange"),
            "Queen's Gambit Declined"
        );
        assert_eq!(
            family("Reti Opening Nimzowitsch Larsen Attack"),
            "Reti Opening"
        );
        assert_eq!(
            family("Vienna Game Frankenstein Dracula Variation"),
            "Vienna Game"
        );
        assert_eq!(family("Mieses Opening"), "Mieses Opening");
        assert_eq!(family("Polish"), "Polish");
        assert_eq!(
            family("Closed Sicilian Defense Grand Prix"),
            "Sicilian Defense"
        );
        assert_eq!(family("Ruy Lopez Opening Morphy Defense"), "Ruy Lopez");
    }

    #[test]
    fn reads_lichess_and_chess_com_tags() {
        let lichess = opening(&[
            ("ECO", "B90"),
            ("Opening", "Sicilian Defense: Najdorf Variation"),
        ]);
        assert_eq!(lichess.family(), Some("Sicilian Defense"));
        assert_eq!(lichess.label(), "B90 Sicilian Defense: Najdorf Variation");

        let chess_com = opening(&[
            ("ECO", "B06"),
            (
                "ECOUrl",
                "https://www.chess.com/openings/Modern-Defense-Standard-Line-3...a6",
            ),
        ]);
        assert_eq!(
            chess_com.name.as_deref(),
            Some("Modern Defense Standard Line")
        );
        assert_eq!(chess_com.family(), Some("Modern Defense"));

        let eco_only = opening(&[("ECO", "C42")]);
        assert_eq!(
            (eco_only.family(), eco_only.label().as_str()),
            (None, "C42")
        );
        assert_eq!(opening(&[("ECO", "?")]), Opening::default());
    }
}
