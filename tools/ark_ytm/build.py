"""Build the Windows fork from the working tree, including local edits."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]


def snapshot(dest):
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT,
    )
    for name in files.split(b"\0"):
        if not name:
            continue
        path = Path(os.fsdecode(name))
        # Cargo merges parent configuration. Loading the same rustflags twice
        # invalidates the dependency cache when the target is inside the checkout.
        if path.parts[0] == ".cargo" and dest.is_relative_to(ROOT):
            continue
        if path.parts[0] not in ("crates", "third_party", "tools", "installer", "packaging",
                                 ".cargo", ".changeset", ".github") and len(path.parts) != 1:
            continue
        source = ROOT / path
        if source.is_file() and not source.is_symlink():
            (dest / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, dest / path)


def cargo_workspace():
    # Ask in the original checkout, before creating the temporary branded snapshot.
    # This honors both CARGO_TARGET_DIR and user/workspace Cargo configuration.
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"], cwd=ROOT,
    )
    workspace = json.loads(metadata)
    packages = {p["name"] for p in workspace["packages"] if p["name"].startswith("arke-")}
    return Path(workspace["target_directory"]).resolve(), packages


def publish(candidate, exe):
    # A just-verified Windows executable may still be mapped briefly after --version exits.
    for attempt in range(21):
        try:
            candidate.replace(exe)
            return
        except PermissionError as error:
            if getattr(error, "winerror", None) != 32 or attempt == 20:
                raise
            time.sleep(0.25)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--test", action="store_true", help="also run Windows identity tests")
    args = parser.parse_args()
    target, packages = cargo_workspace()
    target.mkdir(exist_ok=True, parents=True)
    commit = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, text=True).strip()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), ARK_YTM_BUILD_COPY="1",
               ARKE_COMMIT=commit, ARKE_CHANNEL="dev", ARKE_RELEASES_REPO="")
    env.pop("ARKE_VERSION", None)  # Local builds use the workspace version.
    with tempfile.TemporaryDirectory(prefix="ark-ytm-", dir=target) as folder:
        src = Path(folder)
        snapshot(src)

        def run(*command):
            subprocess.run(command, cwd=src, env=env, check=True)

        run(sys.executable, "tools/ark_ytm/brand.py")
        # GPUI's debug renderer loads HLSL at window creation, after this
        # temporary tree is gone. Keep shader live reload on the real sources.
        if not args.release:
            gpui = Path("third_party/gpui-pre-windows")
            env["ARK_YTM_GPUI_SOURCE"] = str(ROOT / gpui)
            renderer = src / gpui / "src/directx_renderer.rs"
            code = renderer.read_text(encoding="utf-8")
            if 'env!("CARGO_MANIFEST_DIR")' not in code:
                raise RuntimeError("Review upstream GPUI debug shader loading")
            renderer.write_text(code.replace('env!("CARGO_MANIFEST_DIR")', 'env!("ARK_YTM_GPUI_SOURCE")'),
                                encoding="utf-8", newline="\n")
        run("cargo", "run", "--locked", "-p", "genicon")
        if args.test:
            run(sys.executable, "tools/ark_ytm/check.py", "--test")
        run("cargo", "build", "--locked", "--bin", "arke", *(["--release"] if args.release else []))
        out = target / ("release" if args.release else "debug")
        exe = out / "ark-ytm.exe"
        # Only replace the last good build after the new executable passes.
        candidate = src / "ark-ytm.exe"
        (out / "arke.exe").replace(candidate)
        run(sys.executable, "tools/ark_ytm/check.py", str(candidate))
        publish(candidate, exe)
    if not args.release:
        from build_cache import trim
        trim(target, packages)
    print(exe)


if __name__ == "__main__":
    main()
