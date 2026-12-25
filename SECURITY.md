# Security

## Reporting a problem

Please don't open a public issue for a security problem. Report it privately through
GitHub instead: the repository's **Security** tab → **Report a vulnerability**. Say what
you found, which version (in the window's title bar), and how to reproduce it.

## What counts

Ophanim runs on your own computer with your own rights. A security problem is anything that
breaks one of these:

- **Network.** Ophanim makes no network requests and listens for none.
- **Files.** Ophanim reads the drawings you open and writes the ones you save. A drawing that
  runs code, or makes Ophanim write to any other file, is a security problem.
- **Downloads.** GitHub shows the SHA-256 of each release's zip, and builds carry a signed
  provenance attestation (`gh attestation verify <file>.zip --repo Arty2/ophanim`).

## Supported versions

Only the latest release gets fixes.
