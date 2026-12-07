#!/usr/bin/env python3
"""Guardrail: fail on leaked absolute filesystem paths in tracked text files.

This repo is publishable (GitHub), so documentation, runbooks, and automation
must never embed machine-specific absolute paths such as ``/Users/<name>/...``,
``/home/<name>/...``, ``/var/folders/...``, or ``file://`` URLs. Use
repo-relative paths for in-repo references and ``~/...`` (home-relative) for
paths that live outside the repo (e.g. model weights).

Exits non-zero and prints each offending file:line when a leak is found, so it
can run as a pre-commit hook or CI gate.

Usage:
    python3 scripts/check-abs-paths.py [path ...]   # default: scan tracked files
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

# Patterns that indicate a leaked absolute path. Kept deliberately narrow to
# avoid false positives on legitimate content (e.g. http(s):// URLs, which are
# fine, placeholder docs like /Users/<name>/, and the blessed "~/..." form).
LEAK_PATTERNS: list[re.Pattern[str]] = [
    re.compile(r"/Users/[A-Za-z0-9._-]+"),
    re.compile(r"/home/[A-Za-z0-9._-]+"),
    re.compile(r"/var/folders/"),
    re.compile(r"file://"),
    re.compile(r"[A-Za-z]:[/\\]Users[/\\]"),  # Windows absolute user paths
]

# Directories that are per-machine / vendored and never published.
SKIP_DIRS = {
    ".git",
    "external",
    ".beads",
    ".dolt",
    "node_modules",
    "__pycache__",
    ".venv",
}

# Binary / large-artifact extensions we never scan.
SKIP_SUFFIXES = {
    ".gguf",
    ".safetensors",
    ".png",
    ".jpg",
    ".jpeg",
    ".gif",
    ".pdf",
    ".db",
    ".lock",
}

# This script necessarily embeds the forbidden regex literals in its own source.
SELF_PATH = Path(__file__).resolve()


def tracked_files() -> list[str]:
    """Return the list of git-tracked files (respecting the current index)."""
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        capture_output=True,
        check=True,
    )
    return [p for p in result.stdout.decode().split("\0") if p]


def is_scannable(rel: str) -> bool:
    """True if a tracked path should be scanned for leaks."""
    path = Path(rel)
    if path.resolve() == SELF_PATH:
        return False
    if any(part in SKIP_DIRS for part in path.parts):
        return False
    return path.suffix.lower() not in SKIP_SUFFIXES


def scan_file(path: Path) -> list[str]:
    """Return 'file:line: text' findings for leaked absolute paths in one file."""
    findings: list[str] = []
    try:
        text = path.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return findings
    for lineno, line in enumerate(text.splitlines(), start=1):
        for pattern in LEAK_PATTERNS:
            if pattern.search(line):
                findings.append(f"{path}:{lineno}: {line.strip()}")
                break
    return findings


def main(argv: list[str]) -> int:
    if len(argv) > 1:
        targets = argv[1:]
    else:
        targets = [f for f in tracked_files() if is_scannable(f)]

    all_findings: list[str] = []
    for rel in targets:
        path = Path(rel)
        if not path.is_file() or not is_scannable(rel):
            continue
        all_findings.extend(scan_file(path))

    if all_findings:
        print("ERROR: leaked absolute filesystem paths found:\n", file=sys.stderr)
        for finding in all_findings:
            print(f"  {finding}", file=sys.stderr)
        print(
            "\nUse repo-relative paths for in-repo references and ~/... "
            "(home-relative) for paths outside the repo.",
            file=sys.stderr,
        )
        return 1

    print(f"OK: no absolute-path leaks in {len(targets)} scanned file(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
