# ChimpunkyPop

> Your code. Your monkey. Your adventure.

A lightweight native desktop pet built with Rust and Win32.

## Features

- Transparent desktop overlay.
- Original pixel-art monkey.
- Mouse dragging.
- Autonomous walking.
- Animated legs and tail.
- Automatic sleep and wake.
- Native right-click menu for naps, walking and exit.
- No Electron or WebView.
- Offline by design.

## Historical benchmark

| Metric | Result |
|---|---:|
| Average RAM | 9.90 MiB |
| Peak RAM | 9.92 MiB |
| Average CPU | 0.021% |
| Executable | 137 KiB |

Preliminary measurements from an earlier prototype.

## Build and run

On Windows, run these commands in PowerShell from the repository root.

    cargo build --release --locked
    Start-Process .\target\release\chimpunkypop.exe

The release executable opens without a console. Use `cargo run` for debug logs.

## Controls

Drag the monkey with the left mouse button. Right-click it to open the menu.
Click outside the menu to dismiss it.

| Menu item | What happens |
|---|---|
| Dormir / Despertar | Start or end a manual nap. Moving the mouse or dragging the monkey won't end the nap. |
| Pausar caminata / Reanudar caminata | Toggle autonomous walking. The monkey stays draggable and remembers the setting through naps. |
| Salir | Close ChimpunkyPop. |

The monkey also sleeps after 15 seconds of inactivity. Input wakes it from
automatic sleep. After waking or resuming, it rests for about four seconds
before walking again. Menu settings last until the app closes.

## Development

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

## Roadmap

- [x] Native desktop overlay
- [x] Autonomous movement
- [x] Animation system
- [x] Sleep and wake
- [x] Native context menu
- [ ] Persistent statistics
- [ ] Git integration
- [ ] Bananas and XP
- [ ] Evolution system
- [ ] Custom skins

## Philosophy

Native first. Lightweight by design.
Offline first. Privacy by default.

## Status

Early development.
