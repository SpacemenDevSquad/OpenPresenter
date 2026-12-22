#!/usr/bin/env python3
"""Makes the icons of OpenPresenter's own file types (ADR-0019): a page
with a folded corner, filled with the logo's blue-to-violet gradient, the
logo's screen in white, and the type's name in white under it. One
template, so they stay alike. Also the app's own icon on Windows and Linux
(ADR-0017): app.ico, built into the programs and the installer, and
app-256.png, the window's icon.

    packaging/file-icons/make-file-icons.py

Run it on a Mac (it needs rsvg-convert and iconutil: `brew install
librsvg`) after changing the design, and commit what it writes next to
it: <type>.svg (the design), <type>.icns (macOS), <type>.ico (Windows) and
<type>-<size>.png (Linux), and app.ico and app-256.png. The builds only
copy these, so Windows and Linux builds need no drawing tools or fonts.
"""

import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
LOGO = (HERE / "../../docs/assets/logo.svg").resolve()

# Each type and its label.
TYPES = {
    "opp": "OPP",      # playlists
    "opb": "OPB",      # playlist bundles
    "oplib": "OPLIB",  # libraries
    "opd": "OPD",      # decks
    "opm": "OPM",      # macros
}

LINUX_SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
WINDOWS_SIZES = [16, 24, 32, 48, 64, 128, 256]


def design(label):
    # 1024 x 1024, the page like macOS's own document icons: 692 wide, 900
    # tall, the corner folded 184 in. The screen and stand are the logo's
    # (128 units), drawn 4.4 times as large.
    size = 150 if len(label) > 3 else 190
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <!-- Made by make-file-icons.py; edit that script, not this file. -->
  <defs>
    <linearGradient id="page" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#3B6BFF"/>
      <stop offset="1" stop-color="#8B5CF6"/>
    </linearGradient>
    <filter id="shadow" x="-20%" y="-20%" width="140%" height="140%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="14"/>
      <feOffset dy="12"/>
      <feComponentTransfer><feFuncA type="linear" slope="0.28"/></feComponentTransfer>
      <feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
  </defs>
  <g filter="url(#shadow)">
    <path d="M196 62 H676 L860 246 V934 Q860 962 832 962 H196 Q168 962 168 934 V90 Q168 62 196 62 Z"
          fill="url(#page)"/>
    <path d="M676 62 V218 Q676 246 704 246 H860 Z" fill="#FFFFFF" fill-opacity="0.45"/>
  </g>
  <g transform="translate(232 150) scale(4.4)">
    <rect x="22" y="28" width="84" height="54" rx="7" fill="#FFFFFF"/>
    <rect x="34" y="42" width="60" height="7" rx="3.5" fill="#3B6BFF"/>
    <rect x="42" y="56" width="44" height="7" rx="3.5" fill="#8B5CF6"/>
    <rect x="60" y="82" width="8" height="14" fill="#FFFFFF"/>
    <rect x="42" y="94" width="44" height="7" rx="3.5" fill="#FFFFFF"/>
  </g>
  <text x="514" y="790" text-anchor="middle" dominant-baseline="central"
        font-family="Helvetica Neue, Helvetica, Arial, sans-serif" font-weight="700"
        font-size="{size}" letter-spacing="4" fill="#FFFFFF">{label}</text>
</svg>
"""


def render(svg, size, out):
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(svg), "-o", str(out)],
                   check=True)


def write_ico(pngs, out):
    """A Windows .ico holding PNG images (Windows Vista and later read them)."""
    header = struct.pack("<HHH", 0, 1, len(pngs))
    entries = b""
    images = b""
    offset = 6 + 16 * len(pngs)
    for size, data in pngs:
        side = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset)
        images += data
        offset += len(data)
    out.write_bytes(header + entries + images)


def main():
    for name, label in TYPES.items():
        svg = HERE / f"{name}.svg"
        svg.write_text(design(label))
        with tempfile.TemporaryDirectory() as temporary:
            temporary = Path(temporary)
            iconset = temporary / f"{name}.iconset"
            iconset.mkdir()
            for size in [16, 32, 128, 256, 512]:
                render(svg, size, iconset / f"icon_{size}x{size}.png")
                render(svg, size * 2, iconset / f"icon_{size}x{size}@2x.png")
            subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(HERE / f"{name}.icns")],
                           check=True)
            pngs = []
            for size in WINDOWS_SIZES:
                png = temporary / f"windows-{size}.png"
                render(svg, size, png)
                pngs.append((size, png.read_bytes()))
            write_ico(pngs, HERE / f"{name}.ico")
        for size in LINUX_SIZES:
            render(svg, size, HERE / f"{name}-{size}.png")
        print(f"made the {label} icons")
    # The app's own icon: the logo, for Windows programs and windows.
    with tempfile.TemporaryDirectory() as temporary:
        temporary = Path(temporary)
        pngs = []
        for size in WINDOWS_SIZES:
            png = temporary / f"app-{size}.png"
            render(LOGO, size, png)
            pngs.append((size, png.read_bytes()))
        write_ico(pngs, HERE / "app.ico")
    render(LOGO, 256, HERE / "app-256.png")
    print("made the app icon")
    shutil.rmtree(HERE / "__pycache__", ignore_errors=True)


if __name__ == "__main__":
    main()
