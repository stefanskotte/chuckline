#!/usr/bin/env bash
# Sign and publish a chuckline release. Run on YOUR machine; the private key
# never leaves it.
#
# One-time setup (pick a strong password; back the key up somewhere safe):
#   brew install minisign
#   minisign -G -p keys/release.pub -s ~/.minisign/chuckline.key
#   git add keys/release.pub && git commit -m "Add release signing key" && git push
#
# Each release:
#   1. bump version in Cargo.toml, commit, then: git tag vX.Y.Z && git push --tags
#   2. wait for the "release" workflow to create the draft release
#   3. scripts/sign-release.sh vX.Y.Z
set -euo pipefail
TAG=${1:?usage: scripts/sign-release.sh vX.Y.Z}
REPO=${CHUCKLINE_REPO:-stefanskotte/chuckline}
KEY=${CHUCKLINE_SIGNING_KEY:-$HOME/.minisign/chuckline.key}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
PUB="$ROOT/keys/release.pub"

command -v minisign >/dev/null || { echo "install minisign: brew install minisign" >&2; exit 1; }
command -v gh >/dev/null || { echo "install the GitHub CLI: brew install gh" >&2; exit 1; }
if grep -q 'NO RELEASE KEY' "$PUB"; then
  echo "No signing key yet. Run: minisign -G -p keys/release.pub -s $KEY  (then commit keys/release.pub)" >&2
  exit 1
fi
# The binaries must have been built with this exact public key, or they could
# not verify their own future updates.
if [[ "$(git -C "$ROOT" show "$TAG:keys/release.pub" 2>/dev/null)" != "$(cat "$PUB")" ]]; then
  echo "keys/release.pub at $TAG differs from your working copy; refusing." >&2
  exit 1
fi

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
echo "==> downloading draft assets of $TAG"
gh release download "$TAG" -R "$REPO" -D "$tmp" -p 'chuckline-*.tar.gz'
cd "$tmp"
ls chuckline-*.tar.gz >/dev/null

# Sanity-check the build for this machine before vouching for the release.
host=$(uname -m | sed 's/arm64/aarch64/')-apple-darwin
[[ $(uname -s) == Linux ]] && host=$(uname -m)-unknown-linux-musl
if [[ -f chuckline-$host.tar.gz ]]; then
  mkdir host && tar -xzf "chuckline-$host.tar.gz" -C host
  v=$(./host/chuckline version | awk '{print $2}')
  [[ "v$v" == "$TAG" ]] || { echo "binary reports $v, expected $TAG; refusing." >&2; exit 1; }
  echo "==> $host binary runs and reports $v"
  rm -rf host
fi

shasum -a 256 chuckline-*.tar.gz > SHA256SUMS
cat SHA256SUMS
echo "==> signing (you'll be asked for the key password)"
minisign -S -s "$KEY" -m SHA256SUMS -t "chuckline $TAG"
minisign -V -p "$PUB" -m SHA256SUMS >/dev/null
echo "==> signature verifies against keys/release.pub"

gh release upload "$TAG" SHA256SUMS SHA256SUMS.minisig -R "$REPO" --clobber
gh release edit "$TAG" -R "$REPO" --draft=false --latest
echo "==> published $TAG. Users get it via \`chuckline update\`."
