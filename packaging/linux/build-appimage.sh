#!/usr/bin/env bash
# Builds OpenPresenter-<version>-Linux-x86_64.AppImage in dist/ (ADR-0017):
# both programs, the fonts, the icon, and the GStreamer plugins it uses
# with the libraries they need (linuxdeploy finds those, leaving out what
# every Linux system has).
#
#   packaging/linux/build-appimage.sh 1.2.3-beta.1
#
# Needs (Ubuntu): the GStreamer development packages and plugins
# (base, good, bad, libav, pulseaudio, alsa, x), librsvg2-bin, and curl.
# Build on the oldest Ubuntu you support: the AppImage runs on systems as
# new or newer.
set -euo pipefail

VERSION="${1:?usage: build-appimage.sh VERSION}"
# The app reports this version (ADR-0017): 1.2.3, or 1.2.3-beta.1 for a
# pre-release (dots between the parts, so beta.10 sorts after beta.9).
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$ ]]; then
    echo "\"$VERSION\" isn't a version like 1.2.3 or 1.2.3-beta.1" >&2
    exit 1
fi
export OPENPRESENTER_VERSION="$VERSION"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
APPDIR="$DIST/AppDir"
ARCH_LIBS="/usr/lib/$(gcc -dumpmachine)"
cd "$ROOT"

cargo build --release --locked -p operator -p output

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/openpresenter" "$APPDIR/usr/lib/gstreamer-1.0" \
    "$APPDIR/usr/libexec/gstreamer-1.0" "$APPDIR/apprun-hooks"
TARGET="${CARGO_TARGET_DIR:-target}"
cp "$TARGET/release/openpresenter" "$TARGET/release/openpresenter-output" "$APPDIR/usr/bin/"
cp -R crates/slide-render/fonts "$APPDIR/usr/share/openpresenter/fonts"
cp LICENSE "$APPDIR/usr/share/openpresenter/LICENSE"
cp packaging/linux/gstreamer-hook.sh "$APPDIR/apprun-hooks/gstreamer.sh"
rsvg-convert -w 256 -h 256 docs/assets/logo.svg -o "$DIST/openpresenter.png"

# Its own file types and their icons (ADR-0019), for tools that integrate
# AppImages into the system.
mkdir -p "$APPDIR/usr/share/mime/packages"
cp packaging/linux/openpresenter-mime.xml "$APPDIR/usr/share/mime/packages/openpresenter.xml"
for type in opp:playlist opb:bundle oplib:library opd:deck opm:macro; do
    for size in 16 24 32 48 64 128 256 512; do
        folder="$APPDIR/usr/share/icons/hicolor/${size}x${size}/mimetypes"
        mkdir -p "$folder"
        cp "packaging/file-icons/${type%%:*}-$size.png" "$folder/application-x-openpresenter-${type##*:}.png"
    done
done

# The plugins listed for Linux, and GStreamer's plugin scanner.
grep -v '^#' packaging/gstreamer-plugins.txt | awk 'NF >= 2 && ($2 == "all" || $2 == "linux") { print $1 }' |
    while read -r plugin; do
        file="$ARCH_LIBS/gstreamer-1.0/libgst$plugin.so"
        if [[ -f "$file" ]]; then cp "$file" "$APPDIR/usr/lib/gstreamer-1.0/"
        else echo "warning: no $plugin plugin in this GStreamer" >&2; fi
    done
cp "$ARCH_LIBS/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner" "$APPDIR/usr/libexec/gstreamer-1.0/"

# linuxdeploy copies in every library they need and makes the AppImage.
TOOL="$DIST/linuxdeploy-x86_64.AppImage"
if [[ ! -x "$TOOL" ]]; then
    curl -sSfL -o "$TOOL" \
        https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
    chmod +x "$TOOL"
fi
cd "$DIST"
LDAI_OUTPUT="OpenPresenter-$VERSION-Linux-x86_64.AppImage" OUTPUT="OpenPresenter-$VERSION-Linux-x86_64.AppImage" \
    "$TOOL" --appimage-extract-and-run --appdir "$APPDIR" \
    --executable "$APPDIR/usr/bin/openpresenter" --executable "$APPDIR/usr/bin/openpresenter-output" \
    --executable "$APPDIR/usr/libexec/gstreamer-1.0/gst-plugin-scanner" \
    --deploy-deps-only "$APPDIR/usr/lib/gstreamer-1.0" \
    --desktop-file "$ROOT/packaging/linux/openpresenter.desktop" \
    --icon-file "$DIST/openpresenter.png" \
    --output appimage
ls -lh "$DIST"/*.AppImage
