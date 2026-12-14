// Vibe Android shim — the single accepted non-Rust file (plan Section 1).
// load the Rust cdylib (libvibe_android.so), request permissions,
// receive the FCM token, forward it to Rust. Everything else lives in Rust/Slint.
// pin com.google.firebase:firebase-messaging version in build.gradle.kts
package com.vibe.app

import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import com.google.firebase.messaging.FirebaseMessaging

class MainActivity : ComponentActivity() {

    companion object {
        init {
            System.loadLibrary("vibe_android")
        }
    }

    external fun runVibe()
    external fun onFcmToken(token: String)

    private val requiredPerms = listOf(
        Manifest.permission.INTERNET,
        Manifest.permission.CAMERA,
        Manifest.permission.RECORD_AUDIO,
        Manifest.permission.POST_NOTIFICATIONS
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        // runtime permissions (INTERNET is normal, others are dangerous on API 23+)
        val missing = requiredPerms.filter {
            ContextCompat.checkSelfPermission(this, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isNotEmpty()) {
            ActivityCompat.requestPermissions(this, missing.toTypedArray(), 1)
        }

        // FCM token (no-op if google-services.json not present in this debug build)
        try {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (task.isSuccessful && task.result != null) {
                    onFcmToken(task.result)
                }
            }
        } catch (_: Exception) {
            // Firebase not configured; push notifications disabled for this build
        }

        runVibe() // starts the Slint UI from Rust
    }
}
