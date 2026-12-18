//! Cabeçalhos (tags) de uma partida PGN, preservando a ordem original.

use serde::{Deserialize, Serialize};

/// Ordem canônica do "Seven Tag Roster" do padrão PGN.
pub const SEVEN_TAG_ROSTER: [&str; 7] =
    ["Event", "Site", "Date", "Round", "White", "Black", "Result"];

/// Coleção ordenada de tags `[Nome "Valor"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    tags: Vec<(String, String)>,
}

impl Default for Headers {
    /// Cabeçalhos com o Seven Tag Roster preenchido com valores desconhecidos.
    fn default() -> Self {
        let mut h = Self::empty();
        for name in SEVEN_TAG_ROSTER {
            let value = match name {
                "Date" => "????.??.??",
                "Result" => "*",
                _ => "?",
            };
            h.set(name, value);
        }
        h
    }
}

impl Headers {
    /// Cabeçalhos totalmente vazios.
    pub fn empty() -> Self {
        Self { tags: Vec::new() }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Define (ou substitui) o valor de uma tag.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some(slot) = self
            .tags
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&name))
        {
            slot.1 = value;
        } else {
            self.tags.push((name, value));
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<String> {
        let idx = self
            .tags
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(name))?;
        Some(self.tags.remove(idx).1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.tags.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    fn get_or<'a>(&'a self, name: &str, default: &'a str) -> &'a str {
        self.get(name).filter(|v| !v.is_empty()).unwrap_or(default)
    }

    pub fn white(&self) -> &str {
        self.get_or("White", "?")
    }

    pub fn black(&self) -> &str {
        self.get_or("Black", "?")
    }

    pub fn event(&self) -> &str {
        self.get_or("Event", "?")
    }

    pub fn result(&self) -> &str {
        self.get_or("Result", "*")
    }

    /// Título curto, no estilo "Branco - Preto  1-0".
    pub fn title(&self) -> String {
        format!("{} - {}  {}", self.white(), self.black(), self.result())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_seven_tag_roster() {
        let h = Headers::default();
        let names: Vec<_> = h.iter().map(|(k, _)| k).collect();
        assert_eq!(names, SEVEN_TAG_ROSTER);
        assert_eq!(h.result(), "*");
    }

    #[test]
    fn set_is_case_insensitive_and_keeps_order() {
        let mut h = Headers::empty();
        h.set("White", "Anderssen");
        h.set("Black", "Dufresne");
        h.set("white", "Anderssen, A.");
        assert_eq!(h.white(), "Anderssen, A.");
        assert_eq!(h.iter().count(), 2);
    }
}
