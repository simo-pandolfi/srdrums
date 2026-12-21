#!/usr/bin/env python3
# srdrums - DIY 1978 Drums
# Copyright (c) 2026 Simone Pandolfi
#
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Write THIRD-PARTY-LICENSES.md: the licenses of the crates in the programs.

    python tools/licenses.py

Needs cargo-about (`cargo install cargo-about --locked --features cli`). It
reads Cargo.lock with every feature of srdrums-tui, which contains the plugin
and the standalone, for Windows x86-64 (about.toml), and adds the notices of
srwdf's ATTRIBUTION.md. Run it before every release and commit the result;
the file goes into the release archive next to the programs.
"""

import json
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "THIRD-PARTY-LICENSES.md"


def run(args: list[str]) -> str:
    try:
        return subprocess.run(
            args, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8"
        ).stdout
    except FileNotFoundError:
        sys.exit(f"{args[0]} not found")
    except subprocess.CalledProcessError as e:
        sys.exit(f"{' '.join(args)} failed:\n{e.stderr}")


def about() -> dict:
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "about.json"
        run([
            "cargo", "about", "generate", "--format", "json", "--all-features", "--locked",
            "-m", "tui/Cargo.toml", "-c", "about.toml", "-o", str(out),
        ])
        return json.loads(out.read_text(encoding="utf-8"))


def attribution() -> tuple[str, str]:
    meta = json.loads(run(["cargo", "metadata", "--format-version", "1", "--locked"]))
    for p in meta["packages"]:
        if p["name"] == "srwdf":
            path = Path(p["manifest_path"]).parent / "ATTRIBUTION.md"
            if not path.is_file():
                sys.exit(f"srwdf {p['version']}: no ATTRIBUTION.md at {path}")
            return p["version"], path.read_text(encoding="utf-8")
    sys.exit("srwdf is not a dependency")


def main() -> None:
    data = about()
    version, notices = attribution()
    own = {c["package"]["name"] for c in data["crates"] if c["package"].get("source") is None}
    lines = [
        "# Third-party licenses",
        "",
        "DIY 1978 Drums (the CLAP and VST3 plugin, `srdrums-app`, `srdrums-tui`) contains the crates listed here.",
        "Written by `tools/licenses.py` (cargo-about) from `Cargo.lock`, for Windows x86-64; do not edit by hand.",
        "A crate with a choice of licenses is listed under one of them.",
        "",
        "| License | Crates |",
        "|---|---|",
    ]
    for name, count in sorted(
        Counter(
            lic["name"]
            for lic in data["licenses"]
            for u in lic["used_by"]
            if u["crate"]["name"] not in own
        ).items(),
        key=lambda x: (-x[1], x[0]),
    ):
        lines.append(f"| {name} | {count} |")
    lines += ["", f"## Notices of srwdf {version}", ""]
    body = notices.strip().splitlines()
    if body and body[0].startswith("# "):
        body = body[1:]
    while body and not body[0].strip():
        body = body[1:]
    # One level down, under the heading above.
    lines += [("#" + l if l.startswith("#") else l) for l in body]
    lines += ["", "## License texts", ""]
    for lic in data["licenses"]:
        users = sorted(
            {f"{u['crate']['name']} {u['crate']['version']}" for u in lic["used_by"]}
            - {f"{c['package']['name']} {c['package']['version']}" for c in data["crates"]
               if c["package"]["name"] in own}
        )
        if not users:
            continue
        lines += [f"### {lic['name']}", "", "Used by: " + ", ".join(users) + ".", "", "```",
                  lic["text"].replace("```", "'''").rstrip(), "```", ""]
    text = "\n".join(lines).replace("\r\n", "\n").replace("\r", "\n")
    OUT.write_text(text.rstrip() + "\n", encoding="utf-8", newline="\n")
    print(f"{OUT.name}: {len(data['crates']) - len(own)} crates")


if __name__ == "__main__":
    main()
