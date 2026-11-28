#!/bin/bash
# Codesign (Developer ID, hardened runtime) and notarize a macOS binary in CI.
#   scripts/ci-macos-sign.sh path/to/chuckline
#
# Secrets (all five, or none). Same names as the other projects (e.g. WeLabel):
#   APPLE_APP_P12_BASE64      base64 of the "Developer ID Application" identity (.p12)
#   APPLE_P12_PASSWORD password of that .p12
#   APPLE_NOTARY_KEY_P8_BASE64  base64 of the App Store Connect Team API key (.p8)
#   APPLE_NOTARY_KEY_ID          its key id
#   APPLE_NOTARY_ISSUER_ID       its issuer id
# With none set the binary stays unsigned and a warning is printed; with only
# some set the build fails, so a half-configured setup is never silent.
set -euo pipefail
BIN=${1:?usage: ci-macos-sign.sh <binary>}

vars=(APPLE_APP_P12_BASE64 APPLE_P12_PASSWORD APPLE_NOTARY_KEY_P8_BASE64 APPLE_NOTARY_KEY_ID APPLE_NOTARY_ISSUER_ID)
set_count=0
for v in "${vars[@]}"; do [ -n "${!v:-}" ] && set_count=$((set_count + 1)); done
if [ "$set_count" -eq 0 ]; then
  echo "::warning::macOS signing secrets not configured: $BIN is NOT signed or notarized (run scripts/setup-notarization.sh)"
  exit 0
fi
if [ "$set_count" -ne "${#vars[@]}" ]; then
  for v in "${vars[@]}"; do [ -n "${!v:-}" ] || echo "::error::secret $v is empty"; done
  exit 1
fi

work=$(mktemp -d)
kc="$work/signing.keychain-db"
kc_pass=$(openssl rand -hex 24)   # generated here, never a secret
# Remember the caller's keychain search list exactly, and put it back on exit
# (also on failure), so running this on a dev Mac never disturbs other
# projects that sign from the login keychain.
orig_keychains=()
while IFS= read -r line; do
  line=${line#*\"}; line=${line%\"*}
  [ -n "$line" ] && orig_keychains+=("$line")
done < <(security list-keychains -d user)
cleanup() {
  security list-keychains -d user -s ${orig_keychains[@]+"${orig_keychains[@]}"} >/dev/null 2>&1 || true
  security delete-keychain "$kc" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

# Temporary keychain. set-key-partition-list is what stops codesign from
# hanging on a password prompt nobody can answer.
printf '%s' "$APPLE_APP_P12_BASE64" | base64 --decode > "$work/cert.p12"
security create-keychain -p "$kc_pass" "$kc"
security set-keychain-settings -lut 21600 "$kc"
security unlock-keychain -p "$kc_pass" "$kc"
security import "$work/cert.p12" -k "$kc" -P "$APPLE_P12_PASSWORD" -A -t cert -f pkcs12 >/dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$kc_pass" "$kc" >/dev/null
security list-keychains -d user -s "$kc" ${orig_keychains[@]+"${orig_keychains[@]}"}
rm -f "$work/cert.p12"

identity=$(security find-identity -v -p codesigning "$kc" | awk -F'"' '/Developer ID Application/ {print $2; exit}')
[ -n "$identity" ] || { echo "::error::no 'Developer ID Application' identity in APPLE_APP_P12_BASE64"; exit 1; }
echo "signing with: $identity"

codesign --force --options runtime --timestamp --sign "$identity" --keychain "$kc" "$BIN"
codesign --verify --strict --verbose=2 "$BIN"
info=$(codesign -dv "$BIN" 2>&1)   # captured first: grep -q in a pipe trips pipefail via SIGPIPE
case $info in *"(runtime)"*) ;; *) echo "::error::hardened runtime not set"; exit 1 ;; esac
"$BIN" version >/dev/null   # still runs after signing

# Notarize. Trust the JSON status, not the exit code.
printf '%s' "$APPLE_NOTARY_KEY_P8_BASE64" | base64 --decode > "$work/key.p8"
ditto -c -k --keepParent "$BIN" "$work/chuckline.zip"
xcrun notarytool submit "$work/chuckline.zip" \
  --key "$work/key.p8" --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID" \
  --wait --timeout 30m --output-format json > "$work/result.json" || true
cat "$work/result.json"
status=$(plutil -extract status raw -o - "$work/result.json" 2>/dev/null || echo unknown)
if [ "$status" != "Accepted" ]; then
  id=$(plutil -extract id raw -o - "$work/result.json" 2>/dev/null || true)
  [ -n "$id" ] && xcrun notarytool log "$id" --key "$work/key.p8" --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID" || true
  echo "::error::notarization status: $status"
  exit 1
fi
echo "notarized: $BIN"
