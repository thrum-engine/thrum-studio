# Thrum Studio

**One checkout for the entire AI-first Thrum game-making stack — uniting the [Thrum](https://github.com/thrum-engine/thrum) engine, [Thrum World Builder](https://github.com/thrum-engine/thrum-world-builder), verified [Thrum Assets](https://github.com/thrum-engine/thrum-assets), and on-demand [Showcases](https://github.com/thrum-engine/thrum-showcases) with project-local AI skills and MCP (zero global dotfile pollution).**

Building AAA-calibre worlds with AI agents spans four disciplines: an engine and SDK, world and character authoring
pipelines, a verified asset library, and playable games. Putting them in one giant monorepo bloats every game with
gigabytes of authoring tools, while leaving them scattered forces fragile manual wiring. **Thrum Studio** solves that
by keeping each repository clean and independent while giving engineers and AI agents (Claude Code, Codex, Antigravity)
**one reproducible recursive checkout** where every tool, skill, MCP server, and local viewer works together out of the
box.

| Engine & Dynamic Weather (`engine/`) | Procedural Landscapes (`world-builder/landscapes/`) | Characters & Buildings (`world-builder/craft/`) | Verified MIT Kits (`assets/`) |
| --- | --- | --- | --- |
| ![Sunset ocean waves and cumulus clouds in Thrum](https://raw.githubusercontent.com/thrum-engine/thrum/main/site/pictures/coast-1600.webp) | ![Golden sunset mist above a forested river bend](https://media.githubusercontent.com/media/thrum-engine/thrum-world-builder/main/landscapes/docs/images/river-bend.png) | ![Real-time smiling character portrait](https://raw.githubusercontent.com/thrum-engine/thrum-world-builder/main/craft/docs/images/orla-smile.jpg) | ![Western redcedar 6-panel macro inspection sheet](https://media.githubusercontent.com/media/thrum-engine/thrum-assets/main/assets/temperate/cedar/preview.png) |

Read **[VISION.md](VISION.md)** for the studio's north star and boundaries, and **[AGENTS.md](AGENTS.md)** for the
complete agent, skill, viewer, and submodule guide.

---

## How the Pieces Fit Together

```text
thrum-studio/
├── engine/         (submodule → thrum-engine/thrum)                Rust 2D/3D engine, public SDK, CLI & MCP
├── world-builder/  (submodule → thrum-engine/thrum-world-builder)  Landscapes, buildings, characters & 13 skills
├── assets/         (submodule → thrum-engine/thrum-assets)         13 verified drop-in MIT kits (Git LFS)
└── projects/       (gitignored — mounted on demand)                Showcases (`./ws checkout showcases`) & games
```

**The Pipeline-First Loop:** When building a showcase or game in `projects/` reveals a missing asset, rough workflow,
or rendering gap, we never hand-hack a one-off Blender mesh and stop there — we harden `world-builder/`, publish the
verified kit into `assets/`, or extend `engine/`'s public SDK so every future world benefits automatically.

| Component | Path in Studio | Repository |
| --- | --- | --- |
| Engine & Game SDK | `engine/` (submodule, `main`) | [`thrum-engine/thrum`](https://github.com/thrum-engine/thrum) |
| Landscapes, Characters & Buildings | `world-builder/` (submodule, `main`, Git LFS) | [`thrum-engine/thrum-world-builder`](https://github.com/thrum-engine/thrum-world-builder) |
| Verified Drop-In 3D Kits | `assets/` (submodule, `main`, Git LFS) | [`thrum-engine/thrum-assets`](https://github.com/thrum-engine/thrum-assets) |
| AAA SDK Showcases (on demand) | `projects/showcases/` (gitignored) | [`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases) |
| Organization Profile | — | [`thrum-engine/.github`](https://github.com/thrum-engine/.github) |

---

## Quickstart (Engineers)

```sh
git clone --recursive https://github.com/thrum-engine/thrum-studio.git
cd thrum-studio
./ws setup
./ws status
```

What `./ws setup` does:
1. Initializes/updates all submodules (`git submodule update --init --recursive`) and materializes Git LFS objects in
   `assets/` and `world-builder/`.
2. Safely attaches `engine/`, `world-builder/`, and `assets/` to branch `main` at their pinned `HEAD` commits (failing
   loudly rather than force-resetting if local `main` diverged or dirty edits block checkout).
3. Sets `git config core.hooksPath .githooks` to activate detached-HEAD and submodule pointer-bump guardrails.
4. Syncs all 15 project-local skill symlinks into `.agents/skills/` and `.claude/skills/`.
5. Creates the gitignored `projects/` directory and builds `thrum-cli` into gitignored `engine/target/debug/thrum` if
   `thrum` is not already installed (skip compilation with `./ws setup --no-build`).

Mount [`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases) on demand into
`projects/showcases/`:

```sh
./ws checkout showcases
eval "$(./ws env)"
```

---

## AI Agent Onboarding (Project-Local, Zero Global Pollution)

Open **Claude Code**, **Codex**, or **Antigravity** directly in `thrum-studio/` — nothing is written to `~/.claude/`,
`~/.codex/`, `~/.gemini/`, or `~/.thrum/`:

- **Instructions:** [`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md) (`@AGENTS.md`).
- **15 Project-local skills:** `.agents/skills/` and `.claude/skills/` symlink 2 engine skills from
  `engine/.agents/skills/` and 13 authoring/review skills from `world-builder/skills/`. Refresh anytime with
  `./ws sync-skills`.
- **Project-local MCP (`thrum mcp`):** [`.mcp.json`](.mcp.json), [`.claude/settings.json`](.claude/settings.json), and
  [`.codex/config.toml`](.codex/config.toml) configure the `thrum` MCP server via `./ws mcp`, which locates the real
  `thrum` binary and `os.execv`s `thrum mcp` with stdio untouched.

---

## Submodule Pinning, Guardrails & `thrum_projects.py`

`.gitmodules` configures all three submodules with `branch = main` and `ignore = dirty`, so active edits inside
`engine/`, `world-builder/`, or `assets/` stay cleanly isolated to their own repositories.

- Check root, submodule, `projects/*`, and skill health:
  ```sh
  ./ws status
  ```
- Intentionally advance `thrum-studio`'s submodule pointers after committing & pushing on `main` inside a submodule:
  ```sh
  ./ws pin
  THRUM_WS_PIN=1 git commit -m "pin submodule revisions"
  ```
  `.githooks/pre-commit` blocks accidental submodule gitlink commits unless `THRUM_WS_PIN=1` is set, the submodule is
  on `main` (never detached `HEAD`), and the staged commit exists on `origin/main` (unless `THRUM_WS_ALLOW_UNPUSHED=1`).
- **`thrum_projects.py` inside a submodule:** Because `engine/` is a submodule here, `git rev-parse --git-common-dir`
  resolves to `.git/modules/engine`. Running `eval "$(./ws env)"` exports `THRUM_GAMES` (honored by
  `engine/scripts/game_gate.py`), `THRUM_ASSETS` (honored by `world-builder/landscapes/`), and `PATH` cleanly on the
  studio side without modifying `thrum-engine/thrum`.

---

*Want to make a game without cloning the full contributor stack? Start directly with
[`thrum-engine/thrum`](https://github.com/thrum-engine/thrum) or play live demos at
**[thrum-engine.github.io](https://thrum-engine.github.io)**.*
