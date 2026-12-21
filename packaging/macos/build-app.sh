#!/usr/bin/env bash
# Builds OpenPresenter for Macs in dist/ (ADR-0017): one app and disk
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
# Needs: macOS 14 or later and Python 3.11 or newer (for dmgbuild), Rust
# with the Apple target(s), pkgconf and rsvg-convert (`brew install
# pkgconf librsvg`). GStreamer: the official framework if it is
# installed in /Library/Frameworks; otherwise the script downloads the
# official packages once and unpacks them into
# ~/Library/Caches/OpenPresenter (nothing is installed, no password).
# dmgbuild, which lays out the disk image's window, is installed there
# too, the first time.
#
# Signing (optional): MACOS_SIGNING_IDENTITY is the certificate's name,
# "Developer ID Application: Name (TEAMID)", from your keychain. Without
# it, the app is sealed with a local ("ad-hoc") signature: it opens on the
# Mac that built it, and elsewhere only through Privacy & Security's
# "Open Anyway" (an unsealed app was reported as damaged there). To
# notarize too, either NOTARY_PROFILE (saved once with `xcrun notarytool
# store-credentials`) or APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID.
set -euo pipefail

FULL_VERSION="${1:?usage: build-app.sh VERSION [apple-silicon|intel]}"
# The app reports this version (ADR-0017): 1.2.3, or 1.2.3-beta.1 for a
# pre-release (dots between the parts, so beta.10 sorts after beta.9).
if [[ ! "$FULL_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$ ]]; then
    echo "\"$FULL_VERSION\" isn't a version like 1.2.3 or 1.2.3-beta.1" >&2
    exit 1
fi
export OPENPRESENTER_VERSION="$FULL_VERSION"
KINDS=("${2:-apple-silicon}")
[[ $# -lt 2 ]] && KINDS=(apple-silicon intel)
VERSION="${FULL_VERSION%%-*}"   # macOS wants 1.2.3, without "-beta.1"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
GSTREAMER_VERSION="${GSTREAMER_VERSION:-1.26.10}"   # the same as CI
DMGBUILD_VERSION=2.0.0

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
# The programs find GStreamer inside the app. The framework names its
# libraries from its top or its lib folder: both are searched.
export RUSTFLAGS="-C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer/lib -C link-arg=-Wl,-rpath,@executable_path/../Frameworks/GStreamer"

# dmgbuild (ADR-0017), in its own Python environment in the cache.
DMGBUILD="$HOME/Library/Caches/OpenPresenter/dmgbuild-$DMGBUILD_VERSION"
if [[ ! -x "$DMGBUILD/bin/dmgbuild" ]]; then
    # dmgbuild 2 needs Python 3.11; the one with Apple's tools is older.
    if ! python3 -c 'import sys; sys.exit(sys.version_info < (3, 11))'; then
        echo "Python 3.11 or newer is needed (python.org, or brew install python)." >&2
        exit 1
    fi
    echo "Installing dmgbuild $DMGBUILD_VERSION (once)..."
    rm -rf "$DMGBUILD"
    python3 -m venv "$DMGBUILD"
    "$DMGBUILD/bin/pip" install --quiet --disable-pip-version-check "dmgbuild==$DMGBUILD_VERSION"
fi

# Makes an .icns icon from an SVG.
make_icns() {
    local svg="$1" icns="$2" iconset="$DIST/icon.iconset" size
    rm -rf "$iconset" && mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        rsvg-convert -w $size -h $size "$svg" -o "$iconset/icon_${size}x${size}.png"
        rsvg-convert -w $((size * 2)) -h $((size * 2)) "$svg" -o "$iconset/icon_${size}x${size}@2x.png"
    done
    iconutil -c icns "$iconset" -o "$icns"
    rm -rf "$iconset"
}

# The pictures, made once for both apps: the disk image's icon, and its
# window's background (for normal and Retina screens). The app's icon is
# compiled already (make-app-icon.sh).
ART="$DIST/art"
rm -rf "$ART" && mkdir -p "$ART"
make_icns packaging/macos/dmg/volume-icon.svg "$ART/VolumeIcon.icns"
rsvg-convert -w 720 -h 440 packaging/macos/dmg/background.svg -o "$ART/background.png"
rsvg-convert -w 1440 -h 880 packaging/macos/dmg/background.svg -o "$ART/background@2x.png"
tiffutil -cathidpicheck "$ART/background.png" "$ART/background@2x.png" \
    -out "$ART/background.tiff" 2>/dev/null

# Signs with the certificate and the hardened runtime, which notarizing
# requires; without a certificate, with a local signature.
sign() {
    if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
        codesign --force --timestamp --options runtime --sign "$MACOS_SIGNING_IDENTITY" "$@"
    else
        codesign --force --sign - "$@"
    fi
}

# Builds the app and disk image for one kind of Mac.
build_for() {
    local kind="$1" target arch name minimum
    case "$kind" in
        # The oldest macOS each runs on (ADR-0017): every Apple Silicon Mac
        # came with macOS 11.
        apple-silicon) target=aarch64-apple-darwin arch=arm64 name=AppleSilicon minimum=11.0 ;;
        intel) target=x86_64-apple-darwin arch=x86_64 name=Intel minimum=10.15 ;;
        *) echo "unknown kind of Mac: $kind (apple-silicon or intel)" >&2; exit 1 ;;
    esac
    echo "Building for $name Macs..."
    local app="$DIST/$name/OpenPresenter.app"
    local dmg="$DIST/OpenPresenter-$FULL_VERSION-macOS-$name.dmg"
    rm -rf "$DIST/$name" "$dmg"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"

    MACOSX_DEPLOYMENT_TARGET="$minimum" \
        cargo build --release --locked --target "$target" -p operator -p output
    cp "target/$target/release/openpresenter" "target/$target/release/openpresenter-output" \
        "$app/Contents/MacOS/"

    # Description, fonts (with their licenses) and icon.
    sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$FULL_VERSION/" -e "s/@MINIMUM@/$minimum/" \
        packaging/macos/Info.plist > "$app/Contents/Info.plist"
    cp -R crates/slide-render/fonts "$app/Contents/Resources/fonts"
    cp LICENSE "$app/Contents/Resources/LICENSE"
    # The app's icon: Assets.car from macOS 11, AppIcon.icns before.
    cp packaging/macos/app-icon/{Assets.car,AppIcon.icns} "$app/Contents/Resources/"
    # Its own files' icons (ADR-0019), named in Info.plist.
    cp packaging/file-icons/{opp,opb,oplib,opd,opm}.icns "$app/Contents/Resources/"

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
    # codesign takes a folder named "gstreamer-1.0" for a broken bundle
    # (the ".0") and won't sign the app. The folders get plain names, and
    # links keep the names GStreamer looks for.
    local gstreamer="$app/Contents/Frameworks/GStreamer"
    mv "$gstreamer/lib/gstreamer-1.0" "$gstreamer/lib/plugins"
    ln -s plugins "$gstreamer/lib/gstreamer-1.0"
    if [[ -d "$gstreamer/libexec/gstreamer-1.0" ]]; then
        mv "$gstreamer/libexec/gstreamer-1.0" "$gstreamer/libexec/scanner"
        ln -s scanner "$gstreamer/libexec/gstreamer-1.0"
    fi

    # Signing: inside out (libraries, the scanner, the programs, the app).
    # Always: the compiler already gives the programs a local signature,
    # and macOS calls an app whose programs are signed but whose bundle
    # isn't "damaged" once it has been downloaded or AirDropped.
    [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]] ||
        echo "No MACOS_SIGNING_IDENTITY: signing locally (not for publishing)."
    find "$app/Contents/Frameworks" -type f \( -name "*.dylib" -o -name "gst-plugin-scanner" \) -print0 |
        while IFS= read -r -d '' file; do sign "$file"; done
    for program in openpresenter-output openpresenter; do
        sign --entitlements packaging/macos/entitlements.plist "$app/Contents/MacOS/$program"
    done
    sign --entitlements packaging/macos/entitlements.plist "$app"
    codesign --verify --strict --verbose=2 "$app"

    # The disk image people download: the app and a link to Applications
    # on the background, with its own icon (dmg/dmg-settings.py).
    "$DMGBUILD/bin/dmgbuild" -s packaging/macos/dmg/dmg-settings.py \
        -D app="$app" -D background="$ART/background.tiff" \
        -D volume_icon="$ART/VolumeIcon.icns" "OpenPresenter" "$dmg"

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
rm -rf "$ART"
