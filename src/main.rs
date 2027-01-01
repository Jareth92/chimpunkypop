#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

mod animation;
mod behavior;
mod memory;
mod menu;
mod placement;
mod profile_dialog;
mod sprite;
mod window;

fn main() -> windows::core::Result<()> {
    #[cfg(debug_assertions)]
    println!(
        "ChimpunkyPop v{}\n[INFO] Spawning monkey...",
        env!("CARGO_PKG_VERSION")
    );

    let result = window::run();
    #[cfg(not(debug_assertions))]
    if let Err(error) = &result {
        window::show_error(error);
    }
    result
}
