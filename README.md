# Thrum Studio

Unified, project-local studio workspace for [Thrum](https://github.com/thrum-engine/thrum), uniting the engine, the
[World Builder](https://github.com/thrum-engine/thrum-world-builder) creation toolchain, verified drop-in
[Thrum Assets](https://github.com/thrum-engine/thrum-assets), and on-demand [Showcases](https://github.com/thrum-engine/thrum-showcases)
in one checkout.

See [VISION.md](VISION.md) for the studio's north star and boundaries, and [AGENTS.md](AGENTS.md) for the complete
agent and tooling guide.

## Repositories in This Ecosystem

| Component | Path in Studio | Repository |
| --- | --- | --- |
| Engine & Game SDK | `engine/` (submodule, `main`) | [`thrum-engine/thrum`](https://github.com/thrum-engine/thrum) |
| Landscapes & Character/Building Authoring | `world-builder/` (submodule, `main`, Git LFS) | [`thrum-engine/thrum-world-builder`](https://github.com/thrum-engine/thrum-world-builder) |
| Verified 3D Botanical & Prop Kits | `assets/` (submodule, `main`, Git LFS) | [`thrum-engine/thrum-assets`](https://github.com/thrum-engine/thrum-assets) |
| AAA SDK Showcases (mounted on demand) | `projects/showcases/` (gitignored) | [`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases) |
| Organization Profile | — | [`thrum-engine/.github`](https://github.com/thrum-engine/.github) |

## Quickstart (Engineers)

```sh
git clone --recursive https://github.com/thrum-engine/thrum-studio.git
cd thrum-studio
./ws setup
./ws status
```

What `./ws setup` does:
1. Initializes/updates all submodules (`git submodule update --init --recursive`) and verifies Git LFS objects are
   materialized in `assets/` and `world-builder/`.
2. Safely attaches `engine/`, `world-builder/`, and `assets/` to branch `main` at their pinned `HEAD` commits (failing
   loudly rather than force-resetting if local `main` diverged or dirty edits block checkout).
3. Sets `git config core.hooksPath .githooks` to activate the detached-HEAD and pointer-bump guardrail.
4. Syncs all 13 project-local skill symlinks into `.agents/skills/` and `.claude/skills/`.
5. Creates the gitignored `projects/` directory and builds `thrum-cli` into gitignored `engine/target/debug/thrum` if
   `thrum` is not already installed (skip compilation with `./ws setup --no-build`).

Mount [`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases) on demand into `projects/showcases/`:

```sh
./ws checkout showcases
```

## AI Agent Onboarding (Project-Local, Zero Global Pollution)

Launch Claude Code, Codex, or Antigravity directly from the `thrum-studio/` directory:

- **Instructions:** [`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md) (`@AGENTS.md`).
- **Project-local skills:** `.agents/skills/` and `.claude/skills/` contain 13 relative symlinks (2 from
  `engine/.agents/skills/` and 11 from `world-builder/skills/`). Refresh anytime with `./ws sync-skills`.
- **Project-local MCP (`thrum mcp`):** [`.mcp.json`](.mcp.json), [`.claude/settings.json`](.claude/settings.json), and
  [`.codex/config.toml`](.codex/config.toml) configure the `thrum` MCP server via `./ws mcp`, which locates the real
  `thrum` binary and `os.execv`s `thrum mcp` with stdio untouched.
- **Zero global edits:** Studio setup makes zero modifications to `~/.claude/`, `~/.codex/`, `~/.gemini/`, or the
  passive `~/.thrum/` depot.

## Submodule Pinning & Guardrails

`.gitmodules` configures all three submodules with `branch = main` and `ignore = dirty`, so active edits inside
`engine/`, `world-builder/`, or `assets/` stay isolated to their own repositories.

- Check root, submodule, `projects/*`, and skill health (inspecting each submodule's real working tree directly):
  ```sh
  ./ws status
  ```
- When you have committed and pushed new work on `main` inside a submodule and want `thrum-studio` to point to it:
  ```sh
  ./ws pin
  THRUM_WS_PIN=1 git commit -m "pin submodule revisions"
  ```
  `.githooks/pre-commit` blocks accidental submodule gitlink commits unless `THRUM_WS_PIN=1` is set, the submodule is
  on `main` (not detached `HEAD`), and the staged commit is already on `origin/main` (unless `THRUM_WS_ALLOW_UNPUSHED=1`).

## `thrum_projects.py` & `THRUM_GAMES` / `THRUM_ASSETS`

Inside `engine/`, [`scripts/thrum_projects.py`](engine/scripts/thrum_projects.py) locates `thrum-projects/<name>`
relative to `git rev-parse --git-common-dir`. Because `engine/` is a submodule here, `--git-common-dir` resolves to
`.git/modules/engine`, which makes `thrum_projects.folder` point to `.git/thrum-projects/<name>` instead of a folder
beside `thrum-studio/`.

`thrum-studio` handles this cleanly on the studio side without modifying `thrum-engine/thrum`: place games/showcases
under `projects/` and run:

```sh
eval "$(./ws env)"
```

`./ws env` exports `THRUM_GAMES` (honored by `engine/scripts/game_gate.py`), `THRUM_ASSETS` (honored by
`world-builder/landscapes/`), and prepends `engine/target/{release,debug}` to `PATH` when `thrum` is not installed
globally.
