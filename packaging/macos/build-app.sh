#!/usr/bin/env bash
# Builds OpenPresenter.app and OpenPresenter-<version>-macOS.dmg in dist/
# (ADR-0084): both programs as universal binaries (Apple Silicon and
# Intel), the fonts, the icon and the GStreamer it uses. With signing
# details in the environment it signs, notarizes and staples them;
# without, they are unsigned (fine for trying a build).
#
#   packaging/macos/build-app.sh 1.2.3-beta.1
#
# Needs: Rust with both Apple targets, pkgconf and rsvg-convert (`brew
# install pkgconf librsvg`). GStreamer: the official universal framework
# if it is installed in /Library/Frameworks; otherwise the script
# downloads the official packages once and unpacks them into
# ~/Library/Caches/OpenPresenter (nothing is installed, no password).
#
# Signing (optional): MACOS_SIGNING_IDENTITY is the certificate's name,
# "Developer ID Application: Name (TEAMID)", from your keychain. To
# notarize too, either NOTARY_PROFILE (saved once with `xcrun notarytool
# store-credentials`) or APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID.
set -euo pipefail

FULL_VERSION="${1:?usage: build-app.sh VERSION}"
VERSION="${FULL_VERSION%%-*}"   # macOS wants 1.2.3, without "-beta.1"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
APP="$DIST/OpenPresenter.app"
GSTREAMER_VERSION="${GSTREAMER_VERSION:-1.26.10}"   # the same as CI
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)

# GStreamer: the installed official framework, or the official packages
# downloaded and unpacked (not installed) into a cache folder.
if [[ -d /Library/Frameworks/GStreamer.framework/Versions/1.0 ]]; then
    GST="/Library/Frameworks/GStreamer.framework/Versions/1.0"
    export PKG_CONFIG_LIBDIR="$GST/lib/pkgconfig"
else
    CACHE="$HOME/Library/Caches/OpenPresenter/gstreamer-$GSTREAMER_VERSION"
    GST="$CACHE/GStreamer.framework/Versions/1.0"
    if [[ ! -f "$GST/lib/pkgconfig/gstreamer-1.0.pc" ]]; then
        echo "Downloading the official GStreamer $GSTREAMER_VERSION (once)..."
        rm -rf "$CACHE" && mkdir -p "$CACHE"
        base="https://gstreamer.freedesktop.org/data/pkg/osx/$GSTREAMER_VERSION"
        for package in "gstreamer-1.0-$GSTREAMER_VERSION-universal.pkg" \
            "gstreamer-1.0-devel-$GSTREAMER_VERSION-universal.pkg"; do
            curl -sSfL -o "$CACHE/$package" "$base/$package"
            pkgutil --expand-full "$CACHE/$package" "$CACHE/expanded-$package"
            # Each part's files go where the installer would put them,
            # with the cache folder in place of /Library/Frameworks.
            for part in "$CACHE/expanded-$package"/*.pkg; do
                [[ -d "$part/Payload" ]] || continue
                location="$(sed -n 's/.*install-location="\([^"]*\)".*/\1/p' "$part/PackageInfo")"
                ditto "$part/Payload" "$CACHE/${location#/Library/Frameworks/}"
            done
            rm -rf "$CACHE/$package" "$CACHE/expanded-$package"
        done
    fi
    # Its .pc files name /Library/Frameworks: pkgconf reads them relative
    # to where they are instead.
    printf '#!/bin/sh\nexec pkgconf --define-prefix "$@"\n' > "$CACHE/pkg-config"
    chmod +x "$CACHE/pkg-config"
    export PKG_CONFIG="$CACHE/pkg-config"
    export PKG_CONFIG_LIBDIR="$GST/lib/pkgconfig"
fi

cd "$ROOT"
rm -rf "$APP" "$DIST/OpenPresenter-$FULL_VERSION-macOS.dmg"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"

# Both programs for both kinds of Mac, finding GStreamer inside the app.
export PKG_CONFIG_ALLOW_CROSS=1
export MACOSX_DEPLOYMENT_TARGET=11.0
# The framework names its libraries from its top or its lib folder: both
# are searched.
export RUSTFLAGS="-C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer/lib -C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer"
for target in "${TARGETS[@]}"; do
    cargo build --release --locked --target "$target" -p operator -p output
done
for program in openpresenter openpresenter-output; do
    lipo -create "target/aarch64-apple-darwin/release/$program" \
        "target/x86_64-apple-darwin/release/$program" \
        -output "$APP/Contents/MacOS/$program"
done

# Description, fonts (with their licenses) and icon.
sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$FULL_VERSION/" \
    packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp -R crates/slide-render/fonts "$APP/Contents/Resources/fonts"
cp LICENSE "$APP/Contents/Resources/LICENSE"
ICONSET="$DIST/AppIcon.iconset"
rm -rf "$ICONSET" && mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    rsvg-convert -w $size -h $size docs/assets/logo.svg -o "$ICONSET/icon_${size}x${size}.png"
    rsvg-convert -w $((size * 2)) -h $((size * 2)) docs/assets/logo.svg -o "$ICONSET/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

# Only the GStreamer it uses.
python3 packaging/bundle_gstreamer.py --system macos --gstreamer "$GST" \
    --dest "$APP/Contents/Frameworks/GStreamer" \
    "$APP/Contents/MacOS/openpresenter" "$APP/Contents/MacOS/openpresenter-output"

# Signing: inside out (libraries, the scanner, the programs, the app).
if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
    sign() {
        codesign --force --timestamp --options runtime --sign "$MACOS_SIGNING_IDENTITY" "$@"
    }
    find "$APP/Contents/Frameworks" -type f \( -name "*.dylib" -o -name "gst-plugin-scanner" \) -print0 |
        while IFS= read -r -d '' file; do sign "$file"; done
    for program in openpresenter-output openpresenter; do
        sign --entitlements packaging/macos/entitlements.plist "$APP/Contents/MacOS/$program"
    done
    sign --entitlements packaging/macos/entitlements.plist "$APP"
    codesign --verify --strict --verbose=2 "$APP"
else
    echo "No MACOS_SIGNING_IDENTITY: the app is not signed."
fi

# The disk image people download: the app and a link to Applications.
DMG="$DIST/OpenPresenter-$FULL_VERSION-macOS.dmg"
STAGE="$DIST/dmg"
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "OpenPresenter" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
rm -rf "$STAGE"

if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
    codesign --force --timestamp --sign "$MACOS_SIGNING_IDENTITY" "$DMG"
    if [[ -n "${NOTARY_PROFILE:-}" ]]; then
        xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
    else
        xcrun notarytool submit "$DMG" --apple-id "$APPLE_ID" \
            --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
    fi
    xcrun stapler staple "$DMG"
fi
du -sh "$APP" "$DMG"
