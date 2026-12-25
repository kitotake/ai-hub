//! Une clé d'API ne s'affiche jamais : ni `Debug`, ni `Display`, ni dans une erreur ou un journal.

use std::fmt;

#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Secret(value.into())
    }

    /// Seul accès à la valeur : l'en-tête d'autorisation de la requête.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Remplace toute occurrence de la clé dans `text` (un fournisseur peut citer la clé dans un message d'erreur).
    pub fn redact(&self, text: &str) -> String {
        if self.0.chars().count() < 4 {
            return text.to_owned();
        }
        text.replace(&self.0, "***")
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_the_value_and_redact_hides_it() {
        let secret = Secret::new("sk-abcdef123456");
        assert_eq!(format!("{secret:?}"), "Secret(***)");
        assert_eq!(
            secret.redact("bad key sk-abcdef123456 given"),
            "bad key *** given"
        );
        assert_eq!(
            Secret::new("ab").redact("ab"),
            "ab",
            "une valeur trop courte n'est pas masquée (faux positifs)"
        );
    }
}
