#!/usr/bin/env python3
# srdrums - DIY 1978 Drums
# Copyright (c) 2026 Simone Pandolfi
"""Keep srdrums and srutils in step (plan 03, D18-A, D25-A).

srdrums takes `srui` from the srutils repository on GitHub. While both are
being changed, srdrums uses the local copy of srutils through the `[patch]`
block at the end of `Cargo.toml`; when both work, srutils is committed and
pushed, and srdrums points again to GitHub: to the commit (`rev`) between
milestones, to an annotated tag `v0.1.0-dev.N` at a milestone.

Commands (run from anywhere; srutils is looked for next to srdrums):

    python tools/srutils.py status
        Checks, changes nothing: is the [patch] block active, where Cargo.lock
        takes srui from, does srutils have uncommitted or unpushed work, does
        the rev or tag of Cargo.toml exist on GitHub.

    python tools/srutils.py local
        Activates the [patch] block (srdrums uses ../srutils/srui) and shows
        `cargo tree -i srui`.

    python tools/srutils.py pin [--tag v0.1.0-dev.N] [--no-test]
        Requires srutils committed and pushed (and the tag, if given, pushed
        and on srutils' HEAD); runs srutils' tests; then writes the rev of
        srutils' HEAD (or the tag) in srdrums' Cargo.toml, comments the [patch]
        block out again, updates Cargo.lock (`cargo fetch`), checks `cargo tree
        -i srui` and runs srdrums' tests. On any failure after the edit, Cargo.toml
        and Cargo.lock are restored. Prints the git commands for the commit of
        srdrums; it does not commit or push.

Options: --srutils PATH (default: the folder of the [patch] path, else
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

# `srui = { git = "URL", tag = "..." }` or `rev = "..."`, in [workspace.dependencies].
DEP_RE = re.compile(
    r'^(?P<head>srui\s*=\s*\{\s*git\s*=\s*"(?P<url>[^"]+)"\s*,\s*)'
    r'(?P<kind>tag|rev)\s*=\s*"(?P<value>[^"]+)"(?P<tail>\s*\}.*)$',
    re.M,
)
# The [patch] block: two lines, commented out with "# " or active.
PATCH_HEAD_RE = re.compile(r'^(?P<c>#\s*)?\[patch\."(?P<url>[^"]+)"\]\s*$', re.M)
PATCH_LINE_RE = re.compile(r'^(?P<c>#\s*)?srui\s*=\s*\{\s*path\s*=\s*"(?P<path>[^"]+)"\s*\}\s*$', re.M)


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
    # newline="" keeps the line endings as they are (LF, .gitattributes).
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def manifest():
    """Cargo.toml text, the srui dependency and the [patch] block."""
    text = read(CARGO_TOML)
    dep = DEP_RE.search(text)
    head = PATCH_HEAD_RE.search(text)
    line = PATCH_LINE_RE.search(text)
    if not dep:
        raise Fail('Cargo.toml: no `srui = { git = "...", tag|rev = "..." }` line.')
    if not head or not line:
        raise Fail("Cargo.toml: no [patch] block for srui (see the end of the file).")
    if head.group("url") != dep.group("url"):
        raise Fail(f"Cargo.toml: the [patch] URL {head.group('url')} differs from the dependency's {dep.group('url')}.")
    if bool(head.group("c")) != bool(line.group("c")):
        raise Fail("Cargo.toml: the two lines of the [patch] block are half commented out: fix them by hand.")
    return text, dep, head, line


def patch_active(head):
    return not head.group("c")


def set_patch(text, active):
    """The text with the [patch] block active or commented out."""
    def fix(m):
        body = m.group(0)[len(m.group("c") or ""):]
        return body if active else "# " + body
    text = PATCH_HEAD_RE.sub(fix, text, count=1)
    return PATCH_LINE_RE.sub(fix, text, count=1)


def srutils_dir(line, override):
    if override:
        return Path(override).resolve()
    # ../srutils/srui -> ../srutils
    return (ROOT / line.group("path")).resolve().parent


def lock_source():
    """`source` of srui in Cargo.lock: a git URL, or None for a path (local copy)."""
    text = read(CARGO_LOCK)
    for block in text.split("[[package]]"):
        if re.search(r'^name = "srui"\s*$', block, re.M):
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


# ── commands ─────────────────────────────────────────────────────────────────


def cmd_status(args):
    problems = 0
    text, dep, head, line = manifest()
    repo = srutils_dir(line, args.srutils)
    print(f"srdrums: {ROOT}")
    print(f"srutils: {repo}")
    print(f"Cargo.toml: srui {dep.group('kind')} = {dep.group('value')}")
    print(f"[patch] block: {'ACTIVE (local copy)' if patch_active(head) else 'commented out (GitHub)'}")

    found, source = lock_source()
    if not found:
        print("Cargo.lock: no srui (run cargo build)")
    elif source is None:
        print("Cargo.lock: srui from a local path")
    else:
        print(f"Cargo.lock: srui from {source}")
    if found and patch_active(head) != (source is None):
        print("  ! Cargo.lock does not match the [patch] block: run `cargo fetch`.")
        problems += 1
    if found and source and not patch_active(head):
        expected = f"{dep.group('kind')}={dep.group('value')}"
        if expected not in source:
            print(f"  ! Cargo.lock does not take srui at {expected}: run `cargo fetch`.")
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
        if dep.group("kind") == "rev":
            if not on_remote(repo, dep.group("value")):
                print(f"  ! rev {dep.group('value')[:12]} of Cargo.toml is not on GitHub.")
                problems += 1
        else:
            if tag_commit(repo, dep.group("value"), remote=True) is None:
                print(f"  ! tag {dep.group('value')} of Cargo.toml is not on GitHub: git push origin {dep.group('value')}")
                problems += 1

    _, mine = git(ROOT, "status", "--porcelain")
    print(f"srdrums: {'uncommitted changes' if mine else 'clean'}")
    print("OK" if problems == 0 else f"{problems} problem(s)")
    return 0 if problems == 0 else 1


def cmd_local(args):
    text, dep, head, line = manifest()
    repo = srutils_dir(line, args.srutils)
    if not (repo / "srui" / "Cargo.toml").exists():
        raise Fail(f"{repo / 'srui'} not found: is srutils next to srdrums?")
    if patch_active(head):
        print("[patch] block already active.")
    else:
        write(CARGO_TOML, set_patch(text, True))
        print("[patch] block activated: srdrums uses the local srutils.")
    _, out = run(["cargo", "tree", "-i", "srui", "--depth", "0"], ROOT)
    print(out)
    if "srutils.git" in out:
        raise Fail("cargo still takes srui from GitHub: check the [patch] path.")
    print("Do not commit srdrums while the block is active: finish with `pin`.")
    return 0


def cmd_pin(args):
    text, dep, head, line = manifest()
    repo = srutils_dir(line, args.srutils)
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
    new_text = DEP_RE.sub(lambda m: f'{m.group("head")}{kind} = "{value}"{m.group("tail")}', text, count=1)
    new_text = set_patch(new_text, False)
    old_lock = read(CARGO_LOCK)
    write(CARGO_TOML, new_text)
    print(f"srdrums: srui {kind} = {value}, [patch] block commented out.")
    try:
        # `cargo fetch` resolves the new source and updates only srui in
        # Cargo.lock (`cargo update -p srui` cannot: the lock still names the
        # local copy, a different source).
        run(["cargo", "fetch"], ROOT)
        _, out = run(["cargo", "tree", "-i", "srui", "--depth", "0"], ROOT)
        print(out)
        if f"{kind}={value}" not in out and value[:12] not in out:
            raise Fail("cargo tree does not show srui from GitHub at the expected version.")
        if not args.no_test:
            run(["cargo", "test", "--workspace"], ROOT)
            print("  srdrums tests passed.")
    except Fail:
        write(CARGO_TOML, text)
        write(CARGO_LOCK, old_lock)
        print("Restored Cargo.toml and Cargo.lock as they were.")
        raise

    print("\nNow, in srdrums (after the checks by hand, e.g. Cakewalk):")
    print("    git add -A")
    print("    git status")
    print(f'    git commit -m "srui from srutils {value if args.tag else value[:12]}"')
    if args.tag:
        print(f'    git tag -a {args.tag} -m "srdrums with srui from srutils {args.tag}"')
        print(f"    git push && git push origin {args.tag}")
    else:
        print("    git push")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--srutils", help="srutils folder (default: from the [patch] path)")
    parser.add_argument("--no-fetch", action="store_true", help="do not contact GitHub")
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("status", help="checks, changes nothing")
    sub.add_parser("local", help="use the local srutils")
    p = sub.add_parser("pin", help="point srdrums to srutils on GitHub")
    p.add_argument("--tag", help="annotated tag of a milestone, e.g. v0.1.0-dev.2")
    p.add_argument("--no-test", action="store_true", help="skip the cargo tests")
    args = parser.parse_args()
    try:
        return {"status": cmd_status, "local": cmd_local, "pin": cmd_pin}[args.command](args)
    except Fail as e:
        print(f"\nSTOP: {e}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
