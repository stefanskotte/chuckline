#!/usr/bin/env bash
# Cut a release: bump the version, commit, push. CI does the rest
# (.github/workflows/release.yml: test, build, sign, publish).
#   scripts/release.sh 0.2.0
set -euo pipefail
V=${1:?usage: scripts/release.sh X.Y.Z}
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version must look like 1.2.3" >&2; exit 1; }
cd "$(dirname "$0")/.."
[[ -z $(git status --porcelain) ]] || { echo "commit or stash your changes first" >&2; exit 1; }
git fetch -q --tags
git rev-parse -q --verify "refs/tags/v$V" >/dev/null && { echo "v$V already exists" >&2; exit 1; }
perl -0pi -e 's/^version = "[^"]*"/version = "'"$V"'"/m' Cargo.toml
cargo build --release -q   # refreshes Cargo.lock
cargo test --release -q
git commit -qam "Release v$V"
git push -q
echo "Pushed v$V. Follow the release at: https://github.com/stefanskotte/chuckline/actions"
