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

dl() { curl -fsSL --proto '=https' --tlsv1.2 "$@"; }

# Download a release binary only if it matches the SIGNED checksum list.
# Returns non-zero (and we fall back to building from source) if anything is off.
fetch_release() {
  base="https://github.com/$REPO/releases/latest/download"
  name="chuckline-$target.tar.gz"
  dl "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" 2>/dev/null || { say "no signed release published yet"; return 1; }
  dl "$base/SHA256SUMS.minisig" -o "$tmp/SHA256SUMS.minisig" 2>/dev/null || { say "release is not signed; not using it"; return 1; }
  dl "$base/$name" -o "$tmp/$name" 2>/dev/null || { say "no prebuilt binary for $target"; return 1; }
  if command -v minisign >/dev/null 2>&1; then
    dl "https://raw.githubusercontent.com/$REPO/main/keys/release.pub" -o "$tmp/release.pub"
    out=$(minisign -V -p "$tmp/release.pub" -m "$tmp/SHA256SUMS" -x "$tmp/SHA256SUMS.minisig" 2>&1) \
      || { echo "SIGNATURE CHECK FAILED; refusing to install" >&2; exit 1; }
    case $out in *"Trusted comment: chuckline v"*) ;; *) echo "unexpected signed comment; refusing" >&2; exit 1 ;; esac
    say "signature ok"
  else
    say "tip: brew install minisign to also verify the release signature"
  fi
  want=$(awk -v f="$name" '$2 == f || $2 == "*"f {print $1}' "$tmp/SHA256SUMS")
  got_sum=$( (shasum -a 256 "$tmp/$name" 2>/dev/null || sha256sum "$tmp/$name") | cut -d' ' -f1)
  if [ -z "$want" ] || [ "$want" != "$got_sum" ]; then
    echo "CHECKSUM MISMATCH for $name; refusing to install" >&2
    exit 1
  fi
  say "checksum ok"
  tar -xzf "$tmp/$name" -C "$tmp" chuckline
}

got=0
if [ -z "${FROM_SOURCE-}" ] && [ "$target" != unknown ]; then
  if fetch_release; then got=1; else say "building from source instead"; fi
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
