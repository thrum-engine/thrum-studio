#!/usr/bin/env python3
"""Workspace helper (`./ws`) for thrum-studio.

Manages the three pinned submodules (`engine/`, `world-builder/`, `assets/`),
project-local skills (`.agents/skills/`, `.claude/skills/`), gitignored
`projects/` checkouts (`thrum-showcases`, etc.), submodule-safe environment
variables (`./ws env`), and `thrum mcp` stdio pass-through (`./ws mcp`).
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
SUBMODULES = ("engine", "world-builder", "assets")
LFS_SUBMODULES = ("assets", "world-builder")


def run_git(repo: Path, *args: str, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "--no-optional-locks", "-C", str(repo), *args],
        text=True,
        capture_output=capture,
        check=check,
    )


def git_output(repo: Path, *args: str) -> tuple[int, str, str]:
    proc = run_git(repo, *args, check=False, capture=True)
    return proc.returncode, proc.stdout.strip(), proc.stderr.strip()


def resolve_thrum_bin() -> str | None:
    env_bin = os.environ.get("THRUM_BIN")
    if env_bin:
        p = Path(env_bin).expanduser()
        if p.is_file() and os.access(p, os.X_OK):
            return str(p)

    on_path = shutil.which("thrum")
    if on_path:
        return on_path

    for candidate in (
        ROOT / "engine" / "target" / "release" / "thrum",
        ROOT / "engine" / "target" / "debug" / "thrum",
        Path.home() / ".thrum" / "programs" / "bin" / "thrum",
    ):
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return str(candidate)

    return None


def attach_submodule_to_main(name: str) -> None:
    submod = ROOT / name
    if not submod.is_dir():
        raise RuntimeError(f"submodule '{name}' is missing at {submod}; run git submodule update --init --recursive")

    rc, branch, _ = git_output(submod, "symbolic-ref", "--quiet", "--short", "HEAD")
    if rc == 0:
        if branch == "main":
            print(f"  [ok] {name}: already on branch 'main'")
            return
        raise RuntimeError(
            f"submodule '{name}' is on branch '{branch}' instead of 'main'.\n"
            f"Switch cleanly with: git -C {name} checkout main"
        )

    rc_head, head_sha, err = git_output(submod, "rev-parse", "HEAD")
    if rc_head != 0:
        raise RuntimeError(f"submodule '{name}' failed to resolve HEAD: {err}")

    rc_dirty, dirty_out, _ = git_output(submod, "status", "--porcelain")
    rc_main, main_sha, _ = git_output(submod, "rev-parse", "--verify", "--quiet", "refs/heads/main")
    rc_origin, _out, _ = git_output(submod, "rev-parse", "--verify", "--quiet", "refs/remotes/origin/main")

    if rc_main == 0:
        if main_sha != head_sha:
            raise RuntimeError(
                f"submodule '{name}' has DETACHED HEAD ({head_sha[:12]}) while local 'main' points to {main_sha[:12]}.\n"
                "Refusing to force-reset with `-B`.\n"
                f"Inspect and resolve manually:\n"
                f"  git -C {name} log --oneline -n 5 main HEAD\n"
                f"  git -C {name} branch -f main HEAD && git -C {name} checkout main   # align main to pinned HEAD\n"
                f"  # or: git -C {name} checkout main                               # move to existing local main"
            )
        if rc_dirty == 0 and dirty_out:
            # Even though main == head_sha, fail loudly if dirty edits exist so unexpected work isn't obscured.
            lines = len(dirty_out.splitlines())
            raise RuntimeError(
                f"submodule '{name}' has DETACHED HEAD and {lines} dirty working-tree change(s); "
                f"refusing automatic branch checkout.\n"
                f"Inspect `git -C {name} status` and run `git -C {name} checkout main` when ready."
            )
        proc = run_git(submod, "checkout", "main", check=False, capture=True)
        if proc.returncode != 0:
            raise RuntimeError(
                f"submodule '{name}' failed to attach to 'main': {proc.stderr.strip()}\n"
                f"Resolve dirty edits or conflicts inside {name}/ before retrying."
            )
        if rc_origin == 0:
            rc_up, _, _ = git_output(submod, "rev-parse", "--abbrev-ref", "--symbolic-full-name", "main@{upstream}")
            if rc_up != 0:
                run_git(submod, "branch", "--set-upstream-to=origin/main", "main", check=False)
        print(f"  [ok] {name}: attached detached HEAD {head_sha[:12]} to existing 'main'")
        return

    if rc_dirty == 0 and dirty_out:
        lines = len(dirty_out.splitlines())
        raise RuntimeError(
            f"submodule '{name}' has DETACHED HEAD and {lines} dirty working-tree change(s); "
            f"refusing automatic branch creation.\n"
            f"Inspect `git -C {name} status` and run `git -C {name} checkout -b main` when ready."
        )

    proc = run_git(submod, "checkout", "-b", "main", check=False, capture=True)
    if proc.returncode != 0:
        raise RuntimeError(
            f"submodule '{name}' failed to create branch 'main' at {head_sha[:12]}: {proc.stderr.strip()}"
        )
    if rc_origin == 0:
        run_git(submod, "branch", "--set-upstream-to=origin/main", "main", check=False)
    print(f"  [ok] {name}: created and attached 'main' at pinned {head_sha[:12]}")


def ensure_lfs_materialized(name: str) -> None:
    submod = ROOT / name
    if not shutil.which("git-lfs"):
        print(f"  [warn] git-lfs not found on PATH; skipping LFS check for {name}")
        return
    rc, out, err = git_output(submod, "lfs", "ls-files")
    if rc != 0:
        print(f"  [warn] git -C {name} lfs ls-files failed: {err}")
        return
    lines = [line for line in out.splitlines() if line.strip()]
    missing = [line for line in lines if " - " in line]
    if missing:
        print(f"  [lfs] pulling {len(missing)} unmaterialized LFS object(s) in {name}/...")
        run_git(submod, "lfs", "pull", capture=False)
        rc2, out2, _ = git_output(submod, "lfs", "ls-files")
        still_missing = [line for line in out2.splitlines() if " - " in line]
        if still_missing:
            raise RuntimeError(f"LFS pull incomplete in {name}/: {len(still_missing)} pointer(s) remain")
        print(f"  [ok] {name}: all {len(lines)} LFS file(s) materialized")
    else:
        print(f"  [ok] {name}: all {len(lines)} LFS file(s) materialized")


def discover_skills() -> dict[str, tuple[str, Path]]:
    """Return mapping skill_name -> (source_label, absolute_source_dir)."""
    sources = [
        ("engine", ROOT / "engine" / ".agents" / "skills"),
        ("world-builder", ROOT / "world-builder" / "skills"),
    ]
    found: dict[str, tuple[str, Path]] = {}
    for label, base in sources:
        if not base.is_dir():
            continue
        for entry in sorted(base.iterdir(), key=lambda p: p.name):
            if entry.name.startswith(".") or not entry.is_dir():
                continue
            if not (entry / "SKILL.md").is_file():
                continue
            if entry.name in found:
                prev_label, _ = found[entry.name]
                raise RuntimeError(
                    f"duplicate skill name '{entry.name}' in {prev_label} and {label}"
                )
            found[entry.name] = (label, entry)
    return found


def sync_skills(quiet: bool = False) -> int:
    discovered = discover_skills()
    agents_dir = ROOT / ".agents" / "skills"
    claude_dir = ROOT / ".claude" / "skills"
    agents_dir.mkdir(parents=True, exist_ok=True)
    claude_dir.mkdir(parents=True, exist_ok=True)

    # Clean broken or orphaned symlinks
    for target_dir in (agents_dir, claude_dir):
        for entry in list(target_dir.iterdir()):
            if entry.is_symlink():
                if entry.name not in discovered or not entry.exists():
                    entry.unlink()

    engine_count = 0
    wb_count = 0
    for name, (label, src_dir) in discovered.items():
        if label == "engine":
            rel_agent_target = Path("..") / ".." / "engine" / ".agents" / "skills" / name
            engine_count += 1
        else:
            rel_agent_target = Path("..") / ".." / "world-builder" / "skills" / name
            wb_count += 1

        agent_link = agents_dir / name
        if agent_link.is_symlink():
            if os.readlink(agent_link) != str(rel_agent_target):
                agent_link.unlink()
                agent_link.symlink_to(rel_agent_target)
        elif agent_link.exists():
            raise RuntimeError(f"non-symlink entry blocks {agent_link}")
        else:
            agent_link.symlink_to(rel_agent_target)

        rel_claude_target = Path("..") / ".." / ".agents" / "skills" / name
        claude_link = claude_dir / name
        if claude_link.is_symlink():
            if os.readlink(claude_link) != str(rel_claude_target):
                claude_link.unlink()
                claude_link.symlink_to(rel_claude_target)
        elif claude_link.exists():
            raise RuntimeError(f"non-symlink entry blocks {claude_link}")
        else:
            claude_link.symlink_to(rel_claude_target)

        # Verify resolved SKILL.md
        if not (agent_link / "SKILL.md").is_file() or not (claude_link / "SKILL.md").is_file():
            raise RuntimeError(f"skill '{name}' failed SKILL.md verification after symlinking (source: {src_dir})")

    total = len(discovered)
    if not quiet:
        print(
            f"Synced {total} project-local skill(s) "
            f"({engine_count} engine + {wb_count} world-builder) into .agents/skills/ and .claude/skills/"
        )
    return total


def cmd_setup(args: argparse.Namespace) -> int:
    print("1. Updating submodules...")
    run_git(ROOT, "submodule", "update", "--init", "--recursive", capture=False)

    print("2. Verifying Git LFS assets...")
    for name in LFS_SUBMODULES:
        ensure_lfs_materialized(name)

    print("3. Attaching submodules to 'main'...")
    for name in SUBMODULES:
        attach_submodule_to_main(name)

    print("4. Activating .githooks/ guardrail...")
    run_git(ROOT, "config", "core.hooksPath", ".githooks")
    print("  [ok] core.hooksPath = .githooks")
    subprocess.run([sys.executable, str(ROOT / "world-builder/tools/public_pictures.py"), "install"], check=True)

    print("5. Syncing project-local skills...")
    sync_skills()

    print("6. Ensuring gitignored projects/ slot...")
    (ROOT / "projects").mkdir(exist_ok=True)
    print(f"  [ok] {ROOT / 'projects'}")

    print("7. Checking `thrum` CLI...")
    thrum_bin = resolve_thrum_bin()
    if thrum_bin is None and not args.no_build:
        dev_script = ROOT / "engine" / "dev"
        print("  [build] compiling `thrum-cli` into gitignored engine/target/...")
        subprocess.run([str(dev_script), "cargo", "build", "-p", "thrum-cli"], check=True)
        thrum_bin = resolve_thrum_bin()

    if thrum_bin:
        print(f"  [ok] thrum binary: {thrum_bin}")
    elif args.no_build:
        print("  [skip] thrum binary not built (--no-build); run `./ws setup` without --no-build for `./ws mcp`")
    else:
        raise RuntimeError("failed to locate or build `thrum` binary")

    thrum_home = Path.home() / ".thrum"
    thrum_home_state = "present (kept passive)" if thrum_home.exists() else "absent (kept passive)"
    print(f"8. Host isolation & submodule path notes:")
    print(f"  [info] ~/.thrum/: {thrum_home_state}; zero global agent directories modified.")
    print(
        "  [info] engine/scripts/thrum_projects.py resolves `.git/modules/engine` -> `.git/thrum-projects/` "
        "when `engine/` is a submodule; use `eval \"$(./ws env)\"` (sets THRUM_GAMES and THRUM_ASSETS)."
    )
    return 0


def pinned_gitlinks() -> dict[str, tuple[str | None, str | None]]:
    """Return {submod: (head_tree_sha, index_stage_sha)}."""
    res: dict[str, tuple[str | None, str | None]] = {}
    for name in SUBMODULES:
        rc_tree, tree_out, _ = git_output(ROOT, "ls-tree", "HEAD", name)
        head_sha = tree_out.split()[2] if rc_tree == 0 and len(tree_out.split()) >= 3 else None
        rc_idx, idx_out, _ = git_output(ROOT, "ls-files", "--stage", name)
        idx_sha = idx_out.split()[1] if rc_idx == 0 and len(idx_out.split()) >= 2 else None
        res[name] = (head_sha, idx_sha)
    return res


def repo_row(label: str, path: Path, pinned_head: str | None = None, pinned_idx: str | None = None) -> str:
    if not path.exists():
        return f"  {label:<20} MISSING ({path})"
    rc_b, branch, _ = git_output(path, "symbolic-ref", "--quiet", "--short", "HEAD")
    rc_h, head_sha, _ = git_output(path, "rev-parse", "HEAD")
    short_head = head_sha[:10] if rc_h == 0 else "NO-HEAD"
    branch_str = branch if rc_b == 0 else "DETACHED HEAD"

    rc_d, dirty_out, _ = git_output(path, "status", "--porcelain")
    dirty_count = len([ln for ln in dirty_out.splitlines() if ln.strip()]) if rc_d == 0 else 0

    flags: list[str] = []
    if rc_b != 0:
        flags.append("WARN:DETACHED-HEAD")
    if dirty_count:
        flags.append(f"dirty:{dirty_count}")
    else:
        flags.append("clean")
    if pinned_head and rc_h == 0 and head_sha != pinned_head:
        flags.append(f"UNPINNED(pinned:{pinned_head[:10]})")
    if pinned_idx and pinned_head and pinned_idx != pinned_head:
        flags.append(f"STAGED-PIN({pinned_idx[:10]})")

    return f"  {label:<20} {branch_str:<15} {short_head}  [{', '.join(flags)}]"


def cmd_status(_args: argparse.Namespace) -> int:
    print("thrum-studio workspace status")
    print(repo_row("studio (root)", ROOT))

    pins = pinned_gitlinks()
    print("\nSubmodules (pinned in .gitmodules with ignore = dirty):")
    for name in SUBMODULES:
        head_pin, idx_pin = pins[name]
        print(repo_row(name, ROOT / name, pinned_head=head_pin, pinned_idx=idx_pin))

    projects_dir = ROOT / "projects"
    project_repos = []
    if projects_dir.is_dir():
        for entry in sorted(projects_dir.iterdir(), key=lambda p: p.name):
            if entry.is_dir() and (entry / ".git").exists():
                project_repos.append(entry)
    print("\nProjects (gitignored projects/):")
    if project_repos:
        for repo in project_repos:
            print(repo_row(f"projects/{repo.name}", repo))
    else:
        print("  (none mounted; run `./ws checkout showcases` to mount thrum-showcases)")

    print("\nProject-local skills:")
    try:
        discovered = discover_skills()
    except RuntimeError as exc:
        print(f"  [error] {exc}")
        return 1

    agents_ok = 0
    claude_ok = 0
    broken: list[str] = []
    for name in discovered:
        a_path = ROOT / ".agents" / "skills" / name
        c_path = ROOT / ".claude" / "skills" / name
        if a_path.is_symlink() and (a_path / "SKILL.md").is_file():
            agents_ok += 1
        else:
            broken.append(f".agents/skills/{name}")
        if c_path.is_symlink() and (c_path / "SKILL.md").is_file():
            claude_ok += 1
        else:
            broken.append(f".claude/skills/{name}")

    print(f"  .agents/skills/: {agents_ok}/{len(discovered)} healthy")
    print(f"  .claude/skills/: {claude_ok}/{len(discovered)} healthy")
    if broken:
        print(f"  [warn] broken/missing skill links: {', '.join(broken)} (run `./ws sync-skills`)")

    rc_hook, hook_path, _ = git_output(ROOT, "config", "--get", "core.hooksPath")
    if rc_hook != 0 or hook_path != ".githooks":
        print(f"  [warn] core.hooksPath is '{hook_path or 'unset'}' (expected '.githooks'; run `./ws setup`)")

    leaked_projects = ROOT / ".git" / "thrum-projects"
    if leaked_projects.exists():
        print(
            f"  [warn] {leaked_projects} exists (created by `thrum_projects.py` without `THRUM_GAMES`). "
            "Set `eval \"$(./ws env)\"` or export `THRUM_GAMES`."
        )

    thrum_bin = resolve_thrum_bin()
    print(f"\nthrum CLI: {thrum_bin or 'not built (run `./ws setup`)'}")
    return 0


def cmd_pin(args: argparse.Namespace) -> int:
    targets = [t.rstrip("/") for t in args.submodules] if args.submodules else list(SUBMODULES)
    invalid = [t for t in targets if t not in SUBMODULES]
    if invalid:
        raise RuntimeError(f"unknown submodule(s): {', '.join(invalid)} (valid: {', '.join(SUBMODULES)})")

    if args.commit and not args.message:
        raise RuntimeError("--commit requires -m / --message")

    for name in targets:
        submod = ROOT / name
        rc_b, branch, _ = git_output(submod, "symbolic-ref", "--quiet", "--short", "HEAD")
        if rc_b != 0 or branch != "main":
            state = f"branch '{branch}'" if rc_b == 0 else "DETACHED HEAD"
            raise RuntimeError(
                f"refusing to pin '{name}': currently on {state}, expected 'main'. Run `./ws setup` first."
            )

        rc_d, dirty_out, _ = git_output(submod, "status", "--porcelain")
        if rc_d == 0 and dirty_out and not args.allow_dirty:
            raise RuntimeError(
                f"refusing to pin '{name}': submodule has uncommitted edits ({len(dirty_out.splitlines())} line(s)).\n"
                "Commit/stash inside the submodule first or pass --allow-dirty."
            )

        rc_h, head_sha, _ = git_output(submod, "rev-parse", "HEAD")
        if rc_h != 0:
            raise RuntimeError(f"failed to resolve HEAD in {name}")

        if not args.allow_unpushed:
            rc_o, _, _ = git_output(submod, "rev-parse", "--verify", "--quiet", "refs/remotes/origin/main")
            if rc_o != 0:
                raise RuntimeError(
                    f"refusing to pin '{name}': no 'origin/main' ref found. Fetch origin or pass --allow-unpushed."
                )
            rc_anc, _, _ = git_output(submod, "merge-base", "--is-ancestor", head_sha, "refs/remotes/origin/main")
            if rc_anc != 0:
                raise RuntimeError(
                    f"refusing to pin '{name}': commit {head_sha[:12]} is not on 'origin/main'.\n"
                    f"Push inside {name}/ first or pass --allow-unpushed."
                )

    run_git(ROOT, "add", *targets)
    rc_diff, diff_out, _ = git_output(ROOT, "diff", "--cached", "--", *targets)
    if rc_diff == 0 and diff_out:
        print("Staged submodule pointer changes:")
        print(diff_out)
    else:
        print("Submodule pointers already match HEAD; no gitlink changes staged.")
        return 0

    if args.commit:
        env = os.environ.copy()
        env["THRUM_WS_PIN"] = "1"
        if args.allow_unpushed:
            env["THRUM_WS_ALLOW_UNPUSHED"] = "1"
        subprocess.run(
            ["git", "--no-optional-locks", "-C", str(ROOT), "commit", "-m", args.message],
            env=env,
            check=True,
        )
    else:
        extra = "THRUM_WS_ALLOW_UNPUSHED=1 " if args.allow_unpushed else ""
        print(f"\nNext: THRUM_WS_PIN=1 {extra}git commit -m \"pin submodule revisions\"")
    return 0


def resolve_checkout_target(repo: str, dest: str | None) -> tuple[str, Path]:
    if repo in ("showcases", "thrum-showcases"):
        url = "https://github.com/thrum-engine/thrum-showcases.git"
        rel_dest = Path("projects") / "showcases"
    elif "://" in repo or repo.startswith("git@"):
        url = repo
        slug = repo.rstrip("/").rsplit("/", 1)[-1]
        if slug.endswith(".git"):
            slug = slug[:-4]
        rel_dest = Path("projects") / slug
    else:
        url = f"https://github.com/thrum-engine/{repo}.git"
        rel_dest = Path("projects") / repo

    target = (ROOT / dest) if dest else (ROOT / rel_dest)
    return url, target.resolve()


def cmd_checkout(args: argparse.Namespace) -> int:
    url, target = resolve_checkout_target(args.repo, args.dest)
    target.parent.mkdir(parents=True, exist_ok=True)

    if not target.exists():
        print(f"Cloning {url} (branch main) into {target}...")
        subprocess.run(["git", "clone", "-b", "main", url, str(target)], check=True)
        return 0

    if not (target / ".git").exists():
        if any(target.iterdir()):
            raise RuntimeError(f"destination '{target}' exists and is not a git repository")
        print(f"Cloning {url} (branch main) into {target}...")
        subprocess.run(["git", "clone", "-b", "main", url, str(target)], check=True)
        return 0

    rc_b, branch, _ = git_output(target, "symbolic-ref", "--quiet", "--short", "HEAD")
    rc_h, head_sha, _ = git_output(target, "rev-parse", "HEAD")
    rc_d, dirty_out, _ = git_output(target, "status", "--porcelain")
    dirty_n = len([ln for ln in dirty_out.splitlines() if ln.strip()]) if rc_d == 0 else 0

    if rc_b == 0:
        print(f"Already checked out at {target}: branch '{branch}', HEAD {head_sha[:10]}, dirty={dirty_n}")
        return 0

    # Detached HEAD in existing project checkout: attach to main only if clean & matching
    if dirty_n == 0:
        rc_m, main_sha, _ = git_output(target, "rev-parse", "--verify", "--quiet", "refs/heads/main")
        if rc_m != 0:
            run_git(target, "checkout", "-b", "main")
            print(f"Attached clean detached checkout {target} to new 'main' at {head_sha[:10]}")
            return 0
        if main_sha == head_sha:
            run_git(target, "checkout", "main")
            print(f"Attached clean detached checkout {target} to 'main' at {head_sha[:10]}")
            return 0

    print(
        f"Existing checkout at {target} left untouched (HEAD={head_sha[:10]}, "
        f"branch={'DETACHED' if rc_b != 0 else branch}, dirty={dirty_n})."
    )
    return 0


def cmd_sync_skills(_args: argparse.Namespace) -> int:
    sync_skills(quiet=False)
    return 0


def cmd_env(_args: argparse.Namespace) -> int:
    assets_path = ROOT / "assets"
    thrum_games = ROOT / "projects" / "thrum-games"
    showcases = ROOT / "projects" / "showcases"
    games_path = thrum_games if thrum_games.exists() else showcases

    print(f"export THRUM_ASSETS={shlex.quote(str(assets_path))}")
    print(f"export THRUM_GAMES={shlex.quote(str(games_path))}")

    if not shutil.which("thrum"):
        for candidate in (
            ROOT / "engine" / "target" / "release" / "thrum",
            ROOT / "engine" / "target" / "debug" / "thrum",
        ):
            if candidate.is_file() and os.access(candidate, os.X_OK):
                print(f'export PATH={shlex.quote(str(candidate.parent))}:"$PATH"')
                break
    return 0


def cmd_mcp(_args: argparse.Namespace) -> int:
    thrum_bin = resolve_thrum_bin()
    if thrum_bin is None:
        print(
            "thrum-studio `./ws mcp`: could not locate `thrum` binary "
            "(checked $THRUM_BIN, PATH, engine/target/{release,debug}/thrum, ~/.thrum/programs/bin/thrum).\n"
            "Run `./ws setup` inside thrum-studio first.",
            file=sys.stderr,
        )
        return 1
    os.execv(thrum_bin, [thrum_bin, "mcp"])
    return 1


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="./ws",
        description="Workspace helper for thrum-studio (submodules, skills, projects, env, and MCP pass-through).",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_setup = sub.add_parser("setup", help="Init submodules, pull LFS, attach to main, enable hooks, sync skills, build thrum-cli.")
    p_setup.add_argument("--no-build", action="store_true", help="Skip building thrum-cli when no binary is found.")
    p_setup.set_defaults(func=cmd_setup)

    p_status = sub.add_parser("status", help="Show root, submodule, project, skill, and hook status.")
    p_status.set_defaults(func=cmd_status)

    p_pin = sub.add_parser("pin", help="Stage verified submodule gitlink updates (main branch, clean, pushed).")
    p_pin.add_argument("submodules", nargs="*", help="Submodule(s) to pin (defaults to all 3).")
    p_pin.add_argument("--allow-dirty", action="store_true", help="Allow pinning a submodule with uncommitted edits.")
    p_pin.add_argument("--allow-unpushed", action="store_true", help="Allow pinning a commit not yet on origin/main.")
    p_pin.add_argument("--commit", action="store_true", help="Commit staged gitlink changes with THRUM_WS_PIN=1.")
    p_pin.add_argument("-m", "--message", help="Commit message when --commit is set.")
    p_pin.set_defaults(func=cmd_pin)

    p_checkout = sub.add_parser("checkout", help="Clone or check a repository into gitignored projects/ (e.g. `showcases`).")
    p_checkout.add_argument("repo", help="Repository shortcut (`showcases`), `thrum-engine/<name>` slug, or Git URL.")
    p_checkout.add_argument("dest", nargs="?", help="Optional destination path (defaults to projects/<name>).")
    p_checkout.set_defaults(func=cmd_checkout)

    p_sync = sub.add_parser("sync-skills", help="Sync project-local symlinks into .agents/skills/ and .claude/skills/.")
    p_sync.set_defaults(func=cmd_sync_skills)

    p_env = sub.add_parser("env", help="Print shell exports for THRUM_ASSETS, THRUM_GAMES, and PATH.")
    p_env.set_defaults(func=cmd_env)

    p_mcp = sub.add_parser("mcp", help="Resolve `thrum` binary and `os.execv` `thrum mcp` with stdio untouched.")
    p_mcp.set_defaults(func=cmd_mcp)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        return args.func(args)
    except (RuntimeError, subprocess.CalledProcessError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
