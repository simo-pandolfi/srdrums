#!/usr/bin/env python3
# srdrums - DIY 1978 Drums
# Copyright (c) 2026 Simone Pandolfi
#
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Keep srdrums and srutils in step (plan 03, D18-A, D25-A).

srdrums takes crates of the srutils repository on GitHub (srui, srparams, srmidi).
While both are being changed, srdrums uses the local copy of srutils through
the `[patch]` block at the end of `Cargo.toml`; when both work, srutils is
committed and pushed, and srdrums points again to GitHub: to the commit (`rev`)
between milestones, to an annotated tag `v0.1.0-dev.N` at a milestone. Every
crate of srutils is taken at the same rev or tag.

Commands (run from anywhere; srutils is looked for next to srdrums):

    python tools/srutils.py status
        Checks, changes nothing: is the [patch] block active, where Cargo.lock
        takes each crate from, does srutils have uncommitted or unpushed work,
        does the rev or tag of Cargo.toml exist on GitHub.

    python tools/srutils.py local
        Activates the [patch] block (srdrums uses ../srutils) and shows
        `cargo tree -i` for each crate.

    python tools/srutils.py pin [--tag v0.1.0-dev.N] [--no-test]
        Requires srutils committed and pushed (and the tag, if given, pushed
        and on srutils' HEAD); runs srutils' tests; then writes the rev of
        srutils' HEAD (or the tag) on every srutils crate in srdrums'
        Cargo.toml, comments the [patch] block out again, updates Cargo.lock
        (`cargo fetch`), checks `cargo tree -i` and runs srdrums' tests. On any
        failure after the edit, Cargo.toml and Cargo.lock are restored. Prints
        the git commands for the commit of srdrums; it does not commit or push.

    python tools/srutils.py add CRATE
        srdrums starts using another crate of srutils: adds it to
        [workspace.dependencies], at the version of the others, and to the
        [patch] block. Does nothing if it is already there.

Options: --srutils PATH (default: the folder of the [patch] paths, else
../srutils), --no-fetch (do not contact GitHub; the remote checks are skipped).
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML = ROOT / "Cargo.toml"
CARGO_LOCK = ROOT / "Cargo.lock"

# `name = { git = "URL", tag = "..." }` or `rev = "..."`, in [workspace.dependencies].
DEP_RE = re.compile(
    r'^(?P<head>(?P<name>[a-z][a-z0-9_-]*)\s*=\s*\{\s*git\s*=\s*"(?P<url>[^"]+)"\s*,\s*)'
    r'(?P<kind>tag|rev)\s*=\s*"(?P<value>[^"]+)"(?P<tail>[ \t]*\}[^\r\n]*)',
    re.M,
)
# The [patch] block: a header and one line per crate, commented out with "# " or
# active. [ \t] instead of \s: a match must not swallow the end of the line.
PATCH_HEAD_RE = re.compile(r'^(?P<c>#[ \t]*)?\[patch\."(?P<url>[^"]+)"\][ \t]*\r?$', re.M)
PATCH_LINE_RE = re.compile(
    r'^(?P<c>#[ \t]*)?(?P<name>[a-z][a-z0-9_-]*)\s*=\s*\{\s*path\s*=\s*"(?P<path>[^"]+)"\s*\}[ \t]*$'
)


class Fail(Exception):
    """A check failed: the message says what to do."""


# ── helpers ──────────────────────────────────────────────────────────────────


def run(cmd, cwd, check=True, quiet=False):
    """Runs `cmd` in `cwd`; returns (exit code, stdout + stderr)."""
    if not quiet:
        print(f"  $ {' '.join(cmd)}   ({cwd.name})")
    try:
        p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, errors="replace")
    except FileNotFoundError:
        raise Fail(f"{cmd[0]} not found: is it on the PATH?")
    out = (p.stdout + p.stderr).strip()
    if check and p.returncode != 0:
        raise Fail(f"`{' '.join(cmd)}` failed in {cwd}:\n{out}")
    return p.returncode, out


def git(repo, *args, check=True):
    return run(["git", *args], repo, check=check, quiet=True)


def read(path):
    # newline="" keeps the line endings as they are.
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


