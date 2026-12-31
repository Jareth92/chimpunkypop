# ChimpunkyPop Constitution

## Core Principles

### I. Native First
Use Rust and native Win32 APIs.
No Electron, WebView or browser runtime.

### II. Lightweight by Design
Target idle memory usage below 50 MiB.
Target idle CPU usage below 1%.
Prefer event-driven execution over busy polling.
Measure performance before claiming compliance.

### III. Privacy and Offline First
No telemetry, analytics or external connections
during normal execution.
No cloud services or mandatory accounts.

### IV. Non-Intrusive Desktop Integration
Never steal keyboard focus.
Respect desktop boundaries and window managers.
Provide a reliable exit mechanism.

### V. Testable Architecture
Separate behavior, animation and platform logic.
Use deterministic unit tests for state transitions.
All changes must pass formatting and lint checks.

### VI. Security and Safety
Run without administrator privileges.
Minimize unsafe Rust and document safety invariants.
Do not capture keystrokes or sensitive user data.

### VII. Original Identity
Use original or appropriately licensed assets.
Keep the project playful and customizable.

## Quality Gates

- cargo fmt --check
- cargo clippy --all-targets -- -D warnings
- cargo test
- cargo build --release
- Manual desktop integration tests
- Runtime CPU and memory measurements

## Governance

Changes must comply with these principles.
Exceptions require documented justification.

Version: 1.0.0
Ratified: 2026-12-31
Last Amended: 2026-12-31
