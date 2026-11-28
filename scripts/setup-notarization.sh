#!/bin/bash
# One-time setup: give the release workflow what it needs to sign and notarize
# the macOS binaries. Run it yourself (it asks for passwords):
#   scripts/setup-notarization.sh ~/Desktop/DeveloperIDApplication.p12 ~/Downloads/AuthKey_XXXXXXXXXX.p8
#
# 1. Certificate: in Keychain Access → login → My Certificates, right-click
#    "Developer ID Application: <you> (<TEAM>)" → Export… → .p12, set a password.
#    Export only that one certificate.
# 2. API key: App Store Connect → Users and Access → Integrations → Team Keys →
#    "+" with the Developer role. Download the .p8 (possible only once) and note
#    the Key ID and the Issuer ID shown above the list.
set -euo pipefail
REPO=${CHUCKLINE_REPO:-stefanskotte/chuckline}
P12=${1:?usage: setup-notarization.sh <DeveloperIDApplication.p12> <AuthKey_XXXX.p8>}
P8=${2:?usage: setup-notarization.sh <DeveloperIDApplication.p12> <AuthKey_XXXX.p8>}
[ -f "$P12" ] && [ -f "$P8" ] || { echo "file not found" >&2; exit 1; }

read -r -s -p "Password of $(basename "$P12"): " P12_PASS; echo
# The .p12 must hold exactly one identity, and it must be Developer ID Application.
subjects=$(openssl pkcs12 -in "$P12" -passin "pass:$P12_PASS" -nokeys -clcerts 2>/dev/null | grep '^subject=' || \
           openssl pkcs12 -legacy -in "$P12" -passin "pass:$P12_PASS" -nokeys -clcerts 2>/dev/null | grep '^subject=' || true)
[ -n "$subjects" ] || { echo "could not read $P12 (wrong password?)" >&2; exit 1; }
if [ "$(printf '%s\n' "$subjects" | wc -l | tr -d ' ')" != 1 ] || ! printf '%s' "$subjects" | grep -q 'Developer ID Application'; then
  echo "The .p12 must contain only the 'Developer ID Application' certificate. It contains:" >&2
  printf '%s\n' "$subjects" >&2
  exit 1
fi
echo "certificate: $(printf '%s' "$subjects" | sed 's/.*CN *= *//; s/,.*//')"

read -r -p "App Store Connect Key ID: " KEY_ID
read -r -p "App Store Connect Issuer ID: " ISSUER_ID
echo "checking the API key with Apple…"
xcrun notarytool history --key "$P8" --key-id "$KEY_ID" --issuer "$ISSUER_ID" >/dev/null \
  || { echo "Apple rejected the API key (it must be a Team key, not an Individual key)" >&2; exit 1; }
echo "API key ok"

base64 -i "$P12" | gh secret set APPLE_APP_P12_BASE64 -R "$REPO"
printf '%s' "$P12_PASS" | gh secret set APPLE_P12_PASSWORD -R "$REPO"
base64 -i "$P8" | gh secret set APPLE_NOTARY_KEY_P8_BASE64 -R "$REPO"
printf '%s' "$KEY_ID" | gh secret set APPLE_NOTARY_KEY_ID -R "$REPO"
printf '%s' "$ISSUER_ID" | gh secret set APPLE_NOTARY_ISSUER_ID -R "$REPO"
echo
echo "Done. Secrets set on $REPO. The next release is signed and notarized."
echo "You can delete $(basename "$P12") now. Keep the .p8 somewhere safe (Apple won't let you download it again)."