class Manifest:
    """Cargo.toml: the srutils dependencies and the [patch] block."""

    def __init__(self, text):
        self.text = text
        self.head = PATCH_HEAD_RE.search(text)
        if not self.head:
            raise Fail("Cargo.toml: no [patch] block for srutils (see the end of the file).")
        self.url = self.head.group("url")
        self.deps = [m for m in DEP_RE.finditer(text) if m.group("url") == self.url]
        if not self.deps:
            raise Fail(f'Cargo.toml: no `name = {{ git = "{self.url}", tag|rev = "..." }}` line.')
        # The [patch] lines: the lines right after the header that match,
        # as (offset in text, raw line, match).
        self.lines = []
        offset = self.head.end()
        rest = text[offset:]
        nl = rest.find("\n")
        offset += nl + 1 if nl >= 0 else len(rest)
        for raw in text[offset:].splitlines(keepends=True):
            m = PATCH_LINE_RE.match(raw.rstrip("\r\n"))
            if not m:
                break
            self.lines.append((offset, raw, m))
            offset += len(raw)

        names = sorted(d.group("name") for d in self.deps)
        patched = sorted(m.group("name") for _, _, m in self.lines)
        if names != patched:
            raise Fail(f"Cargo.toml: srutils crates {names} but [patch] lines for {patched}: fix them by hand.")
        values = {(d.group("kind"), d.group("value")) for d in self.deps}
        if len(values) != 1:
            raise Fail(f"Cargo.toml: the srutils crates are at different versions {sorted(values)}: fix them by hand.")
        (self.kind, self.value), = values
        states = {bool(self.head.group("c"))} | {bool(m.group("c")) for _, _, m in self.lines}
        if len(states) != 1:
            raise Fail("Cargo.toml: the [patch] block is half commented out: fix it by hand.")

    @property
    def names(self):
        return [d.group("name") for d in self.deps]

    @property
    def patch_active(self):
        return not self.head.group("c")

    def srutils_dir(self, override):
        if override:
            return Path(override).resolve()
        # ../srutils/srui -> ../srutils
        return (ROOT / self.lines[0][2].group("path")).resolve().parent

    def with_patch(self, active):
        """The text with the [patch] block active or commented out."""
        def fix(line, c):
            body = line[len(c or ""):]
            return body if active else "# " + body
        text = self.text
        # From the end, so the offsets stay valid.
        for offset, raw, m in reversed(self.lines):
            text = text[:offset] + fix(raw, m.group("c")) + text[offset + len(raw):]
        h = self.head
        return text[:h.start()] + fix(h.group(0), h.group("c")) + text[h.end():]

    def with_version(self, text, kind, value):
        """`text` with every srutils crate at `kind` = `value`."""
        def sub(m):
            if m.group("url") != self.url:
                return m.group(0)
            return f'{m.group("head")}{kind} = "{value}"{m.group("tail")}'
        return DEP_RE.sub(sub, text)


def manifest():
    return Manifest(read(CARGO_TOML))


def lock_source(name):
    """(found, source) of `name` in Cargo.lock: source None for a local path."""
    if not CARGO_LOCK.exists():
        return False, None
    text = read(CARGO_LOCK)
    for block in text.split("[[package]]"):
        if re.search(rf'^name = "{re.escape(name)}"\s*$', block, re.M):
            m = re.search(r'^source = "([^"]+)"', block, re.M)
            return True, m.group(1) if m else None
    return False, None


def fetch(repo):
    code, out = git(repo, "fetch", "--quiet", "--tags", "origin", check=False)
    if code != 0:
        print(f"  ! git fetch failed: remote checks skipped.\n    {out}")
        return False
    return True


def upstream(repo):
    code, out = git(repo, "rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}", check=False)
    return out if code == 0 else None


def on_remote(repo, commit):
    """The commit is in a remote branch (needs a recent fetch)."""
    _, out = git(repo, "branch", "-r", "--contains", commit, check=False)
    return bool(out.strip())


def tag_commit(repo, tag, remote):
    """Commit of `tag`, locally or on origin; None if missing."""
    if remote:
        _, out = git(repo, "ls-remote", "origin", f"refs/tags/{tag}^{{}}", f"refs/tags/{tag}", check=False)
        lines = out.splitlines()
        peeled = [l.split()[0] for l in lines if l.endswith("^{}")]
        plain = [l.split()[0] for l in lines if not l.endswith("^{}")]
        return (peeled or plain or [None])[0]
    code, out = git(repo, "rev-list", "-n", "1", tag, check=False)
    return out if code == 0 else None


def tree(names):
    """`cargo tree -i` of each crate; returns the outputs joined."""
    outs = []
    for name in names:
        _, out = run(["cargo", "tree", "-i", name, "--depth", "0"], ROOT)
        print(out)
        outs.append(out)
    return outs


