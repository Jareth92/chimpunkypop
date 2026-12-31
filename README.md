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

    cargo build --release
    cargo run --release

Right-click the monkey to exit.

## Development

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

## Roadmap

- [x] Native desktop overlay
- [x] Autonomous movement
- [x] Animation system
- [x] Sleep and wake
- [ ] Native context menu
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
