# Faits de plateforme utilisés (vérifiés le 2026-12-08)

Chaque fait lie une décision du code à sa source. « Lu » = lu dans la source citée ; « Déduit » = conséquence logique à confirmer sur appareil.

| # | Fait | Statut | Source |
|---|---|---|---|
| 1 | `ProfileStore` (créer/lister/supprimer) et `Profile` existent depuis androidx.webkit 1.9.0 ; usage conditionné à `WebViewFeature.MULTI_PROFILE` | Lu | https://developer.android.com/reference/androidx/webkit/ProfileStore |
| 2 | Un `Profile` regroupe cookies, stockage web, contrôleur de service workers, permissions de géolocalisation (et cache HTTP en option) | Lu | https://developer.android.com/reference/androidx/webkit/Profile |
| 3 | `deleteProfile` lève `IllegalStateException` s'il reste des WebView vivantes, et si le profil a été chargé via `getOrCreateProfile`/`getProfile` ; le profil `Default` n'est pas supprimable | Lu | https://developer.android.com/reference/androidx/webkit/ProfileStore |
| 4 | Implémentation : `Delete` renvoie `kInUse` dès que l'instance du profil est chargée en mémoire ; aucune décharge dans ce fichier. Donc un profil utilisé ne se supprime qu'après la fin du processus | Lu | https://chromium.googlesource.com/chromium/src/+/main/android_webview/browser/aw_browser_context_store.cc |
| 5 | `getAllProfileNames` ne charge aucun profil (liste seulement) | Lu (même fichier, `List`) | idem |
| 6 | `WebStorageCompat.deleteBrowsingData(profile.getWebStorage(), …)` efface cache, cookies et stockage JavaScript d'un profil (androidx.webkit 1.13.0, feature `DELETE_BROWSING_DATA`) | Lu | https://developer.android.com/reference/androidx/webkit/WebStorageCompat |
| 7 | `WebViewCompat.setProfile(webView, name)` fixe le profil d'un WebView ; à appeler avant tout autre usage de ce WebView | Lu (signature) + README d'origine (contrainte) | https://developer.android.com/reference/androidx/webkit/WebViewCompat |
| 8 | Pour une app ciblant Lollipop ou plus, les cookies tiers sont refusés par défaut, par WebView (`setAcceptThirdPartyCookies`) | Lu | https://developer.android.com/reference/android/webkit/CookieManager |
| 9 | `CookieManager.flush()` force l'écriture des cookies sur disque | Lu | idem |
| 10 | Google refuse OAuth dans les WebView intégrés Android (`disallowed_useragent`) | Lu | https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/ |
| 11 | `Window::add_child` (multiwebview Tauri) : desktop + feature `unstable` seulement | Lu | https://docs.rs/tauri/latest/tauri/window/struct.Window.html |
| 12 | AGP 8.7 : Gradle ≥ 8.9, Build Tools 34.0.0, JDK 17, API maximum 35 | Lu | https://developer.android.com/build/releases/agp-8-7-0-release-notes |
| 13 | androidx.webkit : 1.13.0 (mars 2025) ajoute `deleteBrowsingData` ; 1.15.0 relève minSdk à 23 ; 1.17.1 retire Kotlin de la bibliothèque ; dernière stable 1.18.0 (oct. 2026) | Lu | https://developer.android.com/jetpack/androidx/releases/webkit |
| 14 | SHA-256 de `gradle-8.9-bin.zip` : `d725d707bfabd4dfdc958c624003b3c80accc03f7037b5122c4b1d0ef15cecab` | Recoupé (plusieurs dépôts) | fichiers `gradle-wrapper.properties` publics |
| 15 | SHA de commit des actions : checkout v4.2.2 `11bd719…`, setup-java v4.7.1 `c5195ef…`, upload-artifact v4.6.2 `ea165f8…`, download-artifact v4.1.8 `fa0a91b…` | Recoupé (plusieurs dépôts) | workflows publics |

## Non vérifié

- Version minimale de WebView supportant `MULTI_PROFILE` (non documentée dans les pages lues) : le code teste la fonctionnalité à l'exécution.
- Comportement exact sur l'appareil cible de #3/#4 (le laboratoire D1/D2 le mesure).
- minCompileSdk d'androidx.webkit 1.13.0 (hypothèse : 35).
- Fournisseurs : URL d'accueil, domaines, identifiants (voir README).
