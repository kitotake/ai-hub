# AI Companion — noyau, stockage, fournisseur d'IA, fenêtre et interface (phases 1 à 3)

Ce document décrit ce qui existe, comment c'est construit, ce qui a été vérifié et ce qui reste à vérifier. Il
complète le cahier des charges (v1.1) ; il ne le remplace pas.

## 1. État par phase

| Phase | Contenu | État |
|---|---|---|
| 1 | Architecture et noyau pur (profil, personnalités, mémoire, appels, disponibilités, contrat Rust/Kotlin/TypeScript) | **Fait** |
| 2 | Personnalités, création et personnalisation, **conversation écrite réelle**, fournisseur d'IA, historique | **Fait** (code et tests) ; vérifications Windows à exécuter (§9) |
| 3 | Mémoire personnalisée : stockage natif, consultation/modification/suppression, activation, **injection réelle**, protection des données | **Fait** (code et tests) ; vérifications Windows à exécuter (§9) |
| 4 | Conversations vocales et choix des voix | Non commencé |
| 5 | Appels à la demande | Règles et états dans le noyau (`call.rs`) ; aucun appel réel |
| 6 | Tests, sécurité, publication | Tests et gardes-fous en place pour 2 et 3 ; revue juridique et vérification d'âge à faire (§8) |

Hors MVP, volontairement non implémentés : fournisseur Anthropic, streaming des réponses, chiffrement au repos, export des
données, souvenirs suggérés par l'IA, miroir Android de la conversation.

## 2. Architecture

```
Companion (React, companion.html)         fenêtre Tauri « companion », indépendante de la fenêtre principale
  └─ src/companion/api.ts                  invoke(...) : 31 commandes, erreurs = codes courts
      └─ src-tauri/src/companion.rs        colle mince : commandes async, aucun accès réseau ni disque direct
          ├─ ai-companion-store            disque : compagnons, historique, profils fournisseur, suppression
          ├─ ai-companion-runtime          réseau : client OpenAI/Ollama, délais, annulation réelle, envoi
          └─ ai-companion-core             règles pures : profil, prompt, mémoire, conversation, format des échanges
```

| Crate / fichier | Rôle | Tests |
|---|---|---|
| `crates/ai-companion-core` | règles pures (sans disque ni réseau) ; `conversation.rs` (messages, contexte borné), `wire_openai.rs` (format des échanges), `prompt.rs` (consigne système, souvenirs autorisés seulement) | 84 (dont conformance sur `contract/companion/*.json`) |
| `crates/ai-companion-store` | `Repository` : un fichier par compagnon, `meta.json` (index, profils fournisseur, suppressions en attente), historique à part, suppression complète et reprise ; trait `SecretStore` | 43 |
| `crates/ai-companion-runtime` | `OpenAiCompatible` (reqwest, TLS natif), `Inflight` (annulation), `ReplyEngine` (envoi) | 38 |
| `src-tauri/src/companion.rs` | commandes Tauri (traduction en codes d'erreur) | 20 (dont 4 tests d'IPC de bout en bout) |
| `src-tauri/src/companion_window.rs` | création de la fenêtre, annulation à la fermeture | — (Windows, §9) |
| `src-tauri/src/credentials.rs` | Gestionnaire d'identification de Windows (`keyring`) ; hors Windows : aucun coffre | compilé contre l'API réelle de `keyring` (Linux), exécution : §9 |
| `src/companion/**`, `companion.html`, `src/styles/_companion.scss` | interface (chat, profil, mémoire, fournisseur, données) | 26 tests d'interface + 1 test réel (§9) |

**Dispositions sur disque** (`<données de l'application>/companions/`) :

```
<id>.json                          profil + souvenirs (format historique, inchangé)
meta.json                          compagnon actif, ordre, profils fournisseur, liaisons, suppressions en attente
conversations/<id>/<conv>.json     historique, séparé du profil et des souvenirs
trash/<id>-<nonce>/                données en cours de suppression
```

Aucun fichier `.bak` n'est créé pour ces données : une suppression ne laisse aucune copie récupérable par l'application.

## 3. Fournisseurs d'IA et clés d'API

* Un seul adaptateur, « compatible OpenAI » : `POST {adresse}/chat/completions`. Il couvre OpenAI et Ollama (adresse
  `http://localhost:11434/v1`, sans clé). L'utilisateur saisit lui-même le modèle : aucun identifiant de modèle n'est codé en dur.
