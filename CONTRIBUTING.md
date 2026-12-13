# Contributing to Nimbo

Thanks for wanting to help! Nimbo is a small native Windows app written in Rust (Win32 + Direct2D).

## Building and testing

Requirements: [Rust](https://rustup.rs) 1.85 or newer on Windows 10/11 (x64).

```powershell
cargo test
cargo build --release
```

To run your local build in a portable folder:

```powershell
powershell -File install.ps1
```

## Code notes

- Module names under `src/island/` and code comments are in Turkish; everything user-facing is translated in `src/i18n.rs`.
- Keep Nimbo lightweight: avoid adding heavy dependencies, background polling loops, or anything that requires admin rights in the main exe.
- Battery readers live in `src/battery_*.rs` and must only send read-only battery queries (never write settings to a device).

## Opening a pull request

1. Keep changes focused on one fix or feature.
2. Run `cargo test` and `cargo clippy --all-targets` before submitting.
3. Describe what changed and how you tested it (including your Windows version).
