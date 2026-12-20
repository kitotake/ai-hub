# AI Companion — phase 1 : le noyau et son contrat

Ce document décrit ce qui existe, ce qui a été décidé par défaut, et ce qui reste à faire. Il complète le cahier
des charges (v1.1) ; il ne le remplace pas.

## 1. Périmètre de cette phase

Un **noyau pur** : de la logique sans réseau, sans disque, sans horloge, sans Tauri ni Android, avec le contrat
de données qui la relie à Rust, Kotlin et TypeScript.

| Composant du cahier des charges | État | Où |
|---|---|---|
| Call Manager (appels à la demande) | états et règles faits | `crates/ai-companion-core/src/call.rs`, miroir Kotlin `CallMachine.kt` |
| Planification des disponibilités | fait | `availability.rs`, miroir `Availability.kt` |
| Companion Engine : profil, personnalités | profil et consignes système faits | `profile.rs`, `prompt.rs` (Kotlin : `CompanionProfile.kt`) |
| Memory Manager | fait côté Rust | `memory.rs` (Kotlin : avec l'écran de mémoire) |
| Privacy Manager | règles d'âge et de mémoire faites | `profile.rs`, `memory.rs` |
| Companion UI, Voice Engine, AI Provider Adapter | **pas commencés** | phases suivantes |

Hors périmètre, volontairement : aucune commande Tauri, aucun écran, aucun appel audio réel, aucune notification
du système, aucun appel à un fournisseur d'IA, aucune écriture sur disque. `src-tauri` ne dépend pas encore du
nouveau crate.

## 2. Décisions prises par défaut (à confirmer)

Le cahier des charges laisse ces points ouverts. Les valeurs ci-dessous sont des choix prudents, faciles à changer
(chacun est un test et un fichier de contrat).

1. **Hors disponibilité, un appel demandé n'est pas interdit : il exige une seconde confirmation explicite.**
   Les heures silencieuses protègent l'utilisateur de lui-même autant que de l'IA ; elles ne peuvent pas lui
   refuser un appel qu'il demande deux fois en connaissance de cause. L'assistante, elle, ne *propose* pas d'appel
   hors disponibilité.
2. **L'âge est fourni par la plateforme** (`AgeStatus`). `unknown` vaut « non adulte ». Les relations
   *affectueuse* et *romantique* et l'affection « élevée » sont réservées aux adultes (« compagne / compagnon »
   désignent un partenaire en français). **Comment établir qu'un utilisateur est adulte reste à décider** : AI Hub n'a
   ni compte ni serveur ; tant que ce n'est pas tranché, ces options restent fermées.
3. **La mémoire est désactivée par défaut.** La couper n'efface rien : plus rien n'est retenu ni transmis au modèle,
   mais l'utilisateur peut tout consulter, modifier et supprimer.
4. **Pas de reconnexion automatique** après une coupure : il faut un nouvel appel de l'utilisateur.
5. **Texte saisi** : les sauts de ligne et tabulations deviennent des espaces (`Names.normalize`, pour les noms de
   comptes, les supprime sans espace : c'est un autre besoin). Les caractères invisibles et de contrôle sont retirés,
   dont les caractères « tag » U+E00xx qui servent à cacher des instructions à un modèle de langage.
6. **Accès à l'IA** (phase suivante) : l'hypothèse de travail est une clé API fournie par l'utilisateur, sans
   serveur à nous, avec les appels réseau faits côté Rust ou Kotlin et jamais depuis l'interface (la CSP
   `connect-src ipc:` reste). AI Hub n'a aujourd'hui aucune intégration d'API : il ouvre les sites des fournisseurs.
   Ce changement contredit le principe « aucun code réseau » du README et doit être assumé comme tel.

## 3. Règles de sécurité : où elles sont garanties

