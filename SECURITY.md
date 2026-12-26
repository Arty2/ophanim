# Security

## Reporting a problem

Please don't open a public issue for a security problem. Report it privately through
GitHub instead: the repository's **Security** tab → **Report a vulnerability**. Say what
you found, which version (beside the name, at the top left of the window), and how to reproduce it.

## What counts

Ophanim runs on your own computer with your own rights. A security problem is anything that
breaks one of these:

- **Network.** Ophanim asks GitHub for the list of releases once at each start (this can be turned
  off in Settings), and downloads one when you ask for it. Screens that you connect to Seraphim talk to the
  address you typed, which has to be this PC or in a private network. Ophanim makes no other request, sends
  nothing about you, and listens for nothing.
- **Seraphim.** Windows encrypts the connection (TLS 1.2). Seraphim makes its own certificate, so Ophanim shows its
  fingerprint to compare before it sends the PIN to another PC, and refuses any other certificate later. What lets a
  screen in again is kept in `%LOCALAPPDATA%\Ophanim\seraphim.json`, locked by Windows for your user, and never in a
  drawing.
- **Updates.** A download is installed only if its SHA-256 has a signed proof that this
  repository's release workflow built it from the tag it claims. Anything else that gets
  installed is a security problem.
- **Files.** Ophanim reads the drawings and pictures you open or drop, and writes the drawings you save.
  It keeps its own files in `%LOCALAPPDATA%\Ophanim`: settings, what's on the canvas, and crash
  reports, which stay on your computer. Objects of your own are read from `objects` there, and from `assets\objects`
  beside the exe. Recordings of the remote are written to `recordings`, and only when you ask. Pictures and videos are read by a separate process with limited memory, pictures also with limited time. A drawing names the files of its videos, and Ophanim opens them if they are videos on this computer (`.mp4`, `.m4v`, `.mov`), never on another one. Apart from that, a drawing or picture that runs code, reads another file, reaches the
  network, or makes Ophanim write anywhere else is a security problem.
- **Microphone.** Ophanim listens only after you click the microphone in the Command Palette, until a phrase is heard or
  8 seconds have passed. The sound goes to Windows' own recognizer on your computer, and Ophanim neither keeps nor
  sends it.
- **Wii Remote.** Ophanim talks to a remote that Windows lists by its maker's numbers, and pairs one only
  when you ask for it in its panel. It understands only the remote's buttons, motion, camera, battery and Nunchuk.
  Messages that make it crash, or press keys or type anywhere, are a security problem.
- **Downloads.** GitHub shows the SHA-256 of each release's zip, and builds carry a signed
  provenance attestation (`gh attestation verify <file>.zip --repo Arty2/ophanim`).

## Supported versions

Only the latest release gets fixes.
