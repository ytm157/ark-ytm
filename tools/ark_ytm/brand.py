"""Apply the fork identity in a disposable Windows build checkout only."""
from datetime import datetime, timezone
from pathlib import Path
import os
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "crates/app"
SRC = APP / "src"
PLATFORM = ROOT / "crates/platform/src"
REPO = "ytm157/ark-ytm"


def patch(path, replacements):
    text = path.read_text(encoding="utf-8")
    for old, new in replacements.items():
        if old not in text:
            raise RuntimeError(f"Upstream changed {path.name}: expected {old!r}")
        text = text.replace(old, new)
    path.write_text(text, encoding="utf-8", newline="\r\n")


def prepare():
    if os.getenv("ARK_YTM_BUILD_COPY") != "1":
        sys.exit("Use a disposable checkout with ARK_YTM_BUILD_COPY=1")
    for icon in ("arke.svg", "arke-small.svg"):
        shutil.copyfile(Path(__file__).with_name("icon.svg"), APP / "assets/brand" / icon)
    patch(APP / "arke.rc", {'"Arke contributors"': '"ytm157"', '"Arke"': '"ark-ytm"',
                            '"arke"': '"ark-ytm"', '"arke.exe"': '"ark-ytm.exe"'})
    patch(SRC / "build_info.rs", {"Koimsurai/Arke": REPO,
          "Copyright (C) 2026 Koimsurai": "Copyright (C) 2026 Koimsurai · Modified fork by ytm157, "
          + datetime.now(timezone.utc).date().isoformat()})
    patch(SRC / "workspace/report_page.rs", {
        "let repo = build_info::RELEASES_REPO;": f'let repo = "{REPO}";',
        "service@koimsurai.com": f"https://github.com/{REPO}/issues",
        't!("report.email", address = SUPPORT_EMAIL).into_owned()': "SUPPORT_EMAIL.to_owned()",
    })
    patch(SRC / "workspace/pages.rs", {' - Arke"': ' - ark-ytm"', '"Arke"': '"ark-ytm"'})
    for path in ("app_windows.rs", "explorer/navigation.rs", "workspace/settings_panel/about.rs",
                 "workspace/settings_panel/appearance.rs", "workspace/welcome/page.rs"):
        patch(SRC / path, {'"Arke"': '"ark-ytm"'})
    patch(SRC / "platform/windows.rs", {"Arke.lnk": "ark-ytm.lnk"})
    patch(SRC / "platform/windows/pipe.rs", {r"\pipe\arke{profile}": r"\pipe\ark-ytm{profile}"})
    patch(PLATFORM / "paths.rs", {'"Arke"': '"ark-ytm"'})
    patch(PLATFORM / "windows/app_id.rs", {"Koimsurai.Arke": "ytm157.ark-ytm", '"Arke"': '"ark-ytm"'})
    patch(PLATFORM / "windows/tray.rs", {'"Arke"': '"ark-ytm"'})
    patch(ROOT / "crates/core/src/folder_handler.rs",
          {"8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340": "6FC553D2-CA03-418D-B1B2-45AD9713B1C4"})
    patch(SRC / "uninstall.rs", {"Koimsurai.Arke": "ytm157.ark-ytm", "Arke.lnk": "ark-ytm.lnk",
          '"Arke"': '"ark-ytm"', '"arke"': '"ark-ytm"', "arke.exe": "ark-ytm.exe",
          "\\Arke\\": "\\ark-ytm\\", "\\arke\\": "\\ark-ytm\\"})
    patch(SRC / "update.rs", {"scoop update arke": "scoop update ark-ytm",
                              "scoop uninstall arke": "scoop uninstall ark-ytm"})
    for path in (APP / "locales").glob("*.yml"):
        text = path.read_text(encoding="utf-8")
        # Leave message keys alone and keep GitHub support links on the fork.
        body = "".join(line.replace("Koimsurai/Arke", REPO).replace("Arke", "ark-ytm")
                       .replace("arke.exe", "ark-ytm.exe") if line.startswith(" ") else line
                       for line in text.splitlines(keepends=True))
        if body != text:
            path.write_text(body, encoding="utf-8", newline="\r\n")


if __name__ == "__main__":
    prepare()
