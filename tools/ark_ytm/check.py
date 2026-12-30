"""Checks shared by Windows CI and local builds. Run in the branded copy."""
from pathlib import Path
import struct
import subprocess
import sys
import uuid

from brand import CLSID, ROOT, SETUP_ID, UPSTREAM_CLSID


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def test():
    subprocess.run([
        "cargo", "test", "--locked", "--lib", "-p", "arke-core", "-p", "arke-remote",
        "-p", "arke-indexd", "-p", "arke-app", "-p", "arke-platform", "--no-fail-fast", "--",
        "folder_handler", "folder_com", "creds::", "install::", "cli::tests", "report_page::tests",
        "paths::tests", "app_id::tests", "uninstall::tests", "virtual_folders", "--test-threads=1",
    ], cwd=ROOT, check=True)


def check(exe):
    resources = ROOT / "crates/app/assets/brand"
    icon = (ROOT / "tools/ark_ytm/icon.svg").read_bytes()
    for name in ("arke.svg", "arke-small.svg"):
        require((resources / name).read_bytes() == icon, f"Wrong source for {name}")
    data = exe.read_bytes()
    ico = (resources / "arke.ico").read_bytes()
    sizes = set()
    for i in range(struct.unpack_from("<H", ico, 4)[0]):
        width, _, _, _, _, _, length, start = struct.unpack_from("<BBBBHHII", ico, 6 + 16*i)
        sizes.add(width or 256)
        require(ico[start:start+length] in data, f"Missing app icon at {width or 256}px")
    require(sizes == {16, 20, 24, 32, 40, 48, 64, 96, 128, 256}, f"Wrong icon sizes: {sizes}")
    for size in (32, 96):
        png = (resources / f"arke-{size}.png").read_bytes()
        # The same PNG can occur in the ICO as well as the UI.
        require(data.count(png) > ico.count(png), f"Missing UI image at {size}px")
    for text in ("ytm157.ark-ytm", "ytm157/ark-ytm", "Copyright (C) 2026 Koimsurai",
                 "ark-ytm-index", "ark-ytm:", "ark-ytmWindow", "ark-ytm.log", CLSID, SETUP_ID):
        require(text.encode() in data or text.encode("utf-16le") in data, f"Missing {text}")
    # Windows class names are NUL-terminated UTF-16. Rust may concatenate
    # unrelated enum names (e.g. Arke + Windows + Color) in the UTF-8 data.
    require("ArkeWindow".encode("utf-16le") not in data, "Upstream window class")
    require("ark-ytmWindow\0".encode("utf-16le") in data, "Missing main window class")
    for text in ("Koimsurai.Arke", "ArkeDialog", "ArkeIndex", "Arke is not running",
                 "Arke did not connect", "Arke can't read", "Quits Arke", "another Arke window",
                 "Arke's download", "Open folders in Arke", "arke.exe --api", UPSTREAM_CLSID):
        require(text.encode() not in data and text.encode("utf-16le") not in data, f"Found {text}")
    require(uuid.UUID(UPSTREAM_CLSID).bytes_le not in data, "Upstream COM server GUID")
    version = subprocess.check_output([str(exe.resolve()), "--version"], timeout=20).strip()
    require(version.startswith(b"ark-ytm "), f"Unexpected version output: {version!r}")
    print(version.decode(), "verified Windows identity, 10 ICO sizes and 2 UI images")


if __name__ == "__main__":
    if sys.argv[1] == "--test":
        test()
    else:
        check(Path(sys.argv[1]))
