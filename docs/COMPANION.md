# AI Companion — le noyau, son contrat et la voix

Ce document décrit ce qui existe, ce qui a été décidé par défaut, et ce qui reste à faire. Il complète le cahier
des charges (v1.1) ; il ne le remplace pas.

Les sections 1 à 7 décrivent la **phase 1** (le noyau et son contrat) telle qu'elle a été livrée. La section 8
décrit la **phase 4** (conversations vocales et choix des voix). Les phases 2 et 3 (personnalités, écran, mémoire)
ont été faites séparément (commit `9911d43`) : ce document ne les décrit pas, et les mentions « pas commencé » ou
« aucune commande Tauri » des sections 1 et 7 datent d'avant.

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
| Voice Engine | fait en phase 4 : noyau, persistance, écrans | section 8 |
| Companion UI | écrans de profil et de mémoire faits (phases 2 et 3) ; **pas de discussion écrite** | `src/components/Companion.tsx` |
| AI Provider Adapter | **pas commencé** ; `companion_reply` est son point d'accroche | `src-tauri/src/companion.rs` |

Hors périmètre de la phase 1, volontairement (la persistance, les écrans et la voix sont arrivés ensuite) : aucune commande Tauri, aucun écran, aucun appel audio réel, aucune notification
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
* Kotlin : `android/app/src/test/java/dev/aihub/android/core/companion/` (la voix n'y est pas encore reprise : exemption déclarée) ;
* TypeScript : `tests/companion-contract.test.ts`, sur les types de `src/companion/contract.ts`.

`npm run check:companion` vérifie que chaque fichier est valide, décrit, et rejoué par chaque langage concerné
(les exceptions sont déclarées dans `scripts/check-companion.mjs`, avec leur raison).

Les valeurs attendues de `availability-cases.json`, `call-transitions.json`, `text-cases.json` et `profiles.json` ont
été vérifiées à la création par une implémentation de référence en Python, sans code partagé (le jour de la semaine
vient de `datetime`). Dans les tests Kotlin, le jour de la semaine est aussi comparé à `java.time` sur chaque jour
de 2000 à 2999.

Les valeurs attendues des fichiers de la voix (`voice-settings.json`, `voice-selection.json`,
`voice-transitions.json`, `speakable-cases.json`) ont été produites de la même façon (section 8.5).

**Ajouter une valeur ou un cas** : modifier le fichier de contrat, puis chaque langage ; le test du langage oublié
échoue. **Changer un comportement** : même chose. Ne jamais ajuster un fichier pour faire passer un test sans
comprendre lequel des deux a raison.

## 5. Lancer les tests

```bash
# Rust (noyau + conformance)
cargo test --manifest-path crates/ai-companion-core/Cargo.toml --locked

# TypeScript + gardes-fous du dépôt
npm run verify

# Interface (Playwright ; CHROMIUM_PATH si le navigateur n'est pas celui que Playwright installe)
npm run test:ui

# Kotlin : les tests tournent dans le workflow « Android APK » (ou ./gradlew testDebugUnitTest dans android/)

# Côté natif (la CI ne lance pas ces tests, voir 8.5) :
cargo test --manifest-path src-tauri/Cargo.toml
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

*(Mise à jour en phase 4 : voir aussi 8.7.)*

1. Trancher les points des sections 2 et 8.2 (surtout l'âge, l'accès à l'IA et la reconnaissance vocale locale).
2. ~~Persistance~~ : faite (`9911d43`, puis la voix en phase 4).
3. Second webview local pour un vrai écran de discussion : l'écran Companion s'affiche aujourd'hui dans la colonne
   de 260 px de la barre latérale (8.6).
4. Un seul adaptateur fournisseur par API, derrière une interface, avec clé dans le coffre du système.
5. ~~Voix~~ : faite en phase 4 ; puis les appels réels (service de premier plan de type micro, permission de
   notifications côté Android).

## 8. Phase 4 — conversations vocales et choix des voix

### 8.1 Ce qui existe

| Brique | Rôle | Où |
|---|---|---|
| Réglages et choix de la voix | réglages (voix, vitesse, hauteur, volume, mode de parole, traitement en ligne, information lue) ; choix de la voix par langue avec repli annoncé ; conditions de démarrage ; lecture à voix haute jamais spontanée | `ai-companion-core/src/voice.rs` |
| Conversation vocale | machine à états : 6 états, 14 événements, 7 actions | `voice_session.rs` |
| Texte à lire | retire mise en forme, code, liens, adresses et emojis ; découpe en morceaux de 200 caractères ; borne de 4 000 | `speakable.rs` |
| Consigne vocale | `build_voice_system_prompt` : quatre règles de plus, réponses courtes, pas d'emoji ; la consigne écrite est inchangée à l'octet près | `prompt.rs` |
| Persistance et commandes | réglages dans `companions/<id>.json` ; 7 commandes Tauri | `src-tauri/src/companion.rs` |
| Plateforme | Web Speech : voix du système, lecture, reconnaissance | `src/companion/speech.ts` |
| Pilote | enchaîne les événements et exécute les actions décidées par le noyau | `src/companion/voiceController.ts` |
| Écrans | section « Voix » des réglages ; panneau « Conversation vocale » dans la vue discussion | `VoiceSettings.tsx`, `VoiceConversation.tsx` |

Principe d'architecture : **le noyau décide, la plateforme exécute.** Le noyau ne touche ni au micro ni au
haut-parleur ; il reçoit ce que la plateforme sait faire (`VoiceCapabilities`) et ce qui s'est passé (un événement),
et rend la suite (l'état et les actions). Les commandes Tauri de la voix sont sans état : l'interface garde l'état
et le renvoie à chaque événement, la logique n'est écrite qu'une fois. Le pilote traite un événement à la fois.

### 8.2 Décisions prises par défaut (à confirmer)

1. **Le micro ne s'ouvre que sur une action de l'utilisateur.** Le mode par défaut est « appuyer pour parler », en
   **deux touches** (toucher pour parler, toucher pour envoyer), non en maintenant : c'est plus accessible, à
   confirmer. En **mains libres** (choisi par l'utilisateur), le micro se rouvre après chaque réponse qu'il a
   demandée ; il se referme après 8 secondes de silence, une prise de parole est limitée à 60 secondes, et la
   conversation se ferme après 5 minutes sans activité. **Aucune reprise automatique** après une panne.
2. **Le traitement en ligne est refusé par défaut.** Aucune voix « en ligne » n'est choisie ni proposée sans
   l'accord de l'utilisateur. Conséquence à connaître : la reconnaissance vocale d'une web view passe par un
   service en ligne ; **sans cette autorisation, on peut choisir une voix et l'écouter, mais pas lui parler.** Une
   reconnaissance locale (native) est à décider avant publication.
3. **Information obligatoire avant la première utilisation** (version 1) : on parle à une IA, la voix est
   synthétique, le micro ne s'ouvre qu'à la demande et un témoin le montre, rien n'est enregistré, et ce que
   « en ligne » veut dire. Elle est redemandée si son contenu change sur le fond. **Texte à faire relire par un
   juriste** (RGPD, obligation d'informer qu'on parle à une IA).
4. **Une conversation vocale est refusée pendant un appel.** L'application ne fournit pas encore l'état d'appel :
   la valeur passée est toujours « aucun appel » jusqu'à la phase 5.
5. **À l'oral, les réponses sont courtes et sans emoji**, quels que soient la longueur et les emojis choisis dans
   le profil (consigne vocale). À confirmer : c'est une décision de produit.
6. **Jamais de parole spontanée.** Une réponse n'est lue que si elle répond à ce que l'utilisateur vient de dire ;
   rappels et messages spontanés ne sont jamais lus. Le réglage « lire les réponses à voix haute dans la
   discussion écrite » existe dans le noyau, le contrat et le fichier, **mais n'a pas de bouton** : il n'y a pas
   encore de discussion écrite à lire.
7. **Pas de clonage de voix ni d'imitation d'une personne réelle** (aucune variante ne le représente ; la consigne
   l'interdit). Le noyau ne connaît pas l'âge apparent d'une voix : une plateforme qui le sait doit écarter
   elle-même les voix d'enfant.
8. **L'audio n'est jamais conservé**, et aucune transcription non plus (il n'existe pas encore d'historique). À
   décider avec l'historique de discussion.
9. **La fenêtre masquée coupe le micro.** Si la fenêtre devient invisible pendant l'écoute, le micro se ferme.
10. **Langue fixée à `fr-FR`** (l'interface n'existe qu'en français), dans `speech.ts`.

### 8.3 Règles de sécurité : où elles sont garanties

| Règle | Garantie | Preuve |
|---|---|---|
| Le micro ne s'ouvre que sur l'utilisateur (ou, en mains libres, après une réponse demandée) | `voice_session::step` : `start_capture` n'existe que sur un événement `user`, ou sur `speech_finished` en mains libres ; le micro est ouvert si et seulement si l'état est `listening` | test exhaustif sur 6 × 14 × 2 × 2 combinaisons ; même propriété revérifiée sur `voice-transitions.json` par TypeScript |
| L'assistante ne parle jamais d'elle-même | seul `assistant.reply_ready` depuis `thinking` déclenche `speak` ; une réponse tardive ou d'un tour annulé est ignorée ; `may_read_aloud` refuse rappels et messages spontanés | idem, tests du pilote, `voice-selection.json` |
| Rien ne part en ligne sans accord | `choose_voice` ignore toute voix en ligne tant que `allow_cloud` est faux ; `readiness` refuse une reconnaissance en ligne | `voice-selection.json`, U36, U42 |
| L'utilisateur sait qu'il parle à une IA et où sa voix est traitée | `readiness` vérifie l'information en premier ; consigne vocale : voix synthétique, jamais une personne réelle | tests, U35 |
| Pas de deux sessions audio | `readiness` : `call_in_progress` | `voice-selection.json` (l'application n'a pas encore d'appels) |
| Rien n'est enregistré | aucun champ ni commande ; `deny_unknown_fields` refuse par exemple un `store_audio` | tests de `companion.rs` |
| Le micro se ferme si on annule, quitte, change d'écran ou masque la fenêtre | pilote et crochet React | tests du pilote, U45 |
| Le texte lu ne fige pas l'application | `speakable` est linéaire (40 000 crochets ouvrants : 2,6 s avant correction ; sept entrées pathologiques, jusqu'à 400 000 caractères, passent aujourd'hui en moins d'une seconde au total) | `pathological_input_is_processed_in_linear_time` |

### 8.4 Le contrat de la voix

Quatre fichiers s'ajoutent à `contract/companion/` : `voice-settings.json` (41 cas), `voice-selection.json` (19 choix
de voix, 15 conditions de démarrage, 8 lectures), `voice-transitions.json` (88 lignes qui couvrent les 336
combinaisons, sans doublon) et `speakable-cases.json` (60 cas). `vocabulary.json` gagne 12 énumérations et 13
limites. Rust, TypeScript et la garde `check:companion` les rejouent ; **Kotlin ne les reprend pas encore** : les
exemptions sont déclarées avec leur raison (`scripts/check-companion.mjs`, `VocabularyTest.kt`), comme pour la
mémoire.

### 8.5 Ce qui a réellement été exécuté

* **Rust 1.97 (apt)** : `cargo fmt --check`, `cargo clippy --all-targets -D warnings` (cette fois avec un clippy
  récent), 103 tests unitaires et 12 de conformance du noyau.
* **Référence indépendante** : les valeurs attendues des fichiers de la voix viennent d'une implémentation Python
  écrite à part. `speakable` a de plus été comparé à Rust sur **35 000 textes aléatoires** (markdown, adresses,
  emojis, mots géants, crochets…) : 0 divergence. Ce script n'est pas dans le dépôt.
* **Défauts volontaires** : 36 dans le noyau, 22 dans le pilote, 16 dans l'interface ; tous détectés (deux mutants
  « équivalents », sans effet observable, ont été écartés). Une mutation a d'abord survécu (limite de découpage à
  200 caractères) : des cas aux bornes ont été ajoutés.
* **`src-tauri/src/companion.rs`** : ses 10 tests (3 existants, que la CI ne lance pas, et 7 nouveaux) ont été
  exécutés contre une maquette minimale de `tauri::State` et de `#[tauri::command]`, avec `clippy -D warnings`
  propre. **Le crate `src-tauri` lui-même n'a pas été compilé** (il demande Rust 1.92 et webkit2gtk). La CI ne
  lance pas `cargo test` sur `src-tauri` : cela vaudrait la peine de le faire.
* **TypeScript** : `npm run verify` (79 tests), `npm run test:ui` (51 scénarios Playwright dans Chromium, dont 13
  pour la voix avec de faux moteurs Web Speech, à 260 px de large).
* **Kotlin** : compilation avec `kotlinc` 2.0.21 (`-Werror`) et 30 tests JUnit (org.json 20240303 compilé depuis ses
  sources), **pas par Gradle**.

**Jamais exécuté** : un vrai moteur de parole (voix et reconnaissance) dans WebView2 ou une web view Android ;
l'autorisation du micro par ces web views ; Windows ; téléphone ; Gradle ; la compilation de `src-tauri`.

### 8.6 Limites connues

* **Reconnaissance vocale** : dans une web view, `SpeechRecognition` passe par un service en ligne et n'est peut-être
  pas exposée par WebView2 ou par une web view Android. L'écran le dit ; choisir et écouter une voix fonctionne sans.
  L'ajout d'une reconnaissance locale reste à décider.
* **Pas de discussion écrite** : `companion_reply` bâtit déjà la consigne système (vocale ou écrite) à partir du
  profil et des seuls souvenirs autorisés, puis répond « connexion IA non configurée ». On peut donc tester le
  micro et la transcription, mais l'assistante ne répond pas encore.
* **L'écran Companion s'affiche dans la colonne de 260 px** de la barre latérale. En le mesurant, l'en-tête
  débordait de 66 px (page qui défile de côté) et les bannières de confirmation et d'erreur n'avaient aucun style :
  les deux sont corrigés. La ligne d'ajout de souvenir (phase 3) reste très comprimée à cette largeur. Un second
  webview reste nécessaire pour un vrai écran de discussion.
* **Android** : ni miroir Kotlin de la voix, ni adaptateurs natifs (`TextToSpeech`, `SpeechRecognizer`).
* **Retour en arrière de version** : `deny_unknown_fields` fait refuser par une version antérieure un fichier
  contenant des réglages de voix.

### 8.7 Suite

1. Trancher les points de 8.2, surtout la reconnaissance locale et la relecture juridique de l'information.
2. Adaptateur fournisseur : remplacer la dernière ligne de `companion_reply` ; la discussion écrite pourra alors lire
   ses réponses (`companion_may_read_aloud`) et recevra son bouton.
3. Phase 5 : fournir l'état réel d'un appel à `readiness`.
4. Reprendre la voix côté Android (miroir Kotlin, adaptateurs natifs) avec son écran.