# ── commands ─────────────────────────────────────────────────────────────────


def cmd_status(args):
    problems = 0
    m = manifest()
    repo = m.srutils_dir(args.srutils)
    print(f"srdrums: {ROOT}")
    print(f"srutils: {repo}")
    print(f"Cargo.toml: {', '.join(m.names)} at {m.kind} = {m.value}")
    print(f"[patch] block: {'ACTIVE (local copy)' if m.patch_active else 'commented out (GitHub)'}")

    for name in m.names:
        found, source = lock_source(name)
        if not found:
            print(f"Cargo.lock: no {name} (run cargo fetch)")
            continue
        print(f"Cargo.lock: {name} from {'a local path' if source is None else source}")
        if m.patch_active != (source is None):
            print(f"  ! Cargo.lock does not match the [patch] block for {name}: run `cargo fetch`.")
            problems += 1
        elif source and f"{m.kind}={m.value}" not in source:
            print(f"  ! Cargo.lock does not take {name} at {m.kind}={m.value}: run `cargo fetch`.")
            problems += 1

    if not (repo / ".git").exists():
        print("  ! srutils is not a git repository next to srdrums (use --srutils PATH).")
        return 1
    _, dirty = git(repo, "status", "--porcelain")
    _, head_commit = git(repo, "rev-parse", "HEAD")
    _, branch = git(repo, "rev-parse", "--abbrev-ref", "HEAD")
    print(f"srutils: branch {branch}, HEAD {head_commit[:12]}")
    if dirty:
        print("  ! srutils has uncommitted changes:")
        print("    " + dirty.replace("\n", "\n    "))
        problems += 1
    remote = not args.no_fetch and fetch(repo)
    if remote:
        up = upstream(repo)
        if up is None:
            print("  ! srutils' branch has no upstream: git push -u origin " + branch)
            problems += 1
        else:
            _, ahead = git(repo, "rev-list", "--count", f"{up}..HEAD")
            if ahead != "0":
                print(f"  ! srutils has {ahead} commit(s) not pushed: git push")
                problems += 1
        if m.kind == "rev":
            if not on_remote(repo, m.value):
                print(f"  ! rev {m.value[:12]} of Cargo.toml is not on GitHub.")
                problems += 1
        elif tag_commit(repo, m.value, remote=True) is None:
            print(f"  ! tag {m.value} of Cargo.toml is not on GitHub: git push origin {m.value}")
            problems += 1

    _, mine = git(ROOT, "status", "--porcelain")
    print(f"srdrums: {'uncommitted changes' if mine else 'clean'}")
    print("OK" if problems == 0 else f"{problems} problem(s)")
    return 0 if problems == 0 else 1


def cmd_local(args):
    m = manifest()
    for _, _, line in m.lines:
        path = (ROOT / line.group("path")).resolve()
        if not (path / "Cargo.toml").exists():
            raise Fail(f"{path} not found: is srutils next to srdrums?")
    if m.patch_active:
        print("[patch] block already active.")
    else:
        write(CARGO_TOML, m.with_patch(True))
        print("[patch] block activated: srdrums uses the local srutils.")
    if any("srutils.git" in out for out in tree(m.names)):
        raise Fail("cargo still takes a crate from GitHub: check the [patch] paths.")
    print("Do not commit srdrums while the block is active: finish with `pin`.")
    return 0


def cmd_add(args):
    m = manifest()
    if args.crate in m.names:
        print(f"{args.crate} is already in Cargo.toml.")
        return 0
    if not (m.srutils_dir(args.srutils) / args.crate / "Cargo.toml").exists():
        raise Fail(f"srutils has no crate {args.crate}: is its patch applied?")
    # After the last line of each group, with the same line ending. The [patch]
    # block is at the end of the file: first that one, so the offsets stay valid.
    offset, raw, line = m.lines[-1]
    end = offset + len(raw)
    eol = "\r\n" if "\r\n" in m.text else "\n"
    path = line.group("path").rsplit("/", 1)[0] + "/" + args.crate
    new = f'{line.group("c") or ""}{args.crate} = {{ path = "{path}" }}{eol}'
    gap = "" if raw.endswith("\n") else eol
    text = m.text[:end] + gap + new + m.text[end:]
    dep = m.deps[-1]
    new = f'{eol}{args.crate} = {{ git = "{m.url}", {m.kind} = "{m.value}" }}'
    text = text[:dep.end()] + new + text[dep.end():]
    Manifest(text)
    write(CARGO_TOML, text)
    print(f"{args.crate} added to Cargo.toml at {m.kind} = {m.value} and to the [patch] block.")
    if not m.patch_active:
        print("If that version of srutils does not have it yet: python tools/srutils.py local")
    return 0


