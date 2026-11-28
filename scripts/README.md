# Dev scripts

Tooling used to test chuckline and to make the README screenshots.

## Screenshots

Needs Google Chrome, ImageMagick (`magick`), a Nerd Font, and `pyte` in a venv:

```sh
python3 -m venv /tmp/cl-venv && /tmp/cl-venv/bin/pip install pyte
```

`screenshot.py` runs a program in a pseudo-terminal, emulates the screen with pyte, renders it
as HTML in a window frame, and captures it with headless Chrome. It takes one JSON
argument: `argv`, `cwd`, `env`, `keys` (keystrokes to send), `out`, `title`, `cols` and `rows`.
Run it with a throwaway `HOME` in `env` so your real config isn't used. Chrome always gets
your real `HOME` and a mock keychain, so no macOS keychain dialog appears.

`gallery.sh` prints the prompt-style gallery (`docs/screenshots/prompts.png`).
The README images are captured at 2x and scaled to 50%.

## Interactive bash test

`pty_test.py HOME BASH cmd...` starts a login bash with the given `HOME`, types the
commands, and prints the transcript with escape codes stripped. It checks the real
hook behaviour: exit codes, pipe status, timing, jobs and self-heal.

## Linux

Mount the scripts directory at `/t` (both scripts read `/t/pty_test.py`):

```sh
docker run --rm -v "$PWD":/repo:ro -v "$PWD/scripts":/t rust:1 bash /t/linux-test-debian.sh
docker run --rm -v "$PWD/scripts":/t ubuntu:24.04 bash /t/linux-test-ubuntu.sh
```

The Debian script installs from source as a normal user, runs the bash test, and builds a
static musl binary to `/t/chuckline-musl`. The Ubuntu script installs that binary on a stock
system without Rust. Run the Debian script first.

## Releases

`release.sh X.Y.Z` bumps `Cargo.toml`, tests, commits and pushes. `.github/workflows/release.yml`
does the rest. The signing key's backup lives at `~/.minisign/chuckline.key` on the maintainer's
machine. If it's lost, existing installs can't verify new releases; they would need a manual
reinstall with a new `keys/release.pub`.

## macOS signing and notarization

`ci-macos-sign.sh` runs in the release workflow on both macOS build jobs. It signs with
Developer ID and hardened runtime in a temporary keychain, then notarizes with an App Store
Connect Team API key and requires the JSON status `Accepted`. The five secrets use the same names
as WeLabel (`APPLE_APP_P12_BASE64`, `APPLE_P12_PASSWORD`, `APPLE_NOTARY_KEY_P8_BASE64`,
`APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID`). They are set once with
`setup-notarization.sh <DeveloperIDApplication.p12> <AuthKey_XXXX.p8>`. The script restores the
caller's keychain search list on exit, so running it on a dev Mac doesn't disturb other projects
that sign from the login keychain.

A bare binary can't carry a stapled ticket, so Gatekeeper looks the ticket up online on first
launch. A fresh ticket can take a few minutes to become visible after `Accepted`. With no secrets set,
the release still ships, the macOS binaries are unsigned, and both the build log and the release
notes say so. With only some secrets set, the build fails.
