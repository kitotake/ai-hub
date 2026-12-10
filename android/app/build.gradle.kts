plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.aihub.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.aihub.android"
        minSdk = 26
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0-j1"
    }

    // Clé de DEBUG publique et fixe (mot de passe "android", comme le debug.keystore standard
    // d'Android). Elle n'a aucune valeur secrète : elle sert uniquement à ce que chaque APK de test
    // porte la même signature, donc se mette à jour sans désinstaller (et sans perdre les sessions).
    // Les builds de release devront utiliser une clé fournie par des secrets CI.
    signingConfigs {
        getByName("debug") {
            storeFile = file("aihub-debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
    }

    buildTypes {
        getByName("debug") {
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.13.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
