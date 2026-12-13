AI HUB — COMMANDES MOBILE ANDROID

Projet : AI Hub
Application mobile : Kotlin natif
Dossier Android : android/
Package : dev.aihub.android
Version mobile : J1
Téléphone de référence : Samsung Galaxy A55
Build : Gradle

1. Architecture du projet

Attention : AI Hub possède deux parties distinctes.

Projet	Technologie	Utilisation
Desktop	React + TypeScript + Tauri	Application Windows
Mobile	Kotlin + Android SDK	Application Android

Le projet Android se trouve dans :

text
ai-hub/
├── src/
├── src-tauri/
├── crates/
└── android/
    ├── app/
    ├── gradle/
    ├── build.gradle.kts
    ├── settings.gradle.kts
    └── gradlew.bat


Important : ne pas utiliser les commandes Tauri Android pour construire l'application Kotlin native.

2. Prérequis Windows

Installer :

Android Studio
Android SDK
Android SDK Platform Tools
Android SDK Build Tools
Android SDK Platform 35
Android NDK si nécessaire
Java JDK 21

Vérifier Java :

powershell
java -version


Vérifier Gradle :

powershell
cd android
.\gradlew.bat --version


Vérifier ADB :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" version

3. Ouvrir le projet Android

Depuis PowerShell :

powershell
cd C:\Users\ahmed\Pictures\gtaa\ai-hub\android


Ouvrir Android Studio directement :

powershell
studio64.exe .


Ou ouvrir manuellement le dossier android/ depuis Android Studio.

4. Construire l'application

Nettoyer les anciens fichiers de compilation :

powershell
.\gradlew.bat clean


Construire l'application Debug :

powershell
.\gradlew.bat :app:assembleDebug


Construire et installer directement :

powershell
.\gradlew.bat :app:installDebug


Construire une version Release :

powershell
.\gradlew.bat :app:assembleRelease


Attention : une version Release distribuable doit être signée correctement.

5. Installer sur un téléphone Android

Vérifier les appareils :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" devices -l


Installer l'application :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" install -r ".\app\build\outputs\apk\debug\app-debug.apk"


Mettre à jour une installation existante :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" install -r ".\app\build\outputs\apk\debug\app-debug.apk"


Lancer AI Hub :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" shell monkey -p dev.aihub.android 1


Désinstaller :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" uninstall dev.aihub.android


Attention : la désinstallation peut supprimer les données locales de l'application.

6. Utiliser l'émulateur Android

Dans Android Studio :

Ouvrir Device Manager.
Cliquer sur Create Virtual Device.
Choisir un Pixel.
Sélectionner Android API 35 avec Google Play.
Télécharger l'image système.
Démarrer l'émulateur.
Ajouter un compte Google dans les paramètres de l'émulateur.

Vérifier l'émulateur :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" devices


Résultat attendu :

text
List of devices attached
emulator-5554    device


Installer et démarrer AI Hub :

powershell
.\gradlew.bat :app:installDebug


Ne pas laisser le téléphone et l'émulateur connectés simultanément si tu souhaites éviter les ambiguïtés de destination.

7. Consulter les logs Android

Afficher les erreurs :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" logcat -d -s AndroidRuntime:E


Effacer les anciens logs :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" logcat -c


Relancer AI Hub :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" shell monkey -p dev.aihub.android 1


Afficher les erreurs récentes :

powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" logcat -d -t 1000

8. Protocole de test J1

Ouvrir AI Hub puis :

☰ → Laboratoire d'isolation → Environnement

Vérifier :

text
MULTI_PROFILE : oui

Étape 1 — Isolation
Lancer Étape 1.
Attendre « PRÊT À FERMER ».
Appuyer sur « Quitter complètement ».
Rouvrir AI Hub.
Étape 2 — Persistance
Lancer Étape 2.
Vérifier la persistance des sessions.
Contrôler le résultat.
Étape D1 — Suppression à chaud
Lancer D1.
Vérifier la suppression.
Contrôler le journal.
Étape D2 — Suppression au démarrage
Lancer D2.
Quitter complètement AI Hub.
Rouvrir l'application.
Vérifier le balayage de démarrage.
Test des comptes réels
Ajouter deux instances du même fournisseur.
Connecter deux comptes par e-mail.
Alterner entre les deux instances.
Quitter complètement AI Hub.
Rouvrir.
Vérifier que les sessions restent indépendantes.

La connexion Google dans un WebView peut être refusée par Google.

9. Diagnostic AI Hub

Dans l'application :

☰ → Copier le diagnostic

Le diagnostic doit être récupéré après les tests J1.

Ne pas publier de secrets, tokens ou données de connexion dans les rapports.

10. Vérifier les appareils Android

Lister les appareils :

powershell
adb devices -l


Redémarrer ADB :

powershell
adb kill-server
adb start-server
adb devices -l


Redémarrer la connexion :

powershell
adb reconnect

11. Workflow quotidien

Depuis PowerShell :

powershell
cd C:\Users\ahmed\Pictures\gtaa\ai-hub\android


Vérification :

powershell
.\gradlew.bat clean
.\gradlew.bat :app:assembleDebug


Installation :

powershell
.\gradlew.bat :app:installDebug


Lancement :

powershell
adb shell monkey -p dev.aihub.android 1


Diagnostic :

powershell
adb logcat -d -s AndroidRuntime:E

12. Publication et distribution

APK Debug :

powershell
.\gradlew.bat :app:assembleDebug


APK Release :

powershell
.\gradlew.bat :app:assembleRelease


Emplacement Debug :

text
app/build/outputs/apk/debug/app-debug.apk


Emplacement Release :

text
app/build/outputs/apk/release/app-release.apk


Avant toute distribution publique :

Configurer la signature Release.
Vérifier les permissions Android.
Vérifier la compatibilité des versions Android.
Tester les installations et mises à jour.
Vérifier la conservation et la suppression des données.
13. Dépannage
Problème	Action
Device unauthorized	Autoriser le débogage USB sur le téléphone
No online devices found	Vérifier adb devices
INSTALL_FAILED_UPDATE_INCOMPATIBLE	Vérifier la signature de l'APK
Gradle build failed	Examiner la première erreur Gradle
Application écran blanc	Examiner Logcat
Application se ferme	Chercher FATAL EXCEPTION
Google ne propose aucun compte	Vérifier le compte Google de l'émulateur
WebView obsolète	Mettre à jour Android System WebView
Application ne démarre pas	Vérifier MainActivity et Logcat
14. Roadmap mobile
Étape	Objectif
J1	Application native temporaire et isolation
J2	Stabilisation et validation
J3	Adaptation de l'interface React au mobile
J4	Tests complets sur téléphones
J5	Préparation de la distribution

Attention : l'interface React desktop n'est pas automatiquement adaptée aux smartphones.

Le mode mobile du navigateur ne remplace pas un véritable build Android.

15. Documentation officielle
Android Studio : https://developer.android.com/studio
Android SDK : https://developer.android.com/tools
ADB : https://developer.android.com/tools/adb
Gradle : https://docs.gradle.org/
Android Emulator : https://developer.android.com/studio/run/emulator

Fin du guide — AI Hub Android Kotlin