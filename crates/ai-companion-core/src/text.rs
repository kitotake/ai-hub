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
