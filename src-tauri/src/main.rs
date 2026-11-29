// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    prefer_x11_on_wayland();
    semaphore_lib::run()
}

/// Wayland compositors (GNOME/Mutter in particular) ignore "always on top" and
/// app-chosen window positions, which the floating widget depends on. Run
/// through XWayland instead, unless the user opted out with
/// `SEMAPHORE_WAYLAND=1` or already picked a GDK backend.
fn prefer_x11_on_wayland() {
    #[cfg(target_os = "linux")]
    {
        let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
        let opted_out = std::env::var("SEMAPHORE_WAYLAND").is_ok_and(|v| v == "1");
        let has_x11 = std::env::var_os("DISPLAY").is_some();
        if on_wayland && has_x11 && !opted_out && std::env::var_os("GDK_BACKEND").is_none() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }
}