| Règle du cahier des charges | Garantie | Preuve |
|---|---|---|
| L'assistante n'initie jamais un appel | `call::step` : l'action `Dial` n'existe que sur un événement `User`. L'assistante n'a qu'un événement, *proposer*. | Test exhaustif sur 8 états × 8 événements × 5 décisions (Rust et Kotlin), tableau `call-transitions.json` (200 combinaisons), et un test TypeScript qui l'énonce sur le fichier |
| Les horaires n'autorisent jamais l'IA à appeler | `Availability` ne produit qu'une décision (`CallGate`) ; une proposition hors disponibilité est ignorée | `availability-cases.json`, `call-transitions.json` |
| Rappels : autorisés par l'utilisateur, jamais en heures silencieuses | `may_notify` ; aucun type de notification « appel » | `availability-cases.json` |
| Romantique réservé aux adultes, protection des mineurs | `CompanionProfile::normalize` ; `build_system_prompt` revalide | `profiles.json`, tests de `prompt.rs` |
| Transparence sur la nature d'IA, pas de détresse ni de dépendance simulées, vie privée | `prompt::RULES`, ajoutées à toute consigne **avant** les données, sans retrait possible par la personnalisation | `every_allowed_combination_carries_every_rule` |
| Mémoire consultable, modifiable, supprimable, désactivable | `MemoryStore` | tests de `memory.rs`, `memory-state.json` |
| Une saisie ne se fait pas passer pour une instruction | `clean_text`, et les données du prompt sont dans un bloc balisé qu'elles ne peuvent pas fermer | tests de `prompt.rs` |

Le noyau réduit le risque, il ne le supprime pas : un modèle de langage reste faillible, et les formulations de
`prompt.rs` sont une **première proposition à relire**. Les conversations intimes relèvent du RGPD et de
l'obligation d'informer qu'on parle à une IA : à faire relire par un juriste avant toute publication.

## 4. Le contrat partagé

`contract/companion/*.json` fixe les noms, les limites et le comportement. Les mêmes fichiers sont rejoués par :

* Rust : `crates/ai-companion-core/tests/conformance.rs` (Rust est l'implémentation de référence) ;
* Kotlin : `android/app/src/test/java/dev/aihub/android/core/companion/` ;
* TypeScript : `tests/companion-contract.test.ts`, sur les types de `src/companion/contract.ts`.

`npm run check:companion` vérifie que chaque fichier est valide, décrit, et rejoué par chaque langage concerné
(les exceptions sont déclarées dans `scripts/check-companion.mjs`, avec leur raison).

Les valeurs attendues de `availability-cases.json`, `call-transitions.json`, `text-cases.json` et `profiles.json` ont
été vérifiées à la création par une implémentation de référence en Python, sans code partagé (le jour de la semaine
vient de `datetime`). Dans les tests Kotlin, le jour de la semaine est aussi comparé à `java.time` sur chaque jour
de 2000 à 2999.

**Ajouter une valeur ou un cas** : modifier le fichier de contrat, puis chaque langage ; le test du langage oublié
échoue. **Changer un comportement** : même chose. Ne jamais ajuster un fichier pour faire passer un test sans
comprendre lequel des deux a raison.

## 5. Lancer les tests

```bash
# Rust (noyau + conformance)
cargo test --manifest-path crates/ai-companion-core/Cargo.toml --locked

# TypeScript + gardes-fous du dépôt
npm run verify

# Kotlin : les tests tournent dans le workflow « Android APK » (ou ./gradlew testDebugUnitTest dans android/)
```

## 6. Ce qui a réellement été exécuté

À la création de cette phase, dans un environnement Linux sans Android SDK :

* Rust 1.97 : `cargo test` (tests unitaires et de conformance), `cargo fmt --check`, `cargo doc` sans avertissement ;
  `clippy -D warnings` avec la chaîne 1.75 d'Ubuntu seulement (pas de clippy récent disponible sur place) ;
* Kotlin : compilation avec `kotlinc` 2.0.21 (`-Werror`) et exécution des tests par un lanceur local, **pas par
  Gradle** ; les sources ne sont donc compilées par AGP et Gradle que lors du premier passage du workflow Android ;
* TypeScript : `npm run verify` complet ;
* des mutations volontaires du code (inversion d'une règle d'appel, plage horaire, âge, texte, limites…) pour
  vérifier que les tests détectent bien les régressions : toutes l'ont été, en Rust, en Kotlin et en TypeScript.

**Jamais exécuté** : Windows, téléphone, `clippy` récent, `gradlew`, les tests Playwright.

## 7. Suite

1. Trancher les points de la section 2 (surtout l'âge et l'accès à l'IA).
2. Persistance : écrire `companion.json` et la mémoire avec l'écriture atomique existante (`.bak`, `.corrupt-…`).
3. Commandes Tauri et second webview local (la barre latérale de 260 px ne peut pas porter un écran de chat).
4. Un seul adaptateur fournisseur par API, derrière une interface, avec clé dans le coffre du système.
5. Voix, puis appels réels (service de premier plan de type micro, permission de notifications côté Android).
