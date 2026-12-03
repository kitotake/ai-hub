# Fix pack ai-hub — guide de branchement

> Écrit **sans avoir vu le code du dépôt** (seul l'audit était disponible). Les modules fournis sont
> autonomes ; les modifications de `main.rs`, `useHub.ts`, etc. sont décrites ci-dessous, à appliquer
> (ou à me renvoyer les fichiers pour que je le fasse).

## Ce qui a été vérifié ici
- `node --experimental-strip-types --test tests/*.test.*` → **5/5 OK** (`revision.ts`, `check-lock.mjs`).
- `ci.yml` : YAML valide ; `tsconfig.node.json` : JSON valide.
- **Rust : NON compilé, NON testé** (pas de cargo ici). Le code a été relu pour la syntaxe/types ; lance
  `cargo test --manifest-path crates/ai-hub-logic/Cargo.toml` pour confirmer.
- ESLint, `tsc -p tsconfig.node.json`, CI : non exécutés (pas de réseau pour installer les paquets).
- Actions GitHub épinglées par **tag** (`@v4`…), pas par SHA : je ne peux pas vérifier des SHA sans réseau.

## Étape 0 — installation
1. Copier `crates/`, `src/hooks/revision.ts`, `tests/*`, `scripts/check-lock.mjs`, `tsconfig.node.json`,
   `eslint.config.js`, `.github/workflows/ci.yml` à la racine du dépôt.
2. `src-tauri/Cargo.toml` : `ai-hub-logic = { path = "../crates/ai-hub-logic" }`.
3. Générer et **committer** les locks (M6) :
   `cargo generate-lockfile --manifest-path crates/ai-hub-logic/Cargo.toml` puis
   `cargo update -w --manifest-path src-tauri/Cargo.toml`. (Sans ça, `--locked` fera échouer la CI.)
4. `npm i -D eslint @eslint/js typescript-eslint eslint-plugin-react-hooks @types/node`
5. `package.json` scripts :
   ```json
   "lint": "eslint src --max-warnings 0",
   "typecheck": "tsc --noEmit && tsc -p tsconfig.node.json",
   "verify": "node scripts/check-contract.mjs && node scripts/check-lock.mjs && npm run typecheck && node --experimental-strip-types --test \"tests/*.test.*\""
   ```
   Si `tsc -p tsconfig.node.json` signale des erreurs dans `tests/ui/mock-tauri.ts` (le `any` de M10),
   les corriger par de vrais types — ne pas retirer le fichier du `include`.

## Rust (`src-tauri/src/main.rs`) — `use ai_hub_logic::*;`

| Audit | Branchement |
|---|---|
| **E1** `load_persisted` | Remplacer `fs::read` par `read_state(&path, 3, Duration::from_millis(150), \|p\| fs::read(p))`. `Missing` → migration `accounts.json` / premier lancement ; `Err(e)` → **ne rien écrire**, `report_startup_error` + quitter ; JSON invalide → garder la copie `.corrupt-<ts>` et mettre `degraded = true` dans `Store`. Appeler `writer.backup_once(&state_path)` après un parse réussi. Journaliser avant que `sanitize` supprime un compte. |
| **E2** `persist` | Ajouter `writer: StateWriter` dans `Store`. `persist()` devient `self.writer.write_with(&path, \|\| { let inner = self.lock(); serde_json::to_vec_pretty(&inner.data).map_err(io::Error::other) })`. Supprimer `write_atomic`. |
| **E3** `unload_idle` | Prendre `ops` **avant** de calculer `due`, puis `let due = due_ids(&hidden_since_secs, active.as_deref(), &known_ids, threshold, now_secs);`. Revalider juste avant chaque `wv.close()`. Si `close()` échoue : ne pas publier « unloaded », ne pas retirer `hidden_since`. Convertir les `Instant` en secondes depuis un `Instant` de référence. |
| **M1** `select_account` | Déplacer `ensure_webview(&app, &id)?` **avant** la boucle qui masque/ferme les autres instances. |
| **M3** `handle_new_window` | `match popup_policy(&url) { OpenExternally => open_external(..), BlockGoogleSignIn => notice("… use email sign-in or Open in browser"), BlockScheme => notice("Only https links can be opened.") }`. |
| **M4** | `on_navigation(\|url\| nav_scheme_ok(url))` → passer `nav_scheme_ok` directement (règle aussi L20 clippy). |
| **M5** `purge_orphans` | Signature `purge_orphans(ids: Vec<String>)` ; `let targets = purge_targets(&ids, &orphan_ids(), store.degraded()).map_err(\|_\| "State was rebuilt; purge refused.")?;` ; prendre `ops`. Mettre à jour `api.ts`, `mock-tauri.ts`, `check-contract.mjs`, confirmation en 2 temps dans `Maintenance.tsx` (motif d'`AccountItem`). |
| **L4** `sanitize` / commandes | Remplacer `Uuid::parse_str(s)` par `canonical_uuid(s)` ; rejeter si `None`. |
| **L5** `normalize_name` | Corps remplacé par `clean_name(raw, MAX_NAME)`. |
| **M8** `main()` | `std::panic::set_hook` + `report_startup_error(&data_dir, &msg)` ; remplacer `.expect(..)` par un `match` qui écrit le log (idéal : `tauri-plugin-dialog`, usage Rust). |
| **M2** | `Store.rev: u64` incrémenté à chaque mutation ; champ `revision: u64` dans `Snapshot`. |
| **L15** | `unload_after_secs.min(86_400)` dans `sanitize`. |

`logic.rs` existant : y laisser le reste (`parse_navigable`, `redact`, `next_hue`…) ou, pour E4, le déplacer
dans `crates/ai-hub-logic` (il n'a besoin que de `url`; `tauri::Url` = `url::Url`) puis adapter
`scripts/check-contract.mjs:10`.

## Frontend

**M2** (`useHub.ts`) :
```ts
const gate = useRef(createRevisionGate());
const pending = useRef(createPendingCounter());
// à chaque snapshot reçu (state(), act(), événements) :
if (gate.current.accept(s.revision)) setSnap(s);
// dans act() : pending.current.start(); try { … } finally { pending.current.end(); }
```
Ajouter `revision: number` dans `Snapshot` (`api.ts`) et dans le mock ; l'incrémenter à chaque mutation du mock.

**L17** : enregistrer les `listen(...)` **avant** `state()`, attendre leurs `unlisten`, puis `state()` et
appliquer via `gate.accept` — les événements arrivés entre-temps ne sont plus perdus.

**L5** : garder `maxLength={40}` (confort) ; le Rust fait foi.

## Triviaux
- **L1** `_tokens.scss:23-25` : `@use "sass:string";` en tête puis `string.unquote(...)` → `string.string.unquote(...)`.
- **L2** : supprimer `src/styles.scss`.
- **L3** : README — lockfiles présents, SCSS compilé (Dart Sass 1.108.2), ajouter les résultats d'audit.
- **L14** : `const NOT_LOADED: &str = "This instance is not loaded. Select it first.";` + `DEFAULT_WINDOW` réutilisé.

## Non couvert (nécessite le code et/ou Windows)
C1 (compilation réelle), M7 (`npm run build` avant tout build Rust local), L6–L13, L16, L18–L20,
et les tests manuels T1–T16.
