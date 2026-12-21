#!/usr/bin/env python3
# srdrums - DIY 1978 Drums
# Copyright (c) 2026 Simone Pandolfi
#
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Build the release archive of DIY 1978 Drums for Windows x86-64.

    python tools/release.py

Stops at the first problem. In order: the working tree is committed; the
tests pass; THIRD-PARTY-LICENSES.md is up to date (tools/licenses.py does not
change it); the plugin bundles (without the `standalone` feature) and the two
programs are built in release; then
target/release-archive/DIY-1978-Drums-VERSION-windows-x64.zip holds them
with the licenses, the README, the CHANGELOG and the example files. It does
not tag and does not upload anything.
"""

import json
import subprocess
import sys
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "DIY 1978 Drums"
EXE = ".exe" if sys.platform == "win32" else ""
DOCS = [
    "README.md",
    "CHANGELOG.md",
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "THIRD-PARTY-LICENSES.md",
    "midi_cc.example.toml",
    "note_map.example.toml",
    "rhythms.example.toml",
]


def run(*args: str) -> None:
    print(">", " ".join(args), flush=True)
    if subprocess.run(args, cwd=ROOT).returncode != 0:
        sys.exit(f"failed: {' '.join(args)}")


def output(*args: str) -> str:
    return subprocess.run(
        args, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout


def main() -> None:
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"][
        "package"
    ]["version"]
    if output("git", "status", "--porcelain").strip():
        sys.exit("the working tree has changes: commit them first")
    run("cargo", "test", "--workspace")
    run(sys.executable, "tools/licenses.py")
    if output("git", "status", "--porcelain").strip():
        sys.exit("THIRD-PARTY-LICENSES.md changed: check it and commit it")
    run("cargo", "run", "--package", "xtask", "--release", "--", "bundle", "srdrums", "--release")
    run("cargo", "build", "--release", "-p", "srdrums", "--features", "standalone",
        "--bin", "srdrums-app")
    run("cargo", "build", "--release", "-p", "srdrums-tui")

    target = Path(json.loads(output("cargo", "metadata", "--format-version", "1", "--no-deps"))[
        "target_directory"])
    bundled = target / "bundled"
    files: list[tuple[Path, str]] = []
    for bundle in (bundled / f"{NAME}.vst3", bundled / f"{NAME}.clap"):
        if not bundle.exists():
            sys.exit(f"missing {bundle}")
        if bundle.is_dir():
            files += [(p, str(p.relative_to(bundled))) for p in sorted(bundle.rglob("*")) if p.is_file()]
        else:
            files.append((bundle, bundle.name))
    for exe in ("srdrums-app", "srdrums-tui"):
        path = target / "release" / f"{exe}{EXE}"
        if not path.is_file():
            sys.exit(f"missing {path}")
        files.append((path, path.name))
    for doc in DOCS:
        path = ROOT / doc
        if not path.is_file():
            sys.exit(f"missing {doc}")
        files.append((path, doc))

    top = f"{NAME} {version}"
    out_dir = target / "release-archive"
    out_dir.mkdir(parents=True, exist_ok=True)
    archive = out_dir / f"DIY-1978-Drums-{version}-windows-x64.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for path, name in files:
            z.write(path, f"{top}/{name}")
    print(f"{archive}: {len(files)} files")


if __name__ == "__main__":
    main()
