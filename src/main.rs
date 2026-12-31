mod animation;
mod behavior;
mod sprite;
mod window;

fn main() -> windows::core::Result<()> {
    println!("ChimpunkyPop v0.1.0");
    println!("[INFO] Spawning monkey...");

    window::run()
}
