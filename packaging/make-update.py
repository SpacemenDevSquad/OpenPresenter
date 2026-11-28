#!/usr/bin/env python3
"""Makes the signed update information for a release (ADR-0092):
latest.json and latest.json.minisig, which OpenPresenter fetches from
https://openpresenter.org/updates/ when it checks for updates.

    make-update.py VERSION NOTES_URL DOWNLOAD_BASE_URL FILE...

For example, from dist/ after building, signing and notarizing:

    ../packaging/make-update.py 1.2.0 https://openpresenter.org/releases/1.2.0 \\
        https://openpresenter.org/download/1.2.0 OpenPresenter-1.2.0-*

Each installer is signed with your minisign key (its signature goes into
latest.json), then latest.json itself. minisign asks for the key's password
each time. The key is OPENPRESENTER_UPDATE_KEY, or
~/.minisign/openpresenter-update.key. Upload latest.json and
latest.json.minisig to openpresenter.org/updates/, and the installers to the
download address.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

# Which system each installer is for, by the end of its name (the names the
# packaging scripts give them), as the app names its system.
PLATFORMS = {
    "-macOS-AppleSilicon.dmg": "macos-aarch64",
    "-macOS-Intel.dmg": "macos-x86_64",
    "-Windows-Setup.exe": "windows-x86_64",
    "-Linux-x86_64.AppImage": "linux-x86_64",
}


def sign(key, path):
    """Signs `path` with minisign; returns the signature's text."""
    signature = Path(str(path) + ".minisig")
    subprocess.run(
        ["minisign", "-S", "-s", str(key), "-m", str(path), "-x", str(signature),
         "-t", f"file:{path.name}"],
        check=True,
    )
    return signature


def main():
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    version, notes, base, *files = sys.argv[1:]
    key = Path(os.environ.get(
        "OPENPRESENTER_UPDATE_KEY", Path.home() / ".minisign" / "openpresenter-update.key"))
    if not key.is_file():
        sys.exit(f"no update key at {key} (see packaging/README.md)")

    downloads = {}
    for name in files:
        path = Path(name)
        platform = next(
            (platform for ending, platform in PLATFORMS.items() if path.name.endswith(ending)),
            None)
        if platform is None:
            print(f"skipping {path.name}: not an installer", file=sys.stderr)
            continue
        signature = sign(key, path)
        downloads[platform] = {
            "url": f"{base.rstrip('/')}/{path.name}",
            "size": path.stat().st_size,
            "signature": signature.read_text(),
        }
        signature.unlink()
    if not downloads:
        sys.exit("no installers given")

    manifest = Path("latest.json")
    manifest.write_text(json.dumps(
        {"version": version, "notes": notes, "downloads": downloads}, indent=2) + "\n")
    sign(key, manifest)
    print(f"wrote latest.json and latest.json.minisig for {', '.join(sorted(downloads))}")


if __name__ == "__main__":
    main()
