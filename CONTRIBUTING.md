# Contributing to Ophanim

Bug reports, tests on real projections and pull requests are all welcome.

## Reporting a bug

Open an issue with the **Bug** form. A security problem is not a bug report: see
[SECURITY.md](SECURITY.md).

## Testing on Windows

Most changes are written on Linux, so a run on a Windows 11 PC with a projector is one of the
most useful contributions there is. [docs/status.md](docs/status.md) says what hasn't been
tried yet.

## Pull requests

- Read [AGENTS.md](AGENTS.md) first. It holds the project's rules, for people and coding
  agents alike.
- Open the pull request as a **draft**, and mark it ready for review when you want it merged.
  Every push runs the checks: the project's rules (`scripts/gates.sh`), spelling, format, lints,
  tests and the dependency audit. Marking it ready builds `ophanim.exe` once.
- Fill in the template in plain words, and say whether it ran on Windows or only on Linux.
- A change users will notice goes in `CHANGELOG.md`, and in the README when it changes how
  Ophanim is used.

## Builds and releases

GitHub Actions makes every build ([the workflow](.github/workflows/ci.yml) says when):

| To get | Do this |
| --- | --- |
| A test build | Mark the pull request ready for review, or give it the `build` label. The build is under **Artifacts** on the run's page |
| A test build of any branch | Actions → CI → **Run workflow** |
| A beta | **Run workflow** with a release tag like `v0.1.0-beta`, or push that tag. The branch needs all of `main` |
| A release | The same, with a tag like `v0.1.0` |
| A draft of a release | **Run workflow** with a release tag and **Draft**. Publish it on the Releases page |

The tag must match the version in `Cargo.toml`. A release's notes come from that version's
section of `CHANGELOG.md`.

## Build it yourself

1. Install [Rust](https://rustup.rs). On Windows, also install the Visual Studio 2022 Build
   Tools with the C++ workload.
2. Get the code and run it:

   ```
   git clone https://github.com/Arty2/ophanim
   cd ophanim
   cargo run
   ```

3. Run the tests with `cargo test --workspace`.
