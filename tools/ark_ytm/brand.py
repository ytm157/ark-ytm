"""Apply the Windows fork identity to a disposable build tree, never to upstream files."""
from datetime import datetime, timezone
from pathlib import Path
import os
import re
import shutil
import sys
import uuid

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "crates/app"
SRC = APP / "src"
REPO = "ytm157/ark-ytm"
UPSTREAM_CLSID = "8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340"
CLSID = "6FC553D2-CA03-418D-B1B2-45AD9713B1C4"
SETUP_ID = "4C5C0B95-3ECA-469F-90C1-CDF94B97CFC5"
WINDOWS_IDS = {
    UPSTREAM_CLSID: CLSID,
    "3593FF9D-559F-4CAF-98F5-21A310C846D4": SETUP_ID,
    "Koimsurai.Arke": "ytm157.ark-ytm",
    "Koimsurai/Arke": REPO,
}


def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")


def patch(path, replacements):
    text = path.read_text(encoding="utf-8")
    for old, new in replacements.items():
        if old not in text:
            raise RuntimeError(f"Upstream changed {path.name}: expected {old!r}")
        text = text.replace(old, new)
    write(path, text)


def rust_guid(value):
    digits = uuid.UUID(value).hex.upper()
    return "0x" + "_".join(digits[n:n+4] for n in range(0, 32, 4))


def windows_ids(text):
    for old, new in WINDOWS_IDS.items():
        text = text.replace(old, new)
    return text


# Only literals, including backslash-continued lines. Do not rename Rust identifiers,
# serde keys, crate names, resource input paths, or the on-disk tag format.
RUST_TEXT = re.compile(r'//[^\n]*|\br(#*)"(?s:.*?)"\1|"(?:[^"\\\n]|\\[\s\S])*"')
DISPLAY = re.compile(r'\bArke\b|Arke(?=Window|Tray|DeviceNotify|ClipboardOwner|FolderVisit|ShellMenuOwner|ShellWindow|OverlayNotices)')
FILES = re.compile(
    r'\barke(?=\.exe\b|\.old\.log\b|\.log\b| --| check listing| bench |: |'
    r'-(?:indexd|index-refollow|tar|flatten|instance|clipboard|list|teracopy|extract|move|new|part|writable|bench|update|'
    r'portable|test|api|\d|\{))'
)


def rust_literal(match):
    s = match.group()
    if s.startswith("//") or "assets/brand/" in s:
        return s
    # Preserve mixed-case Windows path fixtures for case-insensitive comparisons.
    s = s.replace("ARKE.EXE", "ARK-YTM.EXE").replace("\\ARKE\\", "\\ARK-YTM\\")
    s = re.sub(r'\\arke(?=\\|")', r'\\ark-ytm', s)
    s = windows_ids(s).replace("ArkeDialog", "ArkYtmDialog")
    s = DISPLAY.sub("ark-ytm", s)
    return FILES.sub("ark-ytm", s)


