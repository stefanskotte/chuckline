#!/bin/sh
# chuckline installer.
#   install:   curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash
#   repair:    curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash -s -- --repair
#   uninstall: curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash -s -- --uninstall
# Works from any shell (even with a broken ~/.bashrc): it never sources your dotfiles.
set -eu
REPO="${CHUCKLINE_REPO:-stefanskotte/chuckline}"
BIN_DIR="${CHUCKLINE_BIN_DIR:-$HOME/.local/bin}"
BIN="$BIN_DIR/chuckline"
MODE=install
for a in "$@"; do
  case $a in
    --repair) MODE=repair ;;
    --uninstall) MODE=uninstall ;;
    --from-source) FROM_SOURCE=1 ;;
    *) echo "unknown option $a" >&2; exit 2 ;;
  esac
done
say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }

if [ "$MODE" != install ] && [ -x "$BIN" ]; then
  exec "$BIN" "$MODE"
fi

mkdir -p "$BIN_DIR"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  Linux-x86_64) target=x86_64-unknown-linux-musl ;;
  Linux-aarch64) target=aarch64-unknown-linux-musl ;;
  *) target=unknown ;;
esac

got=0
if [ -z "${FROM_SOURCE-}" ] && [ "$target" != unknown ]; then
  url="https://github.com/$REPO/releases/latest/download/chuckline-$target.tar.gz"
  say "downloading $url"
  if curl -fsSL "$url" -o "$tmp/c.tgz" 2>/dev/null && tar -xzf "$tmp/c.tgz" -C "$tmp"; then
    got=1
  else
    say "no prebuilt binary available, building from source"
  fi
fi

if [ $got = 0 ]; then
  if [ -f "./Cargo.toml" ] && grep -q 'name = "chuckline"' ./Cargo.toml; then
    src=$(pwd)
  else
    command -v git >/dev/null || { echo "git is required to build from source" >&2; exit 1; }
    git clone --depth 1 "https://github.com/$REPO.git" "$tmp/src" >/dev/null 2>&1
    src="$tmp/src"
  fi
  CARGO=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")
  if [ ! -x "$CARGO" ]; then
    echo "Rust is needed to build chuckline: https://rustup.rs (or: brew install rust)" >&2
    exit 1
  fi
  say "building (release)…"
  (cd "$src" && "$CARGO" build --release --quiet)
  cp "$src/target/release/chuckline" "$tmp/chuckline"
fi

# Replace atomically so a running prompt never sees a half-written binary.
cp "$tmp/chuckline" "$BIN.new" && chmod 755 "$BIN.new" && mv -f "$BIN.new" "$BIN"
xattr -d com.apple.quarantine "$BIN" 2>/dev/null || true
say "installed $BIN"
"$BIN" "$MODE"
