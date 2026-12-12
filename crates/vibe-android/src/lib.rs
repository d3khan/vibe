//! vibe-android: Rust cdylib loaded by the minimal Kotlin MainActivity (plan Section 7).
//! The ONLY non-Rust code in the tree is android/.../MainActivity.kt (~100 lines, FCM token receive)
//! — accepted exception per plan Section 1.

#[cfg(target_os = "android")]
mod imp {
    use jni::objects::JClass;
    use jni::sys::jstring;
    use jni::JNIEnv;

    /// Called from Kotlin after Slint view is ready. run the Slint event loop on Android.
    #[no_mangle]
    pub extern "system" fn Java_com_vibe_app_MainActivity_runVibe(_env: JNIEnv, _class: JClass) {
        // slint::android::init() + run MainWindow
    }

    /// Called from Kotlin when FCM delivers a token. forward to vibe-core api client
    /// (POST /users/me/fcm-token equivalent) and to the WS layer.
    #[no_mangle]
    pub extern "system" fn Java_com_vibe_app_MainActivity_onFcmToken(
        env: JNIEnv,
        _class: JClass,
        token: jstring,
    ) {
        if let Ok(t) = env.get_string(&token) {
            let _ = t.to_string();
            // send to server, register push
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn note() -> &'static str {
    "vibe-android builds only for *-linux-android targets via cargo-ndk (plan Section 10). Host stub."
}
