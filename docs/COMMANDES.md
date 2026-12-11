AI Hub — Guide des commandes

Projet : AI Hub
Version : 0.0.2
Plateforme : Windows 10 / 11
Technologies : React, TypeScript, Rust, Tauri 2, WebView2

1. Prérequis

Installer les outils suivants :

Outil	Version minimale
Windows	10 / 11
Node.js	22.6+ recommandé
npm	Fourni avec Node.js
Rust	1.92+
Visual Studio Build Tools	MSVC + workload C++
WebView2 Runtime	101+

Vérifier les installations :

powershell
node --version
npm --version
rustc --version
cargo --version

2. Récupérer le projet
powershell
git clone https://github.com/kitotake/ai-hub.git
cd ai-hub

3. Installer les dépendances

Installation classique :

powershell
npm install


Installation reproductible à partir du fichier lock :

powershell
npm ci


Installer Chromium pour les tests UI :

powershell
npx playwright install chromium

4. Lancer le projet

Démarrer AI Hub en mode développement :

powershell
npm run tauri dev


Cette commande lance :

Le frontend React.
Le serveur Vite.
L'application native Tauri.
Les WebView2 associés aux instances.
5. Commandes de vérification
Vérification complète
powershell
npm run verify


Effectue les vérifications suivantes :

Contrat Rust / TypeScript.
Vérification des fichiers Cargo.lock.
Vérification de l'identité de l'application.
Vérification des fournisseurs.
Vérification des fichiers suivis par Git.
TypeScript.
ESLint.
Tests unitaires.
Tests frontend et interface
powershell
npm run test:ui


Lance les tests Playwright avec un backend Tauri simulé.

Tests Rust
powershell
npm run test:rust


Teste notamment la persistance, les migrations et la récupération du backend.

Compilation frontend
powershell
npm run build


Génère le frontend de production dans dist/.

6. Compilation de l'application Windows

Créer l'exécutable sans bundle d'installation :

powershell
npm run tauri build -- --no-bundle


Emplacement de l'exécutable :

text
src-tauri/target/release/ai-hub.exe

7. Commandes Rust avancées
Tests du cœur logique
powershell
cargo test --manifest-path crates/ai-hub-logic/Cargo.toml

Tests du backend Tauri
powershell
cargo test --manifest-path src-tauri/Cargo.toml

Vérifier la compilation Rust
powershell
cargo check --manifest-path src-tauri/Cargo.toml

Vérification Clippy du cœur logique
powershell
cargo clippy --manifest-path crates/ai-hub-logic/Cargo.toml --all-targets -- -D warnings

Vérification Clippy du backend
powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

8. Benchmark et performances

Le projet contient un script PowerShell dédié aux mesures.

Mesurer l'utilisation disque
powershell
.\BENCHMARK.ps1 -DiskUsage

Lancer un benchmark
powershell
.\BENCHMARK.ps1 -Label "test" -SettleSec 60


Permet notamment d'étudier :

La consommation mémoire.
Le CPU.
La latence.
L'espace disque.
Le comportement avec plusieurs instances.
9. Icônes Tauri

Régénérer les icônes à partir d'une image PNG :

powershell
npx tauri icon image.png

10. Dépannage
Problème	Solution
icons/icon.ico not found	npx tauri icon image.png
frontendDist ../dist doesn't exist	npm run build
Port 1420 occupé	Vérifier vite.config.ts et tauri.conf.json
npm test échoue	Vérifier Node.js 22.6+
Erreur Google Login	Utiliser la connexion par email ou le navigateur
WebView2 ne démarre pas	Vérifier la version de WebView2 Runtime
Profil non supprimé	Maintenance > Scan puis Purge, après vérification
Erreur Rust remove_profile	Vérifier src-tauri/src/compat.rs
11. Ordre recommandé pour travailler
Première installation
powershell
git clone https://github.com/kitotake/ai-hub.git
cd ai-hub
npm ci
npx playwright install chromium
npm run verify
npm run tauri dev

Développement quotidien
powershell
npm run tauri dev

Avant un commit
powershell
npm run verify
npm run test:ui
npm run test:rust

Générer une version de production
powershell
npm run verify
npm run build
npm run tauri build -- --no-bundle

12. Emplacements importants
Élément	Emplacement
Frontend	src/
Backend Rust	src-tauri/src/
Configuration Tauri	src-tauri/tauri.conf.json
Logique métier Rust	crates/ai-hub-logic/
Tests	tests/
Tests UI	tests/ui/
Scripts	scripts/
Benchmark	BENCHMARK.ps1
CI GitHub	.github/workflows/ci.yml
13. Données de l'application

Emplacement des données sous Windows :

text
%APPDATA%\dev.aihub\


Emplacement des profils WebView2 :

text
%LOCALAPPDATA%\dev.aihub\EBWebView\


Attention : ne pas supprimer manuellement ces dossiers si tu souhaites conserver les sessions et les connexions des instances AI Hub.

Document de référence des commandes AI Hub v0.0.2.