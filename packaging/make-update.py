#!/usr/bin/env python3
"""Makes the signed update information for a release (ADR-0092):
latest.json and latest.json.minisig, which OpenPresenter fetches from
https://openpresenter.org/updates/ when it checks for updates.

    make-update.py VERSION NOTES_URL DOWNLOAD_BASE_URL FILE...

For example, from dist/ after building, signing and notarizing:

    ../packaging/make-update.py 1.2.0 https://openpresenter.org/releases/1.2.0 \\
        https://openpresenter.org/download/1.2.0 OpenPresenter-1.2.0-*

Each installer is signed with your minisign key (its signature goes into
latest.json), then latest.json itself, and every signature is checked
against the public key built into the app. minisign asks for the key's
password each time, unless OPENPRESENTER_UPDATE_KEY_PASSWORD holds it (the
release workflow, ADR-0097). The key is OPENPRESENTER_UPDATE_KEY, or
~/.minisign/openpresenter-update.key. Attach latest.json and
latest.json.minisig to the GitHub release with the installers.
"""

import base64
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

# The public key built into the app: what installed copies check with.
PUBLIC_KEY = Path(__file__).resolve().parent.parent / "crates" / "updates" / "update-key.pub"


def sign(key, path):
    """Signs `path` with minisign and checks the signature as the app will;
    returns where the signature is."""
    signature = Path(str(path) + ".minisig")
    password = os.environ.get("OPENPRESENTER_UPDATE_KEY_PASSWORD")
    signed = subprocess.run(
        ["minisign", "-S", "-s", str(key), "-m", str(path), "-x", str(signature),
         "-t", f"file:{path.name}"],
        # Each minisign gets the password itself: the first would read all of
        # a shared input. Without one, it asks in the terminal.
        **({} if password is None else {"input": password + "\n", "text": True}),
    )
    if signed.returncode != 0:
        sys.exit(f"minisign couldn't sign {path.name} (a wrong password?)")
    # The app reads only prehashed Ed25519 signatures ("ED"), not the kind
    # minisign 2 makes with its new default keys.
    if base64.b64decode(signature.read_text().splitlines()[1])[:2] != b"ED":
        sys.exit(f"{key} isn't an Ed25519 key, the only kind the app can check")
    checked = subprocess.run(
        ["minisign", "-V", "-q", "-p", str(PUBLIC_KEY), "-m", str(path), "-x", str(signature)])
    if checked.returncode != 0:
        sys.exit(f"{key} doesn't match the app's public key ({PUBLIC_KEY.name})")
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
