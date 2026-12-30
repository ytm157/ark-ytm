"""Plan a tested upstream merge and generate the Scoop manifest from the shipped ZIP."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

REPO = "ytm157/ark-ytm"
UPSTREAM = "https://github.com/Koimsurai/Arke.git"
MANIFEST = Path("bucket/ark-ytm.json")
VERSION = r"(?:0|[1-9]\d{0,4})"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def parts(value, size):
    if not re.fullmatch(r"\.".join([VERSION] * size), value):
        raise ValueError(f"Unexpected version: {value!r}")
    numbers = tuple(map(int, value.split(".")))
    if max(numbers) > 65535:
        raise ValueError("Windows version component overflow")
    return numbers


def output(name, value):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
        print(f"{name}={value}", file=stream)


def published_version():
    previous = json.loads(MANIFEST.read_text(encoding="utf-8"))["version"] if MANIFEST.exists() else "0.0.0.0"
    return parts(previous, 4)


def verify_version(version):
    cargo = Path("Cargo.toml").read_text(encoding="utf-8")
    package = cargo.split("[workspace.package]", 1)[1].split("\n[", 1)[0]
    if not re.search(r'^version\s*=\s*"' + re.escape(version) + r'"\s*$', package, re.M):
        raise ValueError("Workspace version and upstream release do not match")


def plan_tag(tag):
    if not tag.startswith("ark-v"):
        raise ValueError("Expected ark-vMAJOR.MINOR.PATCH.REVISION")
    version = tag[5:]
    numbers = parts(version, 4)
    if not numbers[-1] or numbers <= published_version():
        raise ValueError("Expected a new release with a positive revision")
    verify_version(version.rsplit(".", 1)[0])
    head = git("rev-parse", "HEAD")
    tagged = git("rev-parse", f"refs/tags/{tag}^{{commit}}")
    if head != tagged or head != git("rev-parse", "refs/remotes/origin/main"):
        raise ValueError("Tag the current main commit to publish")
    output("sha", head)
    output("version", version)


def plan(tag):
    if not tag.startswith("v"):
        raise ValueError("Expected an upstream stable release tag")
    version = tag[1:]
    current = parts(version, 3)
    old = published_version()
    if current == old[:3]:
        print(f"No new upstream stable release ({tag})")
        return
    if current < old[:3]:
        raise ValueError("Refusing to downgrade the fork")
    base = git("rev-parse", "HEAD")
    git("fetch", "--no-tags", UPSTREAM, "refs/tags/" + tag)
    upstream = git("rev-parse", "FETCH_HEAD^{commit}")
    if git("merge-base", "HEAD", upstream) != upstream:
        # Import source changes only. New upstream workflows must be reviewed separately.
        merge = subprocess.run(["git", "merge", "--no-ff", "--no-commit", upstream])
        if merge.returncode not in (0, 1) or not Path(".git/MERGE_HEAD").exists():
            raise RuntimeError("Cannot merge upstream")
        git("restore", "--source=HEAD", "--worktree", "--staged", "--", ".github/workflows")
        conflicts = git("diff", "--name-only", "--diff-filter=U")
        if conflicts:
            raise RuntimeError("Resolve upstream conflicts before releasing:\n" + conflicts)
        git("commit", "-m", f"Merge upstream Arke {tag}")
    verify_version(version)
    head = git("rev-parse", "HEAD")
    # A prior run may have uploaded its ZIP but failed to update the bucket.
    revisions = [0]
    for existing in git("tag", "-l", f"ark-v{version}.*").splitlines():
        revisions.append(parts(existing[5:], 4)[-1])
    number = f"{version}.{max(revisions) + 1}"
    parts(number, 4)
    if head != base:
        git("bundle", "create", "merge.bundle", "HEAD", "^" + base)
        output("merged", "yes")
    output("sha", head)
    output("version", number)
    print(f"Building ark-ytm {number} from {head}")


def manifest(version, archive):
    parts(version, 4)
    name = f"ark-ytm-{version}-x64.zip"
    if archive.name != name or not archive.stat().st_size:
        raise ValueError("Missing release archive")
    sha = hashlib.sha256(archive.read_bytes()).hexdigest()
    home = "https://github.com/" + REPO
    data = {
        "version": version,
        "description": "Windows file manager with virtual folders. Independent fork based on Arke.",
        "homepage": home,
        "license": "AGPL-3.0-only",
        "architecture": {"64bit": {
            "url": f"{home}/releases/download/ark-v{version}/{name}",
            "hash": sha,
        }},
        "bin": "ark-ytm.exe",
        "shortcuts": [["ark-ytm.exe", "ark-ytm"]],
        "persist": "data",
        "pre_install": [
            r'$profilePath = "$env:APPDATA\ark-ytm\settings.json"',
            r'if (!$global -and (Test-Path -LiteralPath $profilePath -PathType Leaf) -and !(Test-Path -LiteralPath "$persist_dir\data")) {',
            # Both the marker and a persisted data directory would disable Windows shell integration.
            r'    Rename-Item -LiteralPath "$dir\portable" -NewName "portable.disabled"',
            r'    $manifest.persist = $null',
            r'}',
        ],
        "pre_uninstall": [
            r'if ($cmd -eq "uninstall" -and !(Test-Path -LiteralPath "$dir\portable") -and !(Test-Path -LiteralPath "$dir\data")) {',
            r'    foreach ($arg in "--quit", "--restore-explorer") {',
            r'        $proc = Start-Process -FilePath "$dir\ark-ytm.exe" -ArgumentList $arg -WindowStyle Hidden -Wait -PassThru',
            r'        if ($proc.ExitCode -ne 0) { throw "ark-ytm $arg failed" }',
            r'    }',
            r'}',
        ],
    }
    MANIFEST.parent.mkdir(exist_ok=True)
    MANIFEST.write_text(json.dumps(data, indent=4) + "\n", encoding="utf-8")
    archive.with_suffix(".zip.sha256").write_text(f"{sha}  {name}\n", encoding="ascii")


if __name__ == "__main__":
    if sys.argv[1] == "plan":
        plan(sys.argv[2])
    elif sys.argv[1] == "tag":
        plan_tag(sys.argv[2])
    elif sys.argv[1] == "manifest":
        manifest(sys.argv[2], Path(sys.argv[3]))
    else:
        sys.exit("Expected plan, tag or manifest")
