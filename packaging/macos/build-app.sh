#!/usr/bin/env bash
# Builds OpenPresenter for Macs in dist/ (ADR-0086): one app and disk
# image for Apple Silicon Macs, OpenPresenter-<version>-macOS-AppleSilicon.dmg,
# and one for Intel Macs, OpenPresenter-<version>-macOS-Intel.dmg. Each
# has both programs, the fonts, the icon and the GStreamer it uses, for
# that kind of Mac only. With signing details in the environment it signs,
# notarizes and staples them; without, they are unsigned (fine for trying
# a build).
#
#   packaging/macos/build-app.sh 1.2.3-beta.1                 both
#   packaging/macos/build-app.sh 1.2.3-beta.1 apple-silicon   one
#   packaging/macos/build-app.sh 1.2.3-beta.1 intel           the other
#
# Needs: Rust with the Apple target(s), pkgconf and rsvg-convert (`brew
# install pkgconf librsvg`). GStreamer: the official framework if it is
# installed in /Library/Frameworks; otherwise the script downloads the
# official packages once and unpacks them into
# ~/Library/Caches/OpenPresenter (nothing is installed, no password).
#
# Signing (optional): MACOS_SIGNING_IDENTITY is the certificate's name,
# "Developer ID Application: Name (TEAMID)", from your keychain. To
# notarize too, either NOTARY_PROFILE (saved once with `xcrun notarytool
# store-credentials`) or APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID.
set -euo pipefail

FULL_VERSION="${1:?usage: build-app.sh VERSION [apple-silicon|intel]}"
KINDS=("${2:-apple-silicon}")
[[ $# -lt 2 ]] && KINDS=(apple-silicon intel)
VERSION="${FULL_VERSION%%-*}"   # macOS wants 1.2.3, without "-beta.1"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
GSTREAMER_VERSION="${GSTREAMER_VERSION:-1.26.10}"   # the same as CI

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
export PKG_CONFIG_ALLOW_CROSS=1
export MACOSX_DEPLOYMENT_TARGET=11.0
# The programs find GStreamer inside the app. The framework names its
# libraries from its top or its lib folder: both are searched.
export RUSTFLAGS="-C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer/lib -C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer"

# The icon, made once for both apps.
ICONSET="$DIST/AppIcon.iconset"
ICON="$DIST/AppIcon.icns"
rm -rf "$ICONSET" && mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    rsvg-convert -w $size -h $size docs/assets/logo.svg -o "$ICONSET/icon_${size}x${size}.png"
    rsvg-convert -w $((size * 2)) -h $((size * 2)) docs/assets/logo.svg -o "$ICONSET/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$ICONSET" -o "$ICON"
rm -rf "$ICONSET"

# Signs with the hardened runtime, which notarizing requires.
sign() {
    codesign --force --timestamp --options runtime --sign "$MACOS_SIGNING_IDENTITY" "$@"
}

# Builds the app and disk image for one kind of Mac.
build_for() {
    local kind="$1" target arch name
    case "$kind" in
        apple-silicon) target=aarch64-apple-darwin arch=arm64 name=AppleSilicon ;;
        intel) target=x86_64-apple-darwin arch=x86_64 name=Intel ;;
        *) echo "unknown kind of Mac: $kind (apple-silicon or intel)" >&2; exit 1 ;;
    esac
    echo "Building for $name Macs..."
    local app="$DIST/$name/OpenPresenter.app"
    local dmg="$DIST/OpenPresenter-$FULL_VERSION-macOS-$name.dmg"
    rm -rf "$DIST/$name" "$dmg"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"

    cargo build --release --locked --target "$target" -p operator -p output
    cp "target/$target/release/openpresenter" "target/$target/release/openpresenter-output" \
        "$app/Contents/MacOS/"

    # Description, fonts (with their licenses) and icon.
    sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$FULL_VERSION/" \
        packaging/macos/Info.plist > "$app/Contents/Info.plist"
    cp -R crates/slide-render/fonts "$app/Contents/Resources/fonts"
    cp LICENSE "$app/Contents/Resources/LICENSE"
    cp "$ICON" "$app/Contents/Resources/AppIcon.icns"

    # Only the GStreamer it uses, and only the code for this kind of Mac
    # (the official framework has both).
    python3 packaging/bundle_gstreamer.py --system macos --gstreamer "$GST" \
        --dest "$app/Contents/Frameworks/GStreamer" \
        "$app/Contents/MacOS/openpresenter" "$app/Contents/MacOS/openpresenter-output"
    find "$app/Contents/Frameworks" -type f \( -name "*.dylib" -o -name "gst-plugin-scanner" \) -print0 |
        while IFS= read -r -d '' file; do
            if [[ "$(lipo -archs "$file")" == *" "* ]]; then
                lipo -thin "$arch" "$file" -output "$file.thin" && mv "$file.thin" "$file"
            fi
        done

    # Signing: inside out (libraries, the scanner, the programs, the app).
    if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
        find "$app/Contents/Frameworks" -type f \( -name "*.dylib" -o -name "gst-plugin-scanner" \) -print0 |
            while IFS= read -r -d '' file; do sign "$file"; done
        for program in openpresenter-output openpresenter; do
            sign --entitlements packaging/macos/entitlements.plist "$app/Contents/MacOS/$program"
        done
        sign --entitlements packaging/macos/entitlements.plist "$app"
        codesign --verify --strict --verbose=2 "$app"
    else
        echo "No MACOS_SIGNING_IDENTITY: the app is not signed."
    fi

    # The disk image people download: the app and a link to Applications.
    local stage="$DIST/dmg"
    rm -rf "$stage" && mkdir -p "$stage"
    cp -R "$app" "$stage/"
    ln -s /Applications "$stage/Applications"
    hdiutil create -volname "OpenPresenter" -srcfolder "$stage" -ov -format UDZO "$dmg"
    rm -rf "$stage"

    if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
        codesign --force --timestamp --sign "$MACOS_SIGNING_IDENTITY" "$dmg"
        if [[ -n "${NOTARY_PROFILE:-}" ]]; then
            xcrun notarytool submit "$dmg" --keychain-profile "$NOTARY_PROFILE" --wait
        else
            xcrun notarytool submit "$dmg" --apple-id "$APPLE_ID" \
                --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
        fi
        xcrun stapler staple "$dmg"
    fi
    du -sh "$app" "$dmg"
}

for kind in "${KINDS[@]}"; do
    build_for "$kind"
done
rm -f "$ICON"
