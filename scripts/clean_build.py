#!/usr/bin/env python3
"""Post-task build cache cleanup (GOV-004).

Cargo never removes stale artefacts, so target/ grows with every build. After a task
this script reports the size of target/, removes the incremental compilation caches
(rebuilt on demand) and, when target/ still exceeds the threshold, runs `cargo clean`.
Run it when no build or app from this checkout is running; afterwards rebuild the
binaries you need (for example `cargo build -p tauros-mcp`).

Stdlib only, Python 3.10+.
"""
from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DEFAULT_MAX_GB = 20.0
GB = 1024 ** 3


def tree_size(path: Path) -> int:
    """Bytes used by regular files under `path` (symlinks not followed, hard links counted once)."""
    seen: set[tuple[int, int]] = set()
    total = 0
    if not path.exists():
        return 0
    for item in path.rglob("*"):
        try:
            st = item.lstat()
        except FileNotFoundError:
            continue
        if not item.is_file() or item.is_symlink() or (st.st_dev, st.st_ino) in seen:
            continue
        seen.add((st.st_dev, st.st_ino))
        total += st.st_size
    return total


def incremental_dirs(target: Path) -> list[Path]:
    """`<profile>/incremental` caches directly under target/ (debug, release, custom profiles)."""
    if not target.is_dir():
        return []
    return sorted(p for p in target.glob("*/incremental") if p.is_dir())


def cargo_clean(target: Path) -> None:
    subprocess.run(["cargo", "clean", "--target-dir", str(target)], cwd=REPO, check=True)


def clean(target: Path, max_bytes: float, full: bool = False, dry_run: bool = False,
          run_cargo_clean=cargo_clean) -> dict:
    """Clean `target`; returns sizes in bytes and the actions taken (or planned on dry run)."""
    before = tree_size(target)
    actions: list[str] = []
    for inc in incremental_dirs(target):
        actions.append(f"remove {inc.relative_to(target)}")
        if not dry_run:
            shutil.rmtree(inc)
    remaining = before if dry_run else tree_size(target)
    if dry_run:
        remaining -= sum(tree_size(inc) for inc in incremental_dirs(target))
    if target.exists() and (full or remaining > max_bytes):
        actions.append("cargo clean")
        if not dry_run:
            run_cargo_clean(target)
        remaining = 0
    return {"before": before, "after": remaining, "actions": actions}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target-dir", type=Path, default=REPO / "target")
    parser.add_argument("--max-gb", type=float, default=DEFAULT_MAX_GB,
                        help=f"run `cargo clean` above this size after removing caches (default {DEFAULT_MAX_GB:g})")
    parser.add_argument("--full", action="store_true", help="always run `cargo clean`")
    parser.add_argument("--dry-run", action="store_true", help="report what would be removed")
    args = parser.parse_args(argv)
    result = clean(args.target_dir, args.max_gb * GB, full=args.full, dry_run=args.dry_run)
    verb = "would free" if args.dry_run else "freed"
    for action in result["actions"]:
        print(("[dry run] " if args.dry_run else "") + action)
    print(f"target/: {result['before'] / GB:.1f} GB -> {result['after'] / GB:.1f} GB "
          f"({verb} {(result['before'] - result['after']) / GB:.1f} GB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
