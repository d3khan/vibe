// Minimal Gradle wrapper around the cargo-ndk-produced libvibe_android.so (plan Section 10).
// signing config (keystore) for Play Console — NEVER commit the keystore (see .gitignore)
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    // id("com.google.gms.google-services") + google-services.json (Firebase/FCM)
}

android {
    namespace = "com.vibe.app" // confirm package id (plan open question #1)
    compileSdk = 35

    defaultConfig {
        applicationId = "com.vibe.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64", "x86") }
    }

    sourceSets["main"].jniLibs.srcDir("../../../../target/aarch64-linux-android/release")

    // signingConfigs { release { storeFile, storePassword, keyAlias, keyPassword from env } }
    buildTypes { release { isMinifyEnabled = true } }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-ktx:1.9.3")
    // pinned version per plan risk register: com.google.firebase:firebase-messaging:24.x
}
