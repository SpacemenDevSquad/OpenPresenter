#!/usr/bin/env python3
"""Checks the code's layout (ADR-0021): no file over 400 lines, and no tests
in src/. CI runs it; so can you: python3 .github/scripts/check-layout.py"""

import re
import subprocess
import sys
from pathlib import Path

LONGEST = 400
CODE = (".rs", ".slint", ".wgsl", ".py", ".sh")
# A test function, or a test module written out in the file (`mod tests;`,
# which includes one from tests/, is fine).
TEST = re.compile(r"^\s*(#\[(\w+::)*test\b|(pub(\(\w+\))?\s+)?mod\s+\w*tests?\s*\{)")

root = Path(__file__).resolve().parents[2]
# Files not committed yet count too, so problems show before a commit.
listed = subprocess.run(
    ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
    cwd=root, check=True, capture_output=True,
).stdout.decode().split("\0")

problems = []
checked = 0
for name in sorted(set(listed)):
    path = root / name
    if not name.endswith(CODE) or not path.is_file():
        continue
    checked += 1
    lines = path.read_text(encoding="utf-8").splitlines()
    if len(lines) > LONGEST:
        problems.append(f"{name}: {len(lines)} lines; the most is {LONGEST}. Split it by what it does.")
    if name.endswith(".rs") and "/src/" in name:
        problems += [
            f"{name}:{number}: a test in src/. Move it to tests/unit/."
            for number, line in enumerate(lines, 1) if TEST.match(line)
        ]

if not checked:
    sys.exit("no code files found: is this the OpenPresenter repository?")
if problems:
    sys.exit("\n".join(problems))
print(f"{checked} files: none over {LONGEST} lines, no tests in src/")
