//! Vocabulaire « sur le fil » : chaque énumération échangée avec l'interface, le Kotlin ou les fichiers
//! de contrat est déclarée **une seule fois**, avec son nom JSON. `ALL` donne l'ordre canonique, celui de
//! `contract/companion/vocabulary.json` (le test de conformance échoue si l'un des deux bouge seul).

macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($(#[$vmeta:meta])* $variant:ident => $wire:literal),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash,
            serde::Serialize, serde::Deserialize,
        )]
        $vis enum $name {
            $($(#[$vmeta])* #[serde(rename = $wire)] $variant),+
        }

        impl $name {
            /// Toutes les valeurs, dans l'ordre canonique du contrat.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// Nom JSON de la valeur.
            pub fn wire(self) -> &'static str {
                match self {
                    $($name::$variant => $wire),+
                }
            }

            /// Inverse de [`Self::wire`] : `None` si le nom est inconnu.
            pub fn from_wire(value: &str) -> Option<$name> {
                match value {
                    $($wire => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
}