def prepare():
    if os.getenv("ARK_YTM_BUILD_COPY") != "1":
        sys.exit("Use a disposable checkout with ARK_YTM_BUILD_COPY=1")
    # Cargo caches genicon across checkouts. The compile-time manifest path
    # can point at a previous tree. Both build entry points run at the root.
    patch(ROOT / "tools/genicon/src/main.rs", {
        'Path::new(env!("CARGO_MANIFEST_DIR")).join("../../': 'Path::new(".").join("',
    })
    # Do not let an old generator silently ship the tracked upstream images.
    for name in ("arke.ico", "arke-32.png", "arke-96.png"):
        (APP / "assets/brand" / name).unlink()
    for icon in ("arke.svg", "arke-small.svg"):
        shutil.copyfile(Path(__file__).with_name("icon.svg"), APP / "assets/brand" / icon)
    patch(APP / "arke.rc", {'"Arke contributors"': '"ytm157"', '"Arke"': '"ark-ytm"',
                            '"arke"': '"ark-ytm"', '"arke.exe"': '"ark-ytm.exe"'})
    patch(SRC / "build_info.rs", {"Koimsurai/Arke": REPO,
          '"Copyright (C) 2026 Koimsurai"': '"Copyright (C) 2026 Koimsurai · Modified fork by ytm157, '
          + datetime.now(timezone.utc).date().isoformat() + '"'})
    patch(SRC / "workspace/report_page.rs", {
        "let repo = build_info::RELEASES_REPO;": f'let repo = "{REPO}";',
        "service@koimsurai.com": f"https://github.com/{REPO}/issues",
        't!("report.email", address = SUPPORT_EMAIL).into_owned()': "SUPPORT_EMAIL.to_owned()",
        "Arke's download (updates itself)": "ark-ytm (manual download or local build)",
    })
    patch(SRC / "cli.rs", {'"arke ': '"ark-ytm '})
    patch(SRC / "platform/windows/pipe.rs", {r"\pipe\arke{profile}": r"\pipe\ark-ytm{profile}"})
    # The COM server takes a numeric GUID, while the registry and Inno Setup use text.
    patch(SRC / "platform/windows/folder_com.rs", {rust_guid(UPSTREAM_CLSID): rust_guid(CLSID)})
    patch(ROOT / "crates/core/src/folder_handler.rs", {
        'stem == "arke"': 'stem == "ark-ytm"',
        'stem.starts_with("arke-")': 'stem.starts_with("ark-ytm-")',
    })
    patch(SRC / "uninstall.rs", {
        'stem.starts_with("arke")': '(stem == "ark-ytm" || stem.starts_with("ark-ytm-"))',
    })
    patch(SRC / "update.rs", {"scoop update arke": "scoop update ark-ytm",
                              "scoop uninstall arke": "scoop uninstall ark-ytm",
                              'strip_prefix("arke-")': 'strip_prefix("ark-ytm-")'})
    patch(ROOT / "crates/indexd/src/proto.rs", {'"ArkeIndex"': '"ark-ytm-index"'})
    patch(ROOT / "crates/remote/src/creds.rs", {'"arke:files.example.com"': '"ARK-YTM:files.example.com"'})

    paths = [ROOT / "third_party/gpui-pre-windows/src/window.rs"]
    for package in ("app", "platform", "core", "remote", "indexd", "ui"):
        paths.extend((ROOT / "crates" / package / "src").rglob("*.rs"))
    for path in paths:
        if "linux" in path.parts or path.name in ("linux.rs", "build_info.rs"):
            continue
        text = path.read_text(encoding="utf-8")
        if "arke" not in text.lower() and UPSTREAM_CLSID not in text and "3593FF9D" not in text:
            continue
        body = RUST_TEXT.sub(rust_literal, text)
        if path == SRC / "workspace.rs":
            # GPUI turns the actions' doc comments into runtime descriptions.
            body = re.sub(r"(?m)^(\s*///[^\n]*)", lambda m: DISPLAY.sub("ark-ytm", m[0]), body)
        if body != text:
            write(path, body)

    # Negative cases must keep the upstream spelling after the other test fixtures change.
    patch(ROOT / "crates/core/src/folder_handler.rs", {
        '"ark-ytm.exe",\n            "ark-ytm.exe",': '"ark-ytm.exe",\n            "ARK-YTM.EXE",',
        '"fm.exe",': '"fm.exe", "arke.exe", "arke-0.15.2.exe",',
    })
    patch(ROOT / "crates/remote/src/creds.rs", {
        'assert!(!is_arke_target("Ark"));': 'assert!(!is_arke_target("Ark"));\n'
        '        assert!(!is_arke_target("Arke:sftp://bob@nas.local:22"));',
    })

    installer = ROOT / "installer/arke.iss"
    script = windows_ids(installer.read_text(encoding="utf-8"))
    script = script.replace("Arke contributors", "ytm157").replace("Arke", "ark-ytm")
    script = re.sub(r"\barke\b(?!\.ico)", "ark-ytm", script)
    write(installer, script)

    for path in (ROOT / "crates").glob("*/locales/*.yml"):
        text = path.read_text(encoding="utf-8")
        # Leave message keys alone and keep GitHub support links on the fork.
        body = "".join(windows_ids(line).replace("Arke", "ark-ytm").replace("arke.exe", "ark-ytm.exe")
                       if line.startswith(" ") else line for line in text.splitlines(keepends=True))
        if body != text:
            write(path, body)
    for path in ROOT.glob("CHANGELOG*.md"):
        # Rebrand the in-app notes, preserving upstream issue links and historical originals.
        text = path.read_text(encoding="utf-8")
        write(path, re.sub(r"(?<!/)\bArke\b", "ark-ytm", text).replace("arke.exe", "ark-ytm.exe"))


if __name__ == "__main__":
    prepare()
