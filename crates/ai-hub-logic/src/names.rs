//! L5 — nettoyage des noms de compte.

/// Caractères de format Unicode (catégorie Cf) invisibles ou servant au spoofing bidi.
fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Retire caractères de contrôle (Cc) **et** de format, rogne, tronque à `max_chars`
/// points de code, renvoie `None` si le résultat est vide.
/// Note : `maxLength` HTML compte des unités UTF-16 ; le Rust fait foi.
pub fn clean_name(raw: &str, max_chars: usize) -> Option<String> {
    let filtered: String = raw
        .chars()
        .filter(|c| !c.is_control() && !is_hidden_format(*c))
        .collect();
    let truncated: String = filtered.trim().chars().take(max_chars).collect();
    let name = truncated.trim().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_invisible_and_bidi() {
        assert_eq!(
            clean_name("  Pro\u{200B}jet\u{202E}  ", 40).as_deref(),
            Some("Projet")
        );
        assert_eq!(clean_name("\u{FEFF}\u{200B}\u{2066}", 40), None);
        assert_eq!(clean_name("a\u{0007}b\n", 40).as_deref(), Some("ab"));
    }

    #[test]
    fn truncates_by_code_points() {
        assert_eq!(clean_name("ééééé", 3).as_deref(), Some("ééé"));
        assert_eq!(clean_name("ab   cd", 3).as_deref(), Some("ab"));
        assert_eq!(clean_name("   ", 40), None);
    }
}
