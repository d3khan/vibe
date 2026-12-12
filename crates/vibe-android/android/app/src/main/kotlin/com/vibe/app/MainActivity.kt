// Vibe Android shim — the single accepted non-Rust file (plan Section 1).
// ~100 lines: load the Rust cdylib (libvibe_android.so via cargo-ndk), request permissions,
// receive the FCM token, forward it to Rust. Everything else lives in Rust/Slint.
// pin com.google.firebase:firebase-messaging version in build.gradle.kts
package com.vibe.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import com.google.firebase.messaging.FirebaseMessaging

class MainActivity : ComponentActivity() {

    companion object {
        init {
            // System.loadLibrary("vibe_android")
        }
    }

    external fun runVibe()
    external fun onFcmToken(token: String)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // request POST_NOTIFICATIONS (API 33+), CAMERA, RECORD_AUDIO at runtime
        FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
            if (task.isSuccessful) onFcmToken(task.result)
        }
        runVibe() // starts the Slint UI from Rust
    }
}

// FirebaseMessagingService subclass to receive messages in background -> onFcmToken-style callback into Rust