def cmd_pin(args):
    m = manifest()
    repo = m.srutils_dir(args.srutils)
    if not (repo / ".git").exists():
        raise Fail(f"{repo} is not a git repository (use --srutils PATH).")

    # ── srutils: committed, pushed, tested ──
    print("srutils checks:")
    _, dirty = git(repo, "status", "--porcelain")
    if dirty:
        raise Fail("srutils has uncommitted changes: commit them first.\n    " + dirty.replace("\n", "\n    "))
    _, commit = git(repo, "rev-parse", "HEAD")
    if args.no_fetch:
        print("  ! --no-fetch: not checking that srutils is on GitHub.")
    else:
        if not fetch(repo):
            raise Fail("cannot reach GitHub: retry, or use --no-fetch at your own risk.")
        if not on_remote(repo, commit):
            raise Fail(f"srutils HEAD {commit[:12]} is not on GitHub: git push (in srutils).")
    if args.tag:
        tagged = tag_commit(repo, args.tag, remote=not args.no_fetch)
        if tagged is None:
            raise Fail(
                f"tag {args.tag} missing. In srutils:\n"
                f'    git tag -a {args.tag} -m "..."\n    git push origin {args.tag}'
            )
        if tagged != commit:
            raise Fail(f"tag {args.tag} is on {tagged[:12]}, not on srutils HEAD {commit[:12]}.")
        if git(repo, "cat-file", "-t", args.tag, check=False)[1] != "tag":
            raise Fail(f"tag {args.tag} is lightweight: use an annotated tag (git tag -a).")
    print(f"  srutils HEAD {commit[:12]} committed{'' if args.no_fetch else ' and on GitHub'}.")
    if not args.no_test:
        run(["cargo", "test", "--workspace"], repo)
        print("  srutils tests passed.")

    # ── srdrums: point to GitHub ──
    kind, value = ("tag", args.tag) if args.tag else ("rev", commit)
    old_text = m.text
    new_text = m.with_version(m.with_patch(False), kind, value)
    old_lock = read(CARGO_LOCK) if CARGO_LOCK.exists() else None
    write(CARGO_TOML, new_text)
    print(f"srdrums: {', '.join(m.names)} at {kind} = {value}, [patch] block commented out.")
    try:
        # `cargo fetch` resolves the new source and updates only the srutils
        # crates in Cargo.lock (`cargo update -p` cannot: the lock may still
        # name the local copy, a different source).
        run(["cargo", "fetch"], ROOT)
        for out in tree(m.names):
            if f"{kind}={value}" not in out:
                raise Fail("cargo tree does not show the srutils crates from GitHub at the expected version.")
        if not args.no_test:
            run(["cargo", "test", "--workspace"], ROOT)
            print("  srdrums tests passed.")
    except Fail:
        write(CARGO_TOML, old_text)
        if old_lock is None:
            CARGO_LOCK.unlink(missing_ok=True)
        else:
            write(CARGO_LOCK, old_lock)
        print("Restored Cargo.toml and Cargo.lock as they were.")
        raise

    print("\nNow, in srdrums (after the checks by hand, e.g. Cakewalk):")
    print("    git add -A")
    print("    git status")
    print(f'    git commit -m "srutils {value if args.tag else value[:12]}"')
    if args.tag:
        print(f'    git tag -a {args.tag} -m "srdrums with srutils {args.tag}"')
        print(f"    git push && git push origin {args.tag}")
    else:
        print("    git push")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--srutils", help="srutils folder (default: from the [patch] paths)")
    parser.add_argument("--no-fetch", action="store_true", help="do not contact GitHub")
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("status", help="checks, changes nothing")
    sub.add_parser("local", help="use the local srutils")
    a = sub.add_parser("add", help="use another crate of srutils")
    a.add_argument("crate", help="name of the crate, e.g. srmidi")
    p = sub.add_parser("pin", help="point srdrums to srutils on GitHub")
    p.add_argument("--tag", help="annotated tag of a milestone, e.g. v0.1.0-dev.2")
    p.add_argument("--no-test", action="store_true", help="skip the cargo tests")
    args = parser.parse_args()
    try:
        return {"status": cmd_status, "local": cmd_local, "add": cmd_add, "pin": cmd_pin}[args.command](args)
    except Fail as e:
        print(f"\nSTOP: {e}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
