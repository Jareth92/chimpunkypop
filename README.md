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
- Native right-click menu with a local profile, feeding, naps and walking controls.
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
If you lose sight of the monkey, launch the same executable again. The running
pet returns to the center of the monitor under the pointer. Its session count
and saved preferences stay the same.

## Controls

Drag the monkey with the left mouse button. Right-click it to open the menu.
Click outside the menu to dismiss it.

| Menu item | What happens |
|---|---|
| Mi ficha… | View the current stats and edit the name and personality label. Each field accepts 1–24 characters. Choose Guardar to save or Cancelar to discard edits. The monkey returns to its spot when you close the editor. |
| Darle un plátano | Feed the awake monkey. Each banana adds 1 XP. Every 10 XP increases its level by one. |
| Dormir / Despertar | Start or end a manual nap. Moving the mouse or dragging the monkey won't end the nap. |
| Pausar caminata / Reanudar caminata | Toggle autonomous walking. The monkey stays draggable and remembers the setting through naps. |
| Salir | Close ChimpunkyPop. |

The monkey also sleeps after 15 seconds of inactivity. Input wakes it from
automatic sleep. After waking or resuming, it rests for about four seconds
before walking again. A manual nap and the walking preference survive restarts.
Automatic sleep responds to current desktop activity.

## Local profile

The first launch creates `%LOCALAPPDATA%\ChimpunkyPop\profile.txt` in UTF-8.
The profile is shared by builds running under the same Windows account. Only
one instance can write to it at a time. The app saves at launch, after changes,
every minute and on normal exit. An abrupt shutdown may lose time since the last save.

- Age starts when the profile is created. Time together counts the time the app
  is open, including naps. Each launch starts a new session.
- The profile shows a snapshot of the stats when opened. The personality is
  a customizable label. Feeding sets the mood to Contento for five minutes,
  and sleep takes precedence. Otherwise the mood is Tranquilo.
- XP and level are derived from the banana count. No account, Git access or
  network connection is needed to play.

At startup, ChimpunkyPop saves the last valid `profile.txt` as `profile.bak`.
If `profile.txt` is missing, it restores the backup, counts one new session
and saves a new `profile.txt` without changing the backup. Changes made after
that backup are lost. A new pet is created only when both files are missing.

If the file being loaded is unreadable, invalid or from an unsupported version,
startup stops and preserves both files. To recover manually, close the app,
make separate copies of the available files, then copy a known good backup
to `profile.txt` and relaunch.

## Development

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

To check visibility, drag the monkey to a recognizable spot. Open Mi ficha and
try Guardar, Cancelar and the title-bar close button separately. The monkey
should remain visible there and rest briefly before walking. Launch the app a
second time to check that it recenters without starting a second session.

For a manual restart check, rename the monkey, feed it once and pause walking.
Choose Salir and relaunch. Verify that the name, XP and walking preference
survive, and that the session count increases by one.

## Roadmap

- [x] Native desktop overlay
- [x] Autonomous movement
- [x] Animation system
- [x] Sleep and wake
- [x] Native context menu
- [x] Persistent statistics
- [ ] Git integration
- [x] Bananas and XP
- [ ] Evolution system
- [ ] Custom skins

## Philosophy

Native first. Lightweight by design.
Offline first. Privacy by default.

## Status

Early development.