* **Les appels réseau ne se font qu'en Rust.** La CSP du webview n'autorise que l'IPC (`connect-src ipc:`).
* Adresse : HTTPS partout ; HTTP en clair **seulement** vers cet ordinateur (`localhost`, `127.0.0.0/8`, `::1`) ; ni identifiants,
  ni paramètres, ni fragment dans l'adresse. **Aucune redirection n'est suivie** (la clé ne part jamais vers un autre hôte).
* Délais : connexion 10 s, total 120 s, plus une enveloppe de secours ; réponse bornée à 1 Mo ; réponse du fournisseur traitée
  comme donnée non fiable (nettoyée, tronquée à 16 000 caractères, affichée en texte brut).
* **Clé d'API** : saisie dans l'interface, rangée dans le Gestionnaire d'identification de Windows (`ai-hub.companion` /
  `provider-<id>`), jamais écrite dans un fichier, jamais renvoyée à l'interface (seul `has_key` sort), jamais dans une erreur
  ni un journal (type `Secret` sans `Debug`, détails d'erreur expurgés). Hors Windows, aucune clé ne peut être enregistrée.
* **Consentement** : rien n'est envoyé tant que l'utilisateur n'a pas autorisé l'hôte du fournisseur ; changer d'hôte retire
  le consentement.
* Profils fournisseur **partagés** entre compagnons, avec comptage des références (§6).
* **TLS** : `native-tls` (Schannel sous Windows) : magasin de certificats du système (y compris ceux d'entreprise), aucune
  bibliothèque cryptographique à embarquer. Sous Linux (CI), OpenSSL.

## 4. Envoi d'un message, personnalités, historique, mémoire

Ordre garanti par `ReplyEngine::send` : contrôles sans effet (compagnon, profil, fournisseur, consentement, clé, texte) →
message de l'utilisateur **écrit avant** l'appel réseau → consigne système reconstruite (profil + souvenirs **autorisés**) →
appel abandonnable → réponse écrite (ou échec, ou annulation) de façon atomique. Un échec de contrôle n'écrit rien : le texte
reste dans la zone de saisie.

* **Personnalités** : amicale, confidente, neutre ouvertes ; **affectueuse** (et romantique) réservées aux adultes : refusées
  par `current_age_status()` (toujours « inconnu » tant qu'aucune vérification d'âge n'existe), à la création, à
  l'enregistrement et à l'envoi. L'interface les affiche fermées, avec la raison, sans contournement.
* **Historique** : un fichier par conversation, 2 000 messages au plus, 100 conversations par compagnon ; contexte envoyé borné
  (40 messages, 24 000 caractères, consigne comprise) ; **la consigne système n'est jamais enregistrée**.
* **Mémoire** : désactivée par défaut ; injectée **seulement** si activée **et** dans une catégorie autorisée ; un souvenir
  supprimé ou modifié est aussitôt absent/remplacé à l'envoi suivant ; jamais de croisement entre compagnons.
* Un message resté « en attente » après un arrêt brutal est signalé « Envoi interrompu » et renvoyable sans doublon.

## 5. Annulation réelle

Annuler = **abandonner la tâche qui tient la requête HTTP** : la connexion se ferme, même si le fournisseur ne répond pas.
Une requête par compagnon (`Busy` sinon) ; `cancel_companion_reply` rend la main en moins d'une seconde. L'issue
(réponse/échec/annulation) est engagée sous le verrou du registre : une réponse et une annulation simultanées ne produisent
jamais deux issues. Annulation automatique : fermeture de la fenêtre Companion, rechargement de sa page, suppression du
compagnon, fermeture d'AI Hub. Limite : une résolution DNS bloquante finit seule dans un thread système.

## 6. Données personnelles et suppression

* Tout reste sur l'ordinateur ; seuls partent vers le fournisseur choisi, après consentement : les derniers messages, le profil
  et, si la mémoire est activée, les souvenirs autorisés.
* **Suppression d'un compagnon** (nom à saisir, vérifié aussi côté Rust) : engagement atomique dans `meta.json` → corbeille
  (renommage atomique) → clés devenues inutiles effacées → purge → contrôle (aucun chemin ni contenu de `meta.json` ne
  mentionne plus l'identifiant). Interrompue à n'importe quelle étape, elle **reprend au démarrage** (`recover_pending`).
  Une réponse qui arrive après la suppression n'écrit rien. Un échec d'effacement de clé n'est **jamais silencieux** : il est
  conservé, retenté et signalé.
* **Clé et profil fournisseur** : supprimés avec le dernier compagnon qui les utilise ; conservés (et signalés) s'ils servent
  encore. « Tout supprimer » efface tous les compagnons, profils fournisseur et clés.
* **Limites assumées** : l'effacement physique n'est pas garanti sur SSD ; les sauvegardes de Windows ou d'un antivirus
  échappent à l'application ; les messages déjà envoyés à un fournisseur ne peuvent pas être rappelés. L'interface le dit.
* Aucun `localStorage`, `sessionStorage`, IndexedDB ni cookie ; aucun identifiant dans l'adresse de la page (testé).
* **Chiffrement au repos et export** : prévus par l'architecture (fichiers par compagnon, `SecretStore`), **non implémentés**.
* La conformité au RGPD n'est **pas** acquise : elle demande une analyse juridique (§8).

## 7. Protection de la sidebar d'AI Hub

La sidebar doit rester identique. Garde-fous, tous dans `npm run verify` / `npm run test:ui` :

1. **Entrée frontend séparée** : `companion.html` ; la sidebar (`index.html`) ne charge aucun code ni style de Companion
   (`tests/sidebar-bundle.test.mjs` le vérifie sur le vrai build de production).
2. **Fichiers gelés** (`scripts/check-sidebar-frozen.mjs`, empreintes dans `scripts/sidebar-frozen.json`) : composants, styles,
   hooks, `main.tsx`, `index.html`, capacités Tauri. Deux fichiers partagés seulement (`App.tsx`, `main.scss`) ont une
   retouche bornée, épinglée par empreinte.
3. **Fonctions natives gelées** : `layout`, `geometry`, `current_sidebar`, `remember_window_size`, `sidebar_width` et le bloc
   de création de la fenêtre principale ; le CSS compilé de la sidebar est identique à la référence.
4. **Instantané de rendu** (`tests/ui/sidebar-frozen.test.mjs`, 8 états) : DOM et styles calculés identiques à la référence prise
   **avant** le projet sur le code d'origine. Ne jamais le régénérer pour « faire passer » un écart : en cas de changement de
   version de Chromium qui modifierait seulement la sérialisation, régénérer **depuis le commit d'origine**
   (`b40cc11`) avec `UPDATE_SIDEBAR_BASELINE=1`.
5. La fenêtre Companion a son propre libellé (`companion`), n'entre jamais dans `layout()` et n'écrit pas `state.json`.

**Aucun bouton Companion n'est ajouté à la sidebar** : le point d'entrée est Ctrl+Maj+C (limite connue : il ne fonctionne que
lorsque le focus est dans la sidebar, les raccourcis ne traversant pas les webviews).

**Sécurité des commandes** : les pages distantes (claude.ai, chatgpt.com…) ne peuvent appeler aucune commande Companion
(Tauri 2.13 : sans « application manifest », les commandes de l'application sont réservées aux origines locales ; vérifié dans
`webview/mod.rs` et par `a_provider_website_can_not_call_the_companion_commands`).

## 8. Décisions et points ouverts

| Sujet | État |
|---|---|
| Vérification d'âge | **À décider.** Mode « non adulte » par défaut : personnalité affectueuse et attachement élevé fermés, sans contournement. Options : déclaration (faible), signal de la plateforme, service tiers. |
| RGPD / information sur l'IA | **Non analysé juridiquement.** |
| Point d'entrée de la fenêtre | Ctrl+Maj+C conservé ; zone de notification ou menu possibles plus tard. |
| Chiffrement au repos, export | Hors MVP. |
| Fournisseur Anthropic, streaming | Hors MVP. |

## 9. Tests et vérifications

**Commandes** (depuis la racine du dépôt) :

```
npm run verify                         # contrats, sidebar gelée, verrous, TypeScript, ESLint, 65 tests JS
npm run build                          # deux pages : index.html (sidebar) et companion.html
npm run test:ui                        # Chromium : 38 tests existants + 8 instantanés de sidebar + 26 tests Companion
cargo test --manifest-path crates/ai-companion-core/Cargo.toml --locked       # idem store, runtime, ai-hub-logic
cargo test --manifest-path src-tauri/Cargo.toml                                # dont les tests d'IPC (hors CI)
```

**Test réel de bout en bout (opt-in)** : la vraie interface contre le vrai backend Rust, à travers l'IPC de Tauri, avec un faux
fournisseur local.

```
cargo test --manifest-path src-tauri/Cargo.toml --no-run       # affiche le chemin du binaire de test
REAL_BACKEND_BIN=<chemin du binaire> npm run test:real
```

**Résultats obtenus dans l'environnement de développement (Linux, sans Windows)** : voir le rapport de livraison ; tous passent :
core 84, store 43, runtime 38, ai-hub-logic 29, src-tauri 20 (+1 pont ignoré), JavaScript 65, interface 72 (+1 test réel
opt-in : réussi), build de production, clippy `-D warnings` et rustfmt sur tous les crates.

**Non exécuté (Windows requis) — à faire avant publication :**

| # | Vérification |
|---|---|
| T-C1 | Ctrl+Maj+C ouvre la fenêtre Companion ; une seconde fois, elle revient au premier plan ; fermer AI Hub la ferme et le processus se termine. |
| T-C2 | Sidebar mesurée à 260 px (68 px réduite), contenu du fournisseur sur le reste, fenêtre Companion ouverte puis fermée ; redimensionnement, maximisation, changement de DPI ; couleurs et polices identiques à des captures prises avant (README T6). |
| T-C3 | Enregistrer une clé : l'entrée apparaît dans le Gestionnaire d'identification (`ai-hub.companion`), disparaît avec « Supprimer la clé ». |
| T-C4 | Conversation réelle avec Ollama local, puis avec OpenAI (clé réelle). |
| T-C5 | Annulation avec un écouteur muet (PowerShell `TcpListener`) : `netstat -ano` montre la connexion disparaître ≤ 1 s après « Annuler » ; fermer l'application pendant une requête bloquée termine le processus en ≤ 3 s. |
| T-C6 | Suppression d'un compagnon : explorateur de fichiers et `cmdkey /list` sans trace ; un fichier verrouillé est signalé puis la suppression se termine au démarrage suivant. |
| T-C7 | Fermer et rouvrir AI Hub : compagnons, historique et consentement conservés. |
| T-C8 | Appel d'une commande Companion depuis une page de fournisseur (console du webview) : refusé. |
| T-C9 | Ouverture de `companion.html` en production (`npm run tauri build`) : page, styles et IPC. |
| T-C10 | Mémoire activée/désactivée observée dans les requêtes reçues par un faux serveur local. |

## 10. Limites connues

* Le code propre à Windows (`credentials.rs` côté Windows, création de la fenêtre WebView2) est compilé et relu mais **pas
  exécuté** ici ; le job CI `tauri-windows` le compile.
* `cargo test` du crate Tauri n'est pas lancé en CI (politique existante du dépôt) : les tests de stockage, d'annulation et de
  suppression vivent donc dans les crates `store` et `runtime`, qui, eux, tournent en CI.
* Les tests d'interface par défaut utilisent un faux backend en mémoire (`tests/ui/mock-companion.ts`) : ils prouvent le
  comportement de l'interface, pas celui de Rust ; le test réel opt-in ferme cet écart.
* L'instantané de la sidebar dépend de la sérialisation des styles calculés de Chromium (voir §7.4).

---

## Annexe — Phase 1 : décisions par défaut, règles de sécurité et contrat

(Texte de la phase 1, conservé ; les décisions « à confirmer » du §A.1 ont été reprises ou remplacées par le §8 ci-dessus.)

### A.1 Décisions prises par défaut en phase 1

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

### A.2 Règles de sécurité : où elles sont garanties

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

### A.3 Le contrat partagé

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

## Voix (phase 4)

Les réglages vocaux et la conversation vocale sont intégrés à la fenêtre Companion, avec les onglets Profil,
Mémoire, Fournisseur IA et Données. Les réglages sont conservés avec le compagnon et les anciens fichiers utilisent
des valeurs prudentes par défaut. Une transcription vocale passe par le même moteur de réponse et le même historique
que la discussion écrite ; le moteur reçoit un prompt adapté à l'oral.

Le micro ne s'ouvre qu'après une action explicite. L'accord aux traitements en ligne reste désactivé par défaut,
l'information sur la voix doit être reconnue avant de démarrer et les transitions sont décidées par le noyau commun.
Le navigateur peut envoyer l'audio au service de reconnaissance qu'il fournit ; l'interface l'annonce comme un
traitement en ligne et respecte le réglage de consentement.
