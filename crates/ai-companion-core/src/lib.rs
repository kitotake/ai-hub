//! Noyau pur d'AI Companion : la logique qui ne doit dépendre ni de Tauri, ni d'Android, ni du réseau.
//!
//! Il porte les règles du cahier des charges sous forme de code testé :
//!
//! * [`call`] — machine à états des appels : **aucun appel sans demande de l'utilisateur** ;
//! * [`availability`] — jours, horaires, périodes d'indisponibilité, heures silencieuses, notifications ;
//! * [`profile`] — relation et personnalisation, relations romantiques **réservées aux adultes** ;
//! * [`memory`] — mémoire consultable, modifiable, supprimable, désactivable ;
//! * [`prompt`] — consignes système avec règles de sécurité impératives ;
//! * [`conversation`] — messages, état de livraison, sélection du contexte envoyé au fournisseur ;
//! * [`wire_openai`] — format des échanges avec un fournisseur « compatible OpenAI » (sans réseau) ;
//! * [`text`] et [`time`] — nettoyage de texte et dates sans fuseau, partagés avec le Kotlin.
//!
//! Le noyau n'a ni horloge, ni générateur d'identifiants, ni accès disque : la plateforme lui fournit
//! l'heure locale, les identifiants et l'âge connu, et exécute les actions qu'il renvoie. Les formats JSON
//! et le comportement sont fixés par les fichiers de `contract/companion/`, rejoués par les tests de ce
//! crate et par ceux de l'application Android.

#[macro_use]
mod wire;

pub mod availability;
pub mod call;
pub mod conversation;
pub mod memory;
pub mod profile;
pub mod prompt;
pub mod text;
pub mod time;
pub mod wire_openai;
