#!/usr/bin/env bash
# Compiles the Mac app icon (ADR-0017) from its Icon Composer source,
# macos/AppIcon.icon, into macos/app-icon/: Assets.car, which macOS 11 and
# later show (drawn by the system itself from macOS 26, in light, dark and
# tinted), and AppIcon.icns for older systems. Both are committed, so
# release builds need no particular Xcode.
#
#     packaging/macos/make-app-icon.sh
#
# Needs Xcode 26 or later (xcode-select pointing at Xcode, not only the
# Command Line Tools). Edit AppIcon.icon in Icon Composer or by hand:
# icon.json and the SVGs in its Assets folder. Keep the drawing the same
# as docs/assets/logo.svg.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="$here/app-icon"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The lowest macOS any build supports (Intel), so its pictures are in too.
xcrun actool "$here/AppIcon.icon" --compile "$work" --platform macosx \
    --minimum-deployment-target 10.15 --app-icon AppIcon \
    --output-partial-info-plist "$work/partial.plist" > /dev/null
mkdir -p "$out"
cp "$work/Assets.car" "$work/AppIcon.icns" "$out/"
echo "made $out/Assets.car and $out/AppIcon.icns"
