# Agent instructions

Ophanim is a Windows 11 app, in Rust and egui, that draws at real size on a projected wall or
floor, with a Wii Remote or the mouse. Read [`PLAN.md`](PLAN.md) (scope, decisions, milestones)
and [`docs/status.md`](docs/status.md) (what works, what's next) before you edit. It takes its stack and rules
from [Seraphim](https://github.com/Arty2/seraphim).

## Boundaries

- `ophanim-core`: pure Rust, no system calls but files, builds on any OS. Everything that can be decided without a
  window goes here, with tests.
- `ophanim-win` (not there yet): every Windows call and all `unsafe`, behind safe functions.
- `ophanim-app`: the UI. Never waits on a file, dialog or device.
- Lengths are millimetres in the real world everywhere; pixels only in `core/view.rs` and the canvas.
- Mouse and remote both drive `core/board.rs` through `Pointer`; tools never learn which it was.
- No network requests, no telemetry.

## Work

- User files: write through a temporary file and a rename, with a `schema_version`; never overwrite one that couldn't be read.
- Expected failures return `Result`; no `unwrap`/`expect` on fallible paths outside tests and build scripts.
- What users read goes in `assets/i18n/en/ophanim.ftl`, in plain words. Colors and sizes come from `theme.rs`.
- New UI is sketched in `design/mockups/` and agreed before it's built.
- Icons are IBM Carbon, from `assets/icons/carbon/`; the few of our own are in `assets/icons/ophanim/`. Never `folder--open`.
- Lint overrides are `#[expect(lint, reason = "…")]`. Named constants say why this value.
- Windows builds are made when a person asks: Actions → CI → Run workflow.
- Scripts and screenshots made to check something stay outside the repository.

## Verify

```
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings
cargo deny check advisories bans licenses
```

The app also runs on Linux, for development: `cargo run`, under `Xvfb` with Mesa's software Vulkan if there's no
screen. Never call something tested on Windows when it only ran on Linux. Update `docs/status.md` in the same change.
