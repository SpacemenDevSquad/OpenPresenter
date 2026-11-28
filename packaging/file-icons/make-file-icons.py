#!/usr/bin/env python3
"""Makes the icons of OpenPresenter's own file types (ADR-0095): a white
page with a folded corner, the logo, and a colored band naming the type.
One template, four colors, so they stay alike. Also the app's own icon on
Windows and Linux (ADR-0096): app.ico, built into the programs and the
installer, and app-256.png, the window's icon.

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

# Each type: its label, and its band's colors (from the logo's blue and
# violet).
TYPES = {
    "opp": ("OPP", "#8B5CF6", "#7646EC"),    # playlists: the logo's violet
    "opb": ("OPB", "#6366F1", "#4F46E5"),    # playlist bundles: indigo
    "oplib": ("OPLIB", "#3B6BFF", "#2E57E0"),  # libraries: the logo's blue
    "opd": ("OPD", "#A855F7", "#9333EA"),    # decks: purple
}

LINUX_SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
WINDOWS_SIZES = [16, 24, 32, 48, 64, 128, 256]


def logo_contents():
    """The logo's drawing, without its <svg> wrapper."""
    text = LOGO.read_text()
    start = text.index(">", text.index("<svg")) + 1
    end = text.rindex("</svg>")
    return text[start:end]


def design(label, color, deep):
    # 1024 × 1024, the page like macOS's own document icons: 704 wide, 900
    # tall, the corner folded 176 in.
    size = 60 if len(label) > 3 else 76
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <!-- Made by make-file-icons.py from docs/assets/logo.svg; edit that script, not this file. -->
  <defs>
    <linearGradient id="paper" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#FFFFFF"/>
      <stop offset="1" stop-color="#F3F1FB"/>
    </linearGradient>
    <linearGradient id="band" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="{color}"/>
      <stop offset="1" stop-color="{deep}"/>
    </linearGradient>
    <linearGradient id="fold" x1="0" y1="1" x2="1" y2="0">
      <stop offset="0" stop-color="#DCD7F0"/>
      <stop offset="1" stop-color="#FFFFFF"/>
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
          fill="url(#paper)" stroke="#D9D4EC" stroke-width="6"/>
    <path d="M676 62 V218 Q676 246 704 246 H860 Z" fill="url(#fold)" stroke="#D9D4EC" stroke-width="6"
          stroke-linejoin="round"/>
  </g>
  <!-- The logo, 128 units drawn 352 wide. -->
  <g transform="translate(338 250) scale(2.75)">{logo_contents()}</g>
  <rect x="168" y="694" width="692" height="150" fill="url(#band)"/>
  <text x="514" y="769" text-anchor="middle" dominant-baseline="central"
        font-family="Helvetica Neue, Helvetica, Arial, sans-serif" font-weight="700"
        font-size="{size * 1.55:.0f}" letter-spacing="6" fill="#FFFFFF">{label}</text>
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
    for name, (label, color, deep) in TYPES.items():
        svg = HERE / f"{name}.svg"
        svg.write_text(design(label, color, deep))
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
