#!/usr/bin/env python3
"""Copies the GStreamer OpenPresenter uses into an app being packaged
(ADR-0017): the plugins in gstreamer-plugins.txt for this system, the
plugin scanner, and every GStreamer library they and OpenPresenter's own
programs need (found by following their links), nothing more.

    bundle_gstreamer.py --system macos|windows --gstreamer PREFIX \\
        --dest DEST PROGRAM...

PREFIX is the official GStreamer install (macOS:
/Library/Frameworks/GStreamer.framework/Versions/1.0; Windows:
C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64). DEST gets the same layout:
lib/ (macOS libraries) or bin/ (Windows DLLs), lib/gstreamer-1.0/ (the
plugins) and libexec/gstreamer-1.0/ (the scanner). Libraries that come
with the system aren't copied.

Linux AppImages use linuxdeploy for this instead (see linux/build-appimage.sh).
"""

import argparse
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def plugins_for(system):
    """The plugin names gstreamer-plugins.txt lists for `system`."""
    names = []
    for line in (HERE / "gstreamer-plugins.txt").read_text().splitlines():
        line = line.split("#", 1)[0].split()
        if len(line) >= 2 and (line[1] == "all" or system in line[1:]):
            names.append(line[0])
    return names


def macos_links(path):
    """The libraries a macOS binary links to, as `otool -L` lists them."""
    output = subprocess.run(
        ["otool", "-L", str(path)], check=True, capture_output=True, text=True
    ).stdout
    links = []
    for line in output.splitlines()[1:]:
        line = line.strip()
        link = line.split(" (", 1)[0]
        # A library's list starts with its own name: not something it needs
        # (following it copied every plugin into lib/ as well).
        if line and not line.endswith(":") and Path(link).name != path.name:
            links.append(link)
    return links


def windows_links(path):
    """The DLLs a Windows binary imports, read from its PE import table."""
    data = path.read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\0\0":
        return []
    sections = struct.unpack_from("<H", data, pe + 6)[0]
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    magic = struct.unpack_from("<H", data, optional)[0]
    directories = optional + (112 if magic == 0x20B else 96)
    import_rva = struct.unpack_from("<I", data, directories + 8)[0]
    table = optional + optional_size
    section_list = [
        struct.unpack_from("<IIII", data, table + i * 40 + 8) for i in range(sections)
    ]

    def offset(rva):
        for size, address, raw_size, raw in section_list:
            if address <= rva < address + max(size, raw_size):
                return rva - address + raw
        return None

    links = []
    entry = offset(import_rva) if import_rva else None
    while entry is not None:
        name_rva = struct.unpack_from("<I", data, entry + 12)[0]
        if name_rva == 0:
            break
        start = offset(name_rva)
        end = data.index(b"\0", start)
        links.append(data[start:end].decode("ascii"))
        entry += 20
    return links


def resolve(system, link, prefix):
    """Where a linked library is in the GStreamer install; None for one
    that comes with the system."""
    if system == "macos":
        framework = "/Library/Frameworks/GStreamer.framework/Versions/1.0/"
        if link.startswith("@rpath/"):
            # Named from the framework's top ("@rpath/lib/libglib…") or
            # from its lib folder ("@rpath/libglib…").
            rest = link[len("@rpath/") :]
            candidates = [prefix / rest, prefix / "lib" / rest]
        elif link.startswith(framework):
            # The installed framework's path, wherever this copy is.
            candidates = [prefix / link[len(framework) :]]
        elif link.startswith(str(prefix)):
            candidates = [Path(link)]
        else:
            return None
        return next((found for found in candidates if found.is_file()), None)
    else:
        candidate = prefix / "bin" / link
    return candidate if candidate.is_file() else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--system", choices=["macos", "windows"], required=True)
    parser.add_argument("--gstreamer", type=Path, required=True)
    parser.add_argument("--dest", type=Path, required=True)
    parser.add_argument("programs", type=Path, nargs="+")
    args = parser.parse_args()
    system, prefix, dest = args.system, args.gstreamer, args.dest
    links = macos_links if system == "macos" else windows_links
    library_folder = "lib" if system == "macos" else "bin"
    plugin_name = "libgst{}.dylib" if system == "macos" else "gst{}.dll"
    scanner_name = "gst-plugin-scanner" + (".exe" if system == "windows" else "")

    (dest / "lib" / "gstreamer-1.0").mkdir(parents=True, exist_ok=True)
    (dest / library_folder).mkdir(parents=True, exist_ok=True)
    roots = list(args.programs)
    for name in plugins_for(system):
        plugin = prefix / "lib" / "gstreamer-1.0" / plugin_name.format(name)
        if not plugin.is_file():
            print(f"warning: no {name} plugin in this GStreamer", file=sys.stderr)
            continue
        shutil.copy2(plugin, dest / "lib" / "gstreamer-1.0")
        roots.append(plugin)
    scanner = prefix / "libexec" / "gstreamer-1.0" / scanner_name
    if scanner.is_file():
        (dest / "libexec" / "gstreamer-1.0").mkdir(parents=True, exist_ok=True)
        shutil.copy2(scanner, dest / "libexec" / "gstreamer-1.0")
        roots.append(scanner)

    # Every library the programs, plugins and scanner need, and what those
    # need in turn.
    copied = set()
    waiting = list(roots)
    while waiting:
        for link in links(waiting.pop()):
            found = resolve(system, link, prefix)
            if found is None or found.name in copied:
                continue
            copied.add(found.name)
            shutil.copy2(found, dest / library_folder / found.name, follow_symlinks=True)
            waiting.append(found)
    size = sum(f.stat().st_size for f in dest.rglob("*") if f.is_file())
    print(f"bundled {len(copied)} libraries and the plugins: {size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
