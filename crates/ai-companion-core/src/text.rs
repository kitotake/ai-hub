//! Nettoyage du texte saisi par l'utilisateur (nom, surnoms, centres d'intérêt, souvenirs…).
//!
//! La règle est partagée avec le Kotlin (`CompanionText.kt`) et vérifiée des deux côtés par
//! `contract/companion/text-cases.json`. Les listes ci-dessous sont **explicites** : le résultat ne dépend
//! pas des tables Unicode de la plateforme (JDK, Rust), qui évoluent à des rythmes différents.

/// Séparateurs : tout ce qui sépare deux mots. Les suites sont réduites à une seule espace.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Caractères invisibles ou servant au spoofing bidirectionnel et à la « contrebande » de texte
/// (les caractères « tag » U+E00xx cachent des instructions à un modèle de langage).
/// U+200C et U+200D restent permis : ils font partie de l'écriture de certaines langues et des emojis composés.
fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

/// Nettoie une saisie : les séparateurs deviennent une espace (suites réduites, bords rognés), les autres
/// caractères de contrôle et les caractères invisibles listés plus haut sont supprimés sans laisser d'espace.
/// Le résultat peut être vide ; c'est à l'appelant de décider si c'est une erreur.
pub fn clean_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut pending_space = false;
    for c in raw.chars() {
        if is_space(c) {
            pending_space = true;
            continue;
        }
        if c.is_control() || is_hidden_format(c) {
            continue;
        }
        if pending_space && !out.is_empty() {
            out.push(' ');
        }
        pending_space = false;
        out.push(c);
    }
    out
}

/// Comme [`clean_text`], mais conserve les retours à la ligne et l'indentation relative : un message de conversation
/// peut contenir du code ou une liste. Chaque ligne est nettoyée ; l'indentation commune est retirée (une tabulation
/// vaut 4 espaces, au plus 16 espaces d'indentation restent) ; les lignes vides en tête et en queue disparaissent ;
/// une suite de lignes vides est réduite à une seule.
pub fn clean_multiline(raw: &str) -> String {
    let unified = raw.replace("\r\n", "\n");
    let mut lines: Vec<(usize, String)> = Vec::new();
    for segment in unified.split(['\n', '\r', '\u{0085}', '\u{2028}', '\u{2029}']) {
        let indent: usize = segment
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        let text = clean_text(segment);
        if text.is_empty() && lines.last().is_none_or(|(_, l)| l.is_empty()) {
            continue;
        }
        lines.push((indent, text));
    }
    while lines.last().is_some_and(|(_, l)| l.is_empty()) {
        lines.pop();
    }
    let common = lines
        .iter()
        .filter(|(_, l)| !l.is_empty())
        .map(|(i, _)| *i)
        .min()
        .unwrap_or(0);
    lines
        .into_iter()
        .map(|(indent, text)| {
            if text.is_empty() {
                text
            } else {
                format!("{}{text}", " ".repeat((indent - common).min(16)))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Longueur en points de code Unicode (et non en octets ni en unités UTF-16).
pub fn char_count(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_separators_and_trims() {
        assert_eq!(clean_text("  Hello \t  world \n"), "Hello world");
        assert_eq!(clean_text("Line1\nLine2"), "Line1 Line2");
        assert_eq!(clean_text("A\u{00A0}B\u{3000}C"), "A B C");
    }

    #[test]
    fn drops_invisible_characters_without_leaving_a_space() {
        assert_eq!(clean_text("a\u{200B}b"), "ab");
        assert_eq!(clean_text("A\u{202E}B"), "AB");
        assert_eq!(clean_text("\u{FEFF}BOM"), "BOM");
        assert_eq!(clean_text("tag\u{E0041}s"), "tags");
        assert_eq!(clean_text("a \u{200B} b"), "a b");
    }

    #[test]
    fn controls_other_than_separators_are_dropped() {
        assert_eq!(clean_text("x\u{0085}y"), "xy");
        assert_eq!(clean_text("x\u{001F}y"), "xy");
        assert_eq!(clean_text("\u{0007}bell"), "bell");
    }

    #[test]
    fn keeps_letters_emoji_and_joiners() {
        assert_eq!(clean_text("é à ü"), "é à ü");
        assert_eq!(clean_text("😀 ok"), "😀 ok");
        assert_eq!(clean_text("e\u{0301}"), "e\u{0301}");
        assert_eq!(clean_text("👨\u{200D}👩"), "👨\u{200D}👩");
    }

    #[test]
    fn empty_when_nothing_visible_remains() {
        assert_eq!(clean_text("   "), "");
        assert_eq!(clean_text("\u{200B}\u{200E}"), "");
    }

    #[test]
    fn counts_code_points() {
        assert_eq!(char_count("é😀"), 2);
    }
}

#[cfg(test)]
mod multiline_tests {
    use super::clean_multiline;

    #[test]
    fn multiline_keeps_lines_and_relative_indentation() {
        assert_eq!(
            clean_multiline("def f():\r\n    return 1\r\n"),
            "def f():\n    return 1"
        );
        assert_eq!(clean_multiline("    a\n      b"), "a\n  b");
        assert_eq!(clean_multiline("\ta\n\t\tb"), "a\n    b");
    }

    #[test]
    fn multiline_collapses_blank_runs_and_trims_edges() {
        assert_eq!(clean_multiline("\n\n  \nx\n\n\n\ny\n\n"), "x\n\ny");
        assert_eq!(clean_multiline(" \n\t "), "");
    }

    #[test]
    fn multiline_removes_controls_and_hidden_characters() {
        assert_eq!(clean_multiline("a\u{7}b\u{200B}c\u{E0041}d"), "abcd");
        assert_eq!(clean_multiline("l1\u{2028}l2"), "l1\nl2");
    }
}
