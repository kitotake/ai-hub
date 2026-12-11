AI HUB — COMMANDES MOBILE

Projet : AI Hub
Framework : Tauri 2 + React + TypeScript + Rust
Plateformes : Android et iOS

1. Récupération du projet
powershell
git clone https://github.com/kitotake/ai-hub.git
cd ai-hub
npm install


Vérifier les versions :

powershell
node --version
npm --version
rustc --version
cargo --version

2. Installation Android

Installer :

Android Studio
Android SDK
Android SDK Platform Tools
Android NDK
Android Build Tools
Android Command-line Tools
Java JDK (JBR fourni avec Android Studio)

Configurer les variables Windows :

powershell
[System.Environment]::SetEnvironmentVariable("JAVA_HOME", "C:\Program Files\Android\Android Studio\jbr", "User")

[System.Environment]::SetEnvironmentVariable("ANDROID_HOME", "$env:LOCALAPPDATA\Android\Sdk", "User")


Configurer NDK :

powershell
$VERSION = Get-ChildItem "$env:LOCALAPPDATA\Android\Sdk\ndk" | Select-Object -Last 1 -ExpandProperty Name

[System.Environment]::SetEnvironmentVariable("NDK_HOME", "$env:LOCALAPPDATA\Android\Sdk\ndk\$VERSION", "User")


Installer les targets Rust :

powershell
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android

3. Initialisation Android

Depuis la racine du projet :

powershell
npm run tauri android init


Cette commande initialise le projet Android dans la structure Tauri.

4. Développement Android

Lancer AI Hub sur Android :

powershell
npm run tauri android dev


Ouvrir Android Studio :

powershell
npm run tauri android dev -- --open


Afficher les appareils connectés :

powershell
adb devices


Installer manuellement un APK :

powershell
adb install app.apk

5. Générer APK Android

Générer un APK :

powershell
npm run tauri android build -- --apk


Générer un AAB pour Google Play :

powershell
npm run tauri android build -- --aab


Générer les APK pour les différentes architectures :

powershell
npm run tauri android build


Les fichiers générés se trouvent dans le dossier :

text
src-tauri/gen/android/app/build/outputs/

6. Installation iOS

Attention : cette étape nécessite un Mac.

Installer :

Xcode
Xcode Command Line Tools
Homebrew
CocoaPods
Rust

Installer les dépendances :

bash
xcode-select --install
brew install cocoapods


Installer les targets Rust :

bash
rustup target add aarch64-apple-ios x86_64-apple-ios aarch64-apple-ios-sim

7. Initialisation iOS

Depuis la racine du projet :

bash
npm install
npm run tauri ios init

8. Développement iOS

Lancer sur simulateur ou appareil connecté :

bash
npm run tauri ios dev


Ouvrir Xcode :

bash
npm run tauri ios dev -- --open

9. Générer l'application iOS

Compilation :

bash
npm run tauri ios build


La génération d'une application distribuable nécessite une configuration de signature Apple et un compte développeur adapté.

10. Vérifications avant compilation

Vérifier le frontend :

bash
npm run build


Vérifier les types :

bash
npx tsc --noEmit


Vérifier le projet :

bash
npm run verify


Tester Android :

bash
npm run tauri android dev


Tester iOS :

bash
npm run tauri ios dev

11. Adaptations nécessaires pour AI Hub Mobile

Avant de considérer le portage comme terminé, vérifier les points suivants :

Interface responsive pour smartphones.
Navigation adaptée aux écrans tactiles.
Gestion des tailles d'écran et orientations.
Gestion des permissions Android et iOS.
Stockage local compatible mobile.
Gestion sécurisée des identifiants.
Adaptation des fenêtres et WebView2 du desktop.
Vérification de la compatibilité des plugins Tauri.
Adaptation des connexions aux fournisseurs IA.
Gestion des erreurs réseau.
Tests sur appareils physiques.

Important : AI Hub utilise actuellement des fonctionnalités desktop. Les fonctions liées à la gestion des profils WebView2, aux fenêtres multiples et aux chemins Windows devront être adaptées ou remplacées pour Android et iOS.

12. Workflow complet Android
powershell
git pull
npm install
npm run verify
npm run tauri android init
npm run tauri android dev
npm run tauri android build -- --apk

13. Workflow complet iOS
bash
git pull
npm install
npm run verify
npm run tauri ios init
npm run tauri ios dev
npm run tauri ios build

14. Documentation officielle
Tauri Mobile : https://v2.tauri.app/start/
Prérequis : https://v2.tauri.app/start/prerequisites/
Android : https://v2.tauri.app/start/prerequisites/#android
iOS : https://v2.tauri.app/start/prerequisites/#ios
Commandes CLI : https://v2.tauri.app/reference/cli/

Fin du guide — AI Hub Mobile
