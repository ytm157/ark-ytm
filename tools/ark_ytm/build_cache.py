"""Bound stale debug artifacts of this workspace in a potentially shared Cargo target."""
from collections import defaultdict
from contextlib import ExitStack
import os
from pathlib import Path
import re
import shutil
import stat
import sys

GIB = 1024 ** 3
BUDGET = 6 * GIB


def ordinary(path):
    """Do not descend through symlinks or Windows junctions, including on Python 3.10."""
    info = path.lstat()
    return not (stat.S_ISLNK(info.st_mode) or
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def artifacts(debug, packages):
    # Only known workspace crates. Never traverse deps, user data, the executable, third-party
    # dependencies or generic names shared between workspaces (e.g. build_script_build).
    crates = {p.replace("-", "_") for p in packages}
    incremental = debug / "incremental"
    if incremental.is_dir() and ordinary(incremental):
        for folder in incremental.iterdir():
            name, _, suffix = folder.name.rpartition("-")
            if name not in crates or not re.fullmatch("[a-z0-9]{13}", suffix):
                continue
            if not ordinary(folder) or not folder.is_dir():
                continue
            sessions = list(folder.iterdir())
            if not sessions or any(not s.name.startswith("s-") or s.name.endswith("-working")
                                   for s in sessions):
                continue
            yield (name, "incremental"), folder
    build = debug / "build"
    if build.is_dir() and ordinary(build):
        for package in packages:
            parent = build / package
            if not parent.is_dir() or not ordinary(parent):
                continue
            for folder in parent.iterdir():
                if not re.fullmatch("[0-9a-f]{16}", folder.name) or not ordinary(folder):
                    continue
                fp = folder / "fingerprint"
                if not fp.is_dir() or not ordinary(fp):
                    continue
                markers = list(fp.glob("*.json"))
                if len(markers) == 1 and markers[0].stem.startswith(("lib-", "test-lib-", "bin-")):
                    yield (package, markers[0].stem), folder


def plan(debug, packages, budget):
    groups = defaultdict(list)
    total = 0
    for group, folder in artifacts(debug, packages):
        if folder.resolve() != folder or not folder.is_relative_to(debug):
            continue
        size = 0
        modified = folder.stat().st_mtime_ns
        for item in folder.rglob("*"):
            if not ordinary(item):
                break
            info = item.stat()
            modified = max(modified, info.st_mtime_ns)
            size += info.st_size
        else:
            total += size
            groups[group].append((modified, folder, size))

    # Preserve the latest incremental variants (app, test harness and check) and the
    # newest build of each target kind. The active set can itself exceed the budget.
    candidates = []
    for (_, kind), items in groups.items():
        keep = 3 if kind == "incremental" else 1
        candidates.extend(sorted(items, reverse=True)[keep:])
    for _, folder, size in sorted(candidates):
        if total <= budget:
            break
        yield folder
        total -= size


def trim(target, packages, budget=BUDGET):
    if sys.platform != "win32":
        return
    import msvcrt

    debug = target.resolve() / "debug"
    try:
        if not debug.is_dir() or not ordinary(debug):
            return
        # Match Cargo's exclusive byte locks. Never wait for another build or create
        # missing locks on a layout we do not recognize. Closing the files unlocks them.
        with ExitStack() as stack:
            for name in (".cargo-build-lock", ".cargo-artifact-lock"):
                path = debug / name
                if not path.is_file() or not ordinary(path):
                    return
                lock = stack.enter_context(path.open("r+b"))
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            for folder in plan(debug, packages, budget):
                if folder.resolve() == folder and folder.is_relative_to(debug) and ordinary(folder):
                    print("Removing stale Cargo cache:", folder)
                    shutil.rmtree(folder)
    except OSError as error:
        print("Skipping cache cleanup:", error, file=sys.stderr)
