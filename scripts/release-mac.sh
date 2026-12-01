#!/bin/bash
# Makes the Shelf that friends download, on macOS: signed with a Developer ID certificate, notarized by
# Apple, and packed in a disk image. Run it with `pnpm release:mac`. What it needs, set up once, is in
# docs/prototype-notes.md under "A build for friends".
#
# The plain `pnpm tauri build` does none of this, and needs no certificate.
set -euo pipefail
cd "$(dirname "$0")/.."

# The name the sign-in for Apple's notary service was saved under, in the keychain.
PROFILE="${SHELF_NOTARY_PROFILE:-shelf-notary}"

# The certificate is found in the keychain by its kind, so that nobody's name is written in this repository.
IDENTITY="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning |
    sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n 1)}"
if [ -z "$IDENTITY" ]; then
    echo "Could not find a \"Developer ID Application\" certificate in the keychain." >&2
    exit 1
fi

# Stops here, before the long build, when the sign-in is missing or no longer good.
if ! xcrun notarytool history --keychain-profile "$PROFILE" > /dev/null; then
    echo "Could not sign in to Apple's notary service with the keychain profile \"$PROFILE\"." >&2
    exit 1
fi

# Given a certificate, Tauri signs the whole app with it, with the hardened runtime.
# Anything after the script's name goes to the build, such as `-- --offline` for cargo.
#
# `--no-build` takes the app as it was last built and signed. It is for when the wait for Apple broke off,
# as it does when the Mac sleeps: a new build would be a new app to Apple.
if [ "${1:-}" != "--no-build" ]; then
    APPLE_SIGNING_IDENTITY="$IDENTITY" pnpm tauri build --bundles app "$@"
fi

APP="src-tauri/target/release/bundle/macos/Shelf.app"
VERSION=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
OUT="src-tauri/target/release/bundle/dmg"
DMG="$OUT/Shelf_${VERSION}_aarch64.dmg"
WORK=$(mktemp -d)
trap 'rm -rf "${WORK:?}"' EXIT

# Sends a file to Apple and waits for the answer: a minute or two, as a rule.
notarize() {
    xcrun notarytool submit "$1" --keychain-profile "$PROFILE" --wait | tee "$WORK/answer.txt"
    if ! grep -q "status: Accepted" "$WORK/answer.txt"; then
        echo "Apple did not accept $1. Its reasons:" >&2
        echo "xcrun notarytool log <the id above> --keychain-profile $PROFILE" >&2
        exit 1
    fi
}

# The app. Apple takes it as a zip. Stapling puts Apple's answer inside the app, so that a Mac
# with no network can check it too.
# When Apple has already answered for this very app, the first line is enough.
if ! xcrun stapler staple "$APP" 2> /dev/null; then
    ditto -c -k --keepParent "$APP" "$WORK/Shelf.zip"
    notarize "$WORK/Shelf.zip"
    xcrun stapler staple "$APP"
fi

# The disk image: the app and a shortcut to Applications, to drag one onto the other.
mkdir "$WORK/Shelf"
ditto "$APP" "$WORK/Shelf/Shelf.app"
ln -s /Applications "$WORK/Shelf/Applications"
mkdir -p "$OUT"
rm -f "$DMG"
diskutil image create from --format UDZO --volumeName Shelf "$WORK/Shelf" "$DMG"
codesign --sign "$IDENTITY" --timestamp "$DMG"
notarize "$DMG"
xcrun stapler staple "$DMG"

# What a friend's Mac will check.
codesign --verify --deep --strict "$APP"
spctl -a -vv "$APP"
xcrun stapler validate "$APP"
spctl -a -vv -t open --context context:primary-signature "$DMG"
xcrun stapler validate "$DMG"

echo
echo "Ready: $DMG"
