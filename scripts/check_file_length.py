#!/usr/bin/env python3
"""Enforce a 500-line limit on Git-tracked source code and tests."""

import os
from pathlib import Path
import subprocess


MAX_LINES = 500
SOURCE_SUFFIXES = {".rs", ".py", ".sh", ".nsi", ".rc"}


def is_source(path: Path) -> bool:
    return path.suffix in SOURCE_SUFFIXES or (
        path.parts[:2] == (".github", "workflows") and path.suffix in {".yml", ".yaml"}
    )


def line_count(path: Path) -> int:
    contents = path.read_bytes()
    return contents.count(b"\n") + bool(contents and not contents.endswith(b"\n"))


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    files = [Path(os.fsdecode(name)) for name in tracked.split(b"\0") if name]
    violations = []

    for path in files:
        if not is_source(path):
            continue
        length = line_count(root / path)
        if length > MAX_LINES:
            violations.append((length, path))

    if violations:
        print(f"The following tracked sources exceed {MAX_LINES} lines:")
        for length, path in sorted(violations, reverse=True):
            print(f"  {length:4}  {path}")
        return 1

    print(f"All tracked sources and tests are at most {MAX_LINES} lines.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
