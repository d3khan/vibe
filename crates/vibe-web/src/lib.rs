//! vibe-web: Leptos/Yew WASM build sharing vibe-core (plan Section 7).
//! On wasm32 this mounts the Leptos app; on host targets it is a stub so the
//! workspace `cargo check` does not pull the wasm stack.

#[cfg(target_arch = "wasm32")]
mod app {
    use leptos::prelude::*;

    #[component]
    pub fn App() -> impl IntoView {
        // routing — /login, /chats, /feed, /stories, /live, /settings
        // feed uses native <video> element for playback (plan Section 3 WASM row)
        // iOS gating — if IOS_WEB_ACCESS == ComingSoon and platform looks iOS/iPad,
        //           render ComingSoon page (server middleware also enforces via UA + client hints)
        view! { <div>"Vibe web "</div> }
    }

    pub fn mount() {
        leptos::mount::mount_to_body(App);
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    app::mount();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn note() -> &'static str {
    "vibe-web is a wasm32-only crate — build with `trunk build` / `cargo leptos build` (plan Section 10). Leptos views."
}
