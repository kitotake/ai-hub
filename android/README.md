# AI Hub Android — prototype J1

> **Etat.** Ce code est compile et ses tests JUnit sont executes par GitHub Actions (workflow `android.yml` : `:app:assembleDebug`, puis `:app:testDebugUnitTest`).
> Son comportement sur telephone se verifie avec `docs/J1-TEST-PROTOCOL.md`. Ce qui a ete reellement execute, et ou, est liste en bas de ce fichier.

## Ce que c'est

Le portage Android d'AI Hub, en **ajout pur** : un dossier `android/` et un workflow `.github/workflows/android.yml`.
Aucun fichier du projet d'origine n'est modifié ni remplacé.

Application Android native (Kotlin) : **un `WebView` par instance, chacun lié à un profil WebView nommé** (`androidx.webkit` `Profile`),
donc cookies, stockage web, cache et service workers séparés. Les 11 fournisseurs du projet d'origine sont présents.
L'interface est native pour l'instant ; l'interface React d'AI Hub viendra se brancher sur les mêmes commandes (étape J3).

## Obtenir l'APK sans Android Studio

1. Forkez `kitotake/ai-hub` sur votre compte GitHub (ou créez un dépôt à vous).
2. Créez une branche `android`, copiez le contenu de ce paquet à la racine du dépôt (il ne crée que des fichiers nouveaux), puis `git push`.
3. Onglet **Actions** → workflow **Android APK** → ouvrez le run → artefact **ai-hub-android-debug** (un zip contenant l'APK).
4. Variante plus simple depuis le téléphone : **Actions → Android APK → Run workflow**, cochez `publish_release`.
   L'APK apparaît dans **Releases** (pré-release), téléchargeable directement depuis le navigateur du téléphone.
5. Sur le téléphone : autorisez « Installer des applis inconnues » pour le navigateur ou le gestionnaire de fichiers, puis ouvrez l'APK.

Les APK sont tous signés avec la **même clé de debug publique** (`app/aihub-debug.keystore`) : une nouvelle version s'installe par-dessus
la précédente **sans désinstaller, donc sans perdre les sessions**. Cette clé n'est pas secrète (mot de passe `android`, comme le
`debug.keystore` standard d'Android) ; les builds de release devront utiliser une clé tenue dans les secrets CI.

## Ce que fait le prototype J1

- Ajouter, renommer, recolorer, réordonner, supprimer des instances (jusqu'à 20), choix du fournisseur parmi 11.
- Deux instances d'un même fournisseur avec deux comptes différents : chacune a son profil WebView isolé.
- Changement d'instance par pastilles en bas, panneau Hub (☰), recharger, accueil, ouvrir dans le navigateur, lien collé (https + domaines du fournisseur).
- État persistant (`state.json` : écriture atomique, copie `.bak`, copie `.corrupt-…`, mode dégradé), politique mémoire (garder / 5 min / 15 min / immédiat).
- Liens et fenêtres : `target=_blank` en https → navigateur par défaut ; connexion Google bloquée avec message ; schémas non web bloqués.
- **Suppression de profil conforme à la contrainte de la plateforme** (voir ci-dessous), recherche et purge des profils orphelins en deux confirmations.
- **Laboratoire** (Hub → *Laboratoire d'isolation*) qui mesure sur votre téléphone : `MULTI_PROFILE`, isolation de deux profils sur la même origine
  (cookie, localStorage, IndexedDB, CacheStorage), persistance après redémarrage complet, comportement réel de la suppression de profil.

## La contrainte qui structure la suppression

Dans le code de Chromium (`android_webview/browser/aw_browser_context_store.cc`), `Delete` renvoie « en cours d'utilisation » dès qu'une instance
du profil est chargée dans le processus, et rien n'y décharge un profil. Donc **un profil utilisé pendant la session ne peut être supprimé
qu'après la fin du processus**. L'application fait donc, pour une suppression :

1. enregistrer l'intention (`pending-delete.json`) **avant** toute modification ;
2. retirer le compte de l'état, détruire son WebView ;
3. **effacer immédiatement** ses données (`WebStorageCompat.deleteBrowsingData` du profil, sinon cookies + stockage) : la session est fermée tout de suite ;
4. tenter `deleteProfile` ; s'il est refusé, le dossier est supprimé **au prochain démarrage du processus**, avant de créer le moindre WebView.
   Un profil encore référencé par un compte n'est jamais supprimé par ce balayage.

« Hub → Quitter complètement » termine le processus pour finaliser les suppressions en attente.

## Architecture

```
core/      Kotlin pur, testé sur JVM : modèle, fournisseurs, politique de navigation, noms, palette, codec d'état,
           ProfileLifecycle (suppression/balayage/orphelins), HubEngine (les commandes), ports (interfaces)
data/      AtomicStateStore (state.json), TombstoneStore (suppressions en attente)
profiles/  WebKitProfileGate : le seul fichier qui parle à ProfileStore / Profile
web/       un WebView par instance, clients de navigation et de fenêtres, réglages communs
lab/       laboratoire d'isolation (page sonde packagée dans assets/lab/probe.html)
ui/        écran natif, Hub, dialogues, MainActivity (assemblage, aucune règle métier)
```

`HubEngine` expose les mêmes commandes que le contrat Tauri d'origine ; l'UI native d'aujourd'hui, puis le pont React, appellent ces méthodes.

| Commande Tauri d'origine | Méthode Kotlin |
|---|---|
| `create_account(name, provider)` | `create(rawName, providerId)` |
| `rename_account(id, name)` | `rename(id, rawName)` |
| `set_account_color(id, hue)` | `setColor(id, hue)` |
| `move_account(id, direction)` | `move(id, direction)` |
| `select_account(id)` | `select(id)` |
| `reload_account(id)` | `reload(id)` |
| `home_account(id)` | `home(id)` |
| suppression, lien collé, mémoire, orphelins (noms exacts non lus dans le dépôt d'origine) | `remove`, `navigate`, `setMemoryPolicy`, `scanOrphans` / `purgeOrphans` |
| état / événements (`revision` croissante) | `snapshot()` + `addListener` |

## Interface mobile (refonte)

- **Thème « OLED black × burnt orange × dark copper »** : une seule palette, `core/ThemePalette.kt` (noir `#080706`, surfaces `#100D0A` `#17110D` `#21160F`, orange brûlé `#B84A08` pour les actions principales avec texte blanc, cuivre `#8C3B16` pour les séparations et bordures, ambre `#D47720` pour les états actifs et titres de section, texte `#F2ECE5` / `#A69A90`, bordure `#382419`, succès `#39966A`, erreur `#CF554B`). `ui/Ui.kt` en tire les composants (boutons principal, secondaire, destructif et « Fermer », carte, champ de saisie) ; `res/values/colors.xml` en recopie les valeurs pour le thème Android, et `ThemePaletteTest` vérifie qu'elles restent identiques et que tous les contrastes atteignent le seuil de lisibilité. Aucune couleur écrite en dur ailleurs. Dérivées : conteneurs d'erreur et d'avertissement des bandeaux, et rouge `#C62828` du bouton « Fermer » (le texte blanc sur l'erreur officielle ne ferait que 4,1:1). L'icône du lanceur (`ic_launcher_foreground`) n'est pas modifiée ; `LogoView` en reprend la géométrie dans l'orange de l'interface.
- **Barre du haut** : ☰ (menu AI Hub), logo compact, instance active et fournisseur, « + » épinglé (toujours visible), ⋮. Le menu ⋮ regroupe : actualiser, accueil du fournisseur, ouvrir dans le navigateur, coller un lien, gérer l'instance, adresse e-mail du téléphone, ajouter, menu AI Hub.
- **Changer d'instance par balayage vertical** (vers le haut = suivante, vers le bas = précédente, dans l'ordre du Hub) :
  - **à deux doigts sur la page** : un doigt continue de la faire défiler, deux doigts qui montent ou descendent ensemble changent d'instance (aucun conflit avec la lecture d'une conversation) ;
  - **à un doigt** sur la barre du bas (les pastilles défilent toujours à l'horizontale), sur le rail de droite (un point par instance) ou sur le titre de la barre du haut.
  La page suit le doigt pendant le geste, arrive du bas ou du haut au relâchement, et un trait orange très discret s'étire en haut de la page. `core/SwipeTracker` (machine à états, testée sur JVM) décide ; `ui/SwipeSurface` n'est que l'adaptateur Android. Seule l'instance affichée change : aucun profil, cookie ni WebView n'est touché. TalkBack : le rail expose « défiler vers l'avant / l'arrière ». Une astuce affichée une seule fois dit où balayer.
- **Fin de liste** : un balayage vers le haut sur la dernière instance ouvre une fenêtre « Créer une nouvelle instance » avec la case « Ne plus afficher cette page ». Une fois cochée, le réglage est enregistré (SharedPreferences, fichier `aihub_prefs`, séparé de l'état des comptes) et le balayage revient à la première instance (c'est aussi le cas quand la limite d'instances est atteinte). Menu AI Hub, section Paramètres : l'interrupteur le réactive.
- **Accueil** (aucune instance) : présentation, ajout d'une instance et fournisseurs disponibles (un appui crée une instance de ce fournisseur).
- **Menu AI Hub** : logo, gestion des instances, paramètres, gestion de la mémoire, maintenance, laboratoire d'isolation, diagnostic, quitter. Les outils J1 sont conservés.
- **Fenêtres et menus** : thème Android dédié (`Theme.AiHub.Dialog`, `Widget.AiHub.PopupMenu`) : carte sombre aux coins arrondis, boutons en ambre, cases et interrupteurs en orange brûlé, champs de saisie avec bordure ambre au focus.

## Écarts et inconnues assumés

- **Fournisseurs** : identifiants, URL d'accueil et domaines sont écrits d'après le README d'origine, **pas copiés de `src/providers.ts`** (non lu). À réconcilier.
- `create` sélectionne l'instance créée ; le nom au-delà de 40 caractères est refusé ; l'algorithme de teinte est le nôtre (l'original garantit ≥ 80° entre les trois premières). Comportements d'origine à confirmer.
- Messages en français écrits en dur dans le code (à externaliser avec l'internationalisation de l'UI React).
- Pas encore : interface React, envoi de fichiers, téléchargements (`DownloadListener`, `blob:`), micro/caméra, états de page « connexion / Google / autre », tests instrumentés.
- Android peut tuer le processus en arrière-plan : « garder en mémoire » ne garantit donc pas de conserver les pages (la connexion, elle, est conservée).
- Connexion Google dans un WebView : refusée par Google (politique d'OAuth), Gemini et « Continuer avec Google » sont concernés.
- Les actions GitHub sont épinglées par SHA de commit (vérifiés par recoupement de sources) ; le verrouillage des dépendances Gradle n'est pas généré
  (`gradle dependencies --write-locks` à lancer une fois le build vert).

## Si le CI échoue

- *« Dependency … requires libraries and applications that depend on it to compile against version 36 or later »* : monter `compileSdk` à 36,
  AGP à ≥ 8.9.1 et Gradle à ≥ 8.11.1 (changer `GRADLE_VERSION` **et** `GRADLE_SHA256` dans le workflow).
- Erreur de compilation Kotlin : copiez les lignes `e: file://…` du log, elles suffisent pour corriger.
- Tests unitaires en échec : l'APK est tout de même produit ; le rapport est dans l'artefact `unit-test-reports`.
- Android Studio en local : lancez une fois `gradle wrapper --gradle-version 8.9` dans `android/` pour générer `gradlew`.

## Versions

AGP 8.7.3 · Gradle 8.9 · Kotlin 2.0.21 · JDK 17 · compileSdk 35 · targetSdk 34 · minSdk 26 · `androidx.webkit:webkit:1.13.0`
(première version avec `deleteBrowsingData` ; la dernière stable est 1.18.0, non retenue faute de pouvoir vérifier ses exigences de compilation).
Dépendances de test : `junit:junit:4.13.2`, `org.json:json:20240303`.

## Ce qui a réellement été exécuté (et ce qui ne l'a pas été)

| Vérifié par exécution | Non vérifié |
|---|---|
| La page `assets/lab/probe.html` dans Chromium headless : écriture/lecture des 4 stockages, isolation entre deux profils, témoin « même profil », persistance après relance | **Toute la compilation Kotlin/Gradle** (desormais executee par la CI) |
| Syntaxe du workflow YAML, des XML, équilibre des accolades, résolution des imports internes | Les tests JUnit (desormais executes par la CI) |
| Valeurs attendues des tests calculées par une implémentation de référence Python indépendante | Tout comportement d'Android WebView sur un vrai téléphone |

Documentation des faits de plateforme et de leurs sources : `docs/platform-facts.md`. Protocole de test sur téléphone : `docs/J1-TEST-PROTOCOL.md`.
