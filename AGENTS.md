# Agent instructions

Ophanim is a Windows 11 app, in Rust and egui, that draws at real size on a projected wall or
floor, with a Wii Remote or the mouse. Read [`PLAN.md`](PLAN.md) (scope, decisions, milestones)
and [`docs/status.md`](docs/status.md) (what works, what's next) before you edit. It takes its stack and rules
from [Seraphim](https://github.com/Arty2/seraphim).

## Boundaries

- `ophanim-core`: pure Rust, no system calls but files, builds on any OS. Everything that can be decided without a
  window goes here, with tests.
- `ophanim-win`: every Windows call and all `unsafe`, behind safe functions.
- `ophanim-app`: the UI. Never waits on a file, dialog or device.
- Lengths are millimetres in the real world everywhere; pixels only in `core/view.rs` and the canvas.
- Mouse and remote both drive `core/board.rs` through `Pointer`; tools never learn which it was.
- Network traffic is only the updater's (`ophanim-win/src/http.rs`, by Windows' own WinHTTP) and that of screens joined to
  Seraphim (`win/link.rs`, by Windows' own Schannel; what's said is in `core/link.rs`, after Seraphim's
  `docs/devices-protocol.md`; it runs on Linux against `cargo run -p seraphim-remote --example demo`). No HTTP/TLS crates
  (`deny.toml`), no telemetry. An update is installed only with a valid attestation (`core/update/`).
- Files from others (pictures, drawings, the session) are read off the UI thread, with limits; pictures only ever in the helper
  process (`app/helper.rs`), as decoding one can crash, hang or eat all memory.
- Debug's report holds nothing personal: no names, paths or serial numbers.

## Work

- User files: write through a temporary file and a rename, with a `schema_version`; never overwrite one that couldn't be read.
- Expected failures return `Result`; no `unwrap`/`expect` on fallible paths outside tests and build scripts.
- What users read goes in `assets/i18n/en/ophanim.ftl`, in plain words. Short sentences: tips and messages say it in one or two. Colors and sizes come from `theme.rs`, boxes from `dialog.rs`: an × at the top right closes each, so none has a Close button; the main button first at the right, Cancel last.
- Large features for later are proposals in `docs/proposals/`.
- New UI is sketched in `design/mockups/` and agreed before it's built. Never delete a mockup; once it's built, don't read it: the
  app and the proposals say how things are.
- Icons are always IBM Carbon, from `assets/icons/carbon/`; never draw our own; `build.rs` turns or joins
  them where Carbon lacks one. Never `folder--open`.
- Rust follows Microsoft's [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) (a copy may be in
  `~/rust-guidelines.txt`), and reviews check against them. Weigh most: errors as `Result`, never panics; interfaces that can
  grow; no needless copies or allocations where it runs every frame; the usual Rust ways. This file wins where they differ.
- Skills for Rust are in `.claude/skills/` (from `actionbook/rust-skills`, pinned in `skills-lock.json`): style, errors,
  threads, speed, anti-patterns, `unsafe`, and crates and the web in case there's a WebAssembly version one day. This file
  wins there too: no async, and no new crates because one says so.
- Lint overrides are `#[expect(lint, reason = "…")]`. Named constants say why this value.
- Put every question and suggestion to the person in the question tool, never only in a reply.
- `CHANGELOG.md` starts each release's notes and is written for users, under `### New` and `### Fixed`: plain text and
  `code` only, related changes on one line, at most 15 lines a release.
- Scripts and screenshots made to check something stay outside the repository; the README's pictures are in
  `docs/screenshots/`, retaken as its `README.md` says.
- `README.md` is in plain English, in the manner of Wikipedia: short neutral sentences, no praise, and only what works.

## Builds and releases

- GitHub makes the Windows builds, never a development session, and only when a person asks: never mark a pull request
  ready for review (or open one as ready), add the `build` label, start Run workflow or push a tag on your own.
  `CONTRIBUTING.md` says which gives what.
- Every new build bumps the patch version first (0.1.0 → 0.1.1). Change `version` in the root `Cargo.toml` and its
  workspace dependency line, run `cargo update -w`, and rename the top `CHANGELOG.md` heading (`## v0.1.1 · unreleased`).
  A release gives that heading its date.
- A tag with a suffix (`v0.1.0-beta`) is a pre-release, for testing. Its branch needs all of `main`.
- Pull requests open as drafts, with the template filled in, in plain words. CI checks and builds the same files once
  (`scripts/ci-plan.sh`). Watch one only when asked.
- Actions are pinned to commits.


## Verify

```
bash scripts/gates.sh
typos
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings
cargo deny check advisories bans licenses
```

After changing `.github/workflows/` or `scripts/`: `SHELLCHECK_OPTS=--severity=warning actionlint`, `shellcheck --severity=warning scripts/*.sh` and
`bash scripts/ci-plan.test.sh`. `typos`, `actionlint` and `shellcheck` install with pip (`typos`, `actionlint-py`, `shellcheck-py`).

The app also runs on Linux, for development: `cargo run`, under `Xvfb` with Mesa's software Vulkan if there's no
screen. Never call something tested on Windows when it only ran on Linux. Update `docs/status.md` in the same change.
