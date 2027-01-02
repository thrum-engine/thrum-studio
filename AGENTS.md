# Thrum Studio — Agent Guide

Read [VISION.md](VISION.md) first. `thrum-studio` is the unified, project-local studio workspace uniting the Thrum
engine, the World Builder authoring toolchain, the verified PNW asset catalogue, and on-demand game checkouts in
gitignored `projects/`.

## Studio Topology

| Path | Upstream Repository | Role |
| --- | --- | --- |
| `engine/` | [`thrum-engine/thrum`](https://github.com/thrum-engine/thrum) | Rust 2D/3D engine, `thrum` SDK, `engine/dev`, `thrum-cli` / `thrum mcp` (submodule, `branch = main`, `ignore = dirty`) |
| `world-builder/` | [`thrum-engine/thrum-world-builder`](https://github.com/thrum-engine/thrum-world-builder) | `landscapes/` (Node 24 + Git LFS) + `craft/` (Python 3.13/`bpy` + FastAPI + Three.js) + 11 skills (submodule, `branch = main`, `ignore = dirty`) |
| `assets/` | [`thrum-engine/thrum-assets`](https://github.com/thrum-engine/thrum-assets) | 13 verified drop-in MIT PNW species kits (`index.json`, Git LFS) (submodule, `branch = main`, `ignore = dirty`) |
| `projects/` | Gitignored (`/projects/`) | On-demand checkouts such as `projects/showcases/` ([`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases)) or external games |

Follow the repository-local instructions inside each module when editing it:
- Engine work: [`engine/AGENTS.md`](engine/AGENTS.md)
- World Builder work: [`world-builder/AGENTS.md`](world-builder/AGENTS.md), [`world-builder/landscapes/AGENTS.md`](world-builder/landscapes/AGENTS.md), [`world-builder/craft/AGENTS.md`](world-builder/craft/AGENTS.md)
- Verified Assets work: [`assets/AGENTS.md`](assets/AGENTS.md)
- Showcases work (when mounted): `projects/showcases/AGENTS.md`

## Active Workstreams (Start Here)

**Cross-stack master blueprint:** [`world-builder/docs/WORLD-BUILDING-ARCHITECTURE.md`](world-builder/docs/WORLD-BUILDING-ARCHITECTURE.md) unites physical erosion terrain, sloped cities/buildings, beings (with modular overlays, grooms, wardrobe, and equipment), non-human races, animals/monsters, motions/speech, vehicles/boats, jointed mechanisms, the non-intelligent `:5210` Reference Studio, and public-SDK world compilation.

If the user asks to pick up a specific track, jump straight to its handoff and local UI/entrypoint:

| Workstream | Start Here | Key Code & Local UI / Entrypoint |
| --- | --- | --- |
| **Character Creation Playground** *(5-stage prompt-first creator, 10-point turnaround, Nano Banana 3 / RunPod MiniMax H3)* | [`world-builder/craft/docs/handoff-playground.md`](world-builder/craft/docs/handoff-playground.md) | `world-builder/craft/thrum_pipeline/playground/` · Launch: `world-builder/craft/.venv/bin/python -m thrum_pipeline.playground` → `http://127.0.0.1:5210` (`THRUM_OFFLINE=1` for free offline simulator) |
| **Ray-Locked 10-View Character Sculpt & Sculpt Inspector UI** *(Mara `GNM v12` Stage 0 Front-Lock, sequential perspective-lock solver, 11-region empirical audit)* | [`world-builder/craft/docs/handoff-mara-stage0.md`](world-builder/craft/docs/handoff-mara-stage0.md) · [`world-builder/craft/docs/sculpt-architecture.md`](world-builder/craft/docs/sculpt-architecture.md) | `world-builder/craft/scripts/build_mara_gnm_multires_stage0.py`, `thrum_pipeline/sculpt/sparse_multires.py`, `audit_cli.py` · Inspector UI: `npm --prefix world-builder/craft run dev -- --port 5173 --strictPort` → `http://127.0.0.1:5173/sculpt.html?character=mara&subject=mara_makehuman_10view&stage=0&view=front&mode=clay` (singular `mode=normal`; cached 10-view data & published GLBs live in gitignored `world-builder/craft/workspace/mara-makehuman-10view/` & `web/public/sculpt-inspector/`) |
| **Buildings & Street Assets** *(walkable multi-storey buildings, interiors, hinged doors — Rook & Reed / Ivy Loom)* | [`world-builder/craft/docs/asset-production.md`](world-builder/craft/docs/asset-production.md) | `world-builder/craft/thrum_pipeline/buildings/` & `asset/` · `world-builder/craft/.venv/bin/python world-builder/craft/thrum.py asset` |
| **Landscapes, Biomes & PNW Botanicals** *(terrain, `blueprint`, `edit`, `embed`, 13 species → `assets/`)* | [`world-builder/docs/ROADMAP.md`](world-builder/docs/ROADMAP.md) · [`world-builder/landscapes/AGENTS.md`](world-builder/landscapes/AGENTS.md) | `node world-builder/landscapes/factory/scripts/grove/cli.mjs describe` · `npm --prefix world-builder/landscapes test` |
| **Biome asset quality & on-demand generation** | [Studio to-do](TODO.md#biome-assets-and-generators) · [First retests](TODO.md#first-retests) | Start with the open release blockers. Record the tested revisions and evidence in `TODO.md` when closing an item. |
| **Game audio and soundscapes** | [SDK audition](engine/book/sound.md#drive-a-soundscape-from-play) · [Studio audio brief](README.md#review-a-soundscape) | `./thrum listen` for a clip or run, `./thrum audio <brief.json> --json` for a bank and captured mixes, MCP `listen` for live layers |
| **Thrum Engine & Game SDK** *(Rust 2D/3D engine, weather/water, rendering, `thrum mcp`)* | [`engine/docs/plans/ROADMAP.md`](engine/docs/plans/ROADMAP.md) · [`engine/AGENTS.md`](engine/AGENTS.md) | `engine/dev quick` · `engine/dev check` · `./ws mcp` |
| **AAA SDK Showcases** *(clean-slate public-SDK worlds & visual batteries)* | `projects/showcases/VISION.md` & `projects/showcases/AGENTS.md` | Mount via `./ws checkout showcases && eval "$(./ws env)"` |

*(Note: on a fresh `thrum-studio` clone, gitignored local caches under `world-builder/craft/workspace/`, `world-builder/craft/web/public/sculpt-inspector/`, `world-builder/craft/sources/`, and `.env` are empty until migrated or generated locally.)*

## How Work Flows (The Pipeline-First Loop)

Work in `thrum-studio` always routes fixes and new capabilities to their true upstream owner rather than patching
symptoms downstream:

- **Never hand-make a one-off asset in Blender and call it a day.** If a showcase or game needs a new botanical
  species, rock/timber prop, walkable building, or rigged character — or hits a rough edge in generation or review —
  harden the generator, script, or skill in **`world-builder/`**, verify it, and publish the finished MIT/CC0 kit to
  **`assets/`** so every future world benefits.
- **Keep showcases strictly on the public `thrum` SDK.** If building a showcase in `projects/showcases/` needs a
  rendering, lighting, weather, water, physics, world-loading, or character capability that the public SDK does not yet
  expose, fix or add it in **`engine/`** rather than bypassing the SDK.
- **Triage visual-battery defects to their root owner:**
  - Renderer, lighting, water, sky, skin/hair shaders, performance, or SDK API gap → `engine/`
  - Terrain, ecological placement, botanical craft, building/character sculpting or export → `world-builder/`
  - Published kit defect or stale LOD/manifest → regenerate via `world-builder/` and republish to `assets/`
  - Scene composition, camera route, or game rules → `projects/showcases/`

## `./ws` Workspace Helper & Submodule Guardrails

Use `./ws` for studio-level wiring only — invoke `engine/dev`, `thrum`, `grove`, and `craft` tools directly for real
work:

| Command | What it does |
| --- | --- |
| `./ws setup [--no-build]` | Runs `git submodule update --init --recursive`, pulls any unmaterialized LFS files in `assets/` and `world-builder/`, safely attaches all 3 submodules to `main` at pinned `HEAD` (never `-B`), activates `core.hooksPath .githooks`, syncs all 13 skills, creates `projects/`, and builds `thrum-cli` into gitignored `engine/target/debug/thrum` if missing. |
| `./ws status` | Inspects `thrum-studio` root, each submodule directly (`git -C <submod> status --porcelain`, despite `ignore = dirty`), `projects/*`, skill symlinks, `.githooks`, and warns if `.git/thrum-projects/` exists. |
| `./ws pin [submod...]` | Verifies target submodule(s) are on `main`, clean (unless `--allow-dirty`), and pushed to `origin/main` (unless `--allow-unpushed`), stages the gitlink, and prints `THRUM_WS_PIN=1 git commit ...` (or commits with `--commit -m "..."`). |
| `./ws checkout showcases` | Clones `thrum-engine/thrum-showcases` onto `main` inside gitignored `projects/showcases/` (or inspects an existing checkout). |
| `./ws sync-skills` | Rebuilds relative symlinks in `.agents/skills/` and `.claude/skills/` from `engine/.agents/skills/` (2) and `world-builder/skills/` (13). |
| `./ws env` | Prints shell exports for `THRUM_ASSETS`, `THRUM_GAMES`, and `PATH` (when `thrum` is built in `engine/target/`). |
| `./ws mcp` | Resolves the real `thrum` binary (`$THRUM_BIN` -> `PATH` -> `engine/target/{release,debug}/thrum` -> `~/.thrum/programs/bin/thrum`) and immediately `os.execv`s `[thrum_bin, "mcp"]` with stdio untouched. |

**Picture guardrail (`.githooks/pre-push`, and the same hook in every submodule):**
- All repositories here are public except `thrum-characters`. Unclothed character pictures, clay, normals, depth and rolls never go into a public one. Masters and accepted sheets go to `projects/characters`.
- A push stops at every picture or 3D file that nobody has approved, see `world-builder/tools/public_pictures.py`. In `engine/` and `assets/` it stops only at copies of private character files, so look at new character renders there yourself. Never use `--no-verify`.

**Pre-commit guardrail (`.githooks/pre-commit`):**
- Committing any staged submodule gitlink (`160000`) is blocked unless `THRUM_WS_PIN=1` is set (preventing accidental
  pointer bumps).
- Each pinned submodule must be on branch `main` (never `DETACHED HEAD`) and its staged commit must already exist on
  `origin/main` (unless `THRUM_WS_ALLOW_UNPUSHED=1`).
- Keep changes inside `engine/`, `world-builder/`, or `assets/` committed and pushed inside those repositories first;
  only update `thrum-studio` submodule pointers deliberately via `./ws pin`.

## Project-Local Agent Configuration (Zero Global Pollution)

All host configuration in `thrum-studio` is strictly **project-local** — never modify `~/.claude/`, `~/.codex/`,
`~/.gemini/`, or run global `install.py` scripts from here:

- **Skills (15 total):**
  - `.agents/skills/` holds 15 relative symlinks: 2 from `engine/.agents/skills/` (`repo-structure`,
    `thrum-engineering`) and 13 from `world-builder/skills/` (`build-asset-family`, `build-game-world`,
    `minimax-h3-image`, `review-game-asset`, `thrum-building-build`, `thrum-building-review`, `thrum-face-review`,
    `thrum-hair-review`, `thrum-likeness-pass`, `thrum-motion-inspection`, `thrum-sculpt-build`, `thrum-surface-review`,
    `thrum-visual-inspection`).
  - `.claude/skills/` mirrors `.agents/skills/` with relative symlinks (`../../.agents/skills/<name>`).
- **MCP (`thrum mcp`):**
  - [`.mcp.json`](.mcp.json) configures `"thrum"` via `{"command": "./ws", "args": ["mcp"]}`.
  - [`.codex/config.toml`](.codex/config.toml) configures `[mcp_servers.thrum]` via `command = "./ws"`, `args = ["mcp"]`.
  - [`.claude/settings.json`](.claude/settings.json) sets `enableAllProjectMcpServers: true` and
    `enabledMcpjsonServers: ["thrum"]` project-locally so Claude Code enables `.mcp.json` without editing user settings.
- **CLAUDE.md:** [`CLAUDE.md`](CLAUDE.md) contains `@AGENTS.md` so Claude Code and Codex read the same guide.

## Local Review Viewers, Blender, & External AI Providers

- **Engine tools (`engine/`):** Run `engine/dev quick`, `engine/dev check`, `engine/dev cargo ...`, or `thrum` directly
  (after `eval "$(./ws env)"` or via `engine/target/debug/thrum`).
- **Character Creation Playground (`world-builder/craft/`):**
  `world-builder/craft/.venv/bin/python -m thrum_pipeline.playground` (serves `http://127.0.0.1:5210`; set
  `THRUM_OFFLINE=1` for automated tests and free offline studio simulator).
- **Sculpt / Character Three.js Viewer (`world-builder/craft/`):**
  `npm --prefix world-builder/craft run dev -- --port 5173 --strictPort`.
- **Landscape Three.js Review (`world-builder/landscapes/`):**
  `node world-builder/landscapes/factory/scripts/grove/cli.mjs preview` (resolves `assets/` automatically via
  `../../assets` or `THRUM_ASSETS`).
- **Blender:**
  - System Blender (`5.2.3 LTS`): `/opt/homebrew/bin/blender --background --factory-startup ...`
  - Embedded wheel (`bpy==5.3.1` on Python 3.13): `world-builder/craft/.venv/bin/python`
- **External AI provider credentials (`.env`):**
  - Keep provider keys (`GEMINI_API_KEY`, `RUNPOD_API_KEY`, etc. — see [`world-builder/craft/.env.example`](world-builder/craft/.env.example))
    only in gitignored `.env` files (`.env` and `.env.*` are gitignored at the studio root). Tripo Studio uses the
    connected personal account via MCP when configured.
  - Set `THRUM_OFFLINE=1` for all automated verification and cached replays so paid APIs/GPUs are never invoked by
    accident.

## Passive `~/.thrum/` & `thrum_projects.py` Submodule Behavior

- **Passive `~/.thrum/`:** The host's `~/.thrum/` directory (engine checkouts, compiler wrappers, views) remains strictly
  passive. `./ws` reads `~/.thrum/programs/bin/thrum` only as a final read-only fallback and never mutates `~/.thrum/`.
- **`engine/scripts/thrum_projects.py` inside a submodule:**
  `thrum_projects.folder(engine, name)` calls `git -C <engine> rev-parse --git-common-dir` and resolves
  `common.resolve().parent.parent / "thrum-projects" / name`. When `engine/` is a submodule of `thrum-studio`,
  `--git-common-dir` points to `<studio>/.git/modules/engine`, so `common.resolve().parent.parent` resolves inside
  `<studio>/.git/thrum-projects/<name>` instead of a sibling folder beside `thrum-studio/`.
  - **How to work cleanly in `thrum-studio` (without modifying `thrum-engine/thrum`):**
    Mount games/showcases under `projects/` (e.g. `./ws checkout showcases`) and run:
    ```sh
    eval "$(./ws env)"
    ```
    This exports `THRUM_GAMES` (used by `engine/scripts/game_gate.py` in place of `thrum_projects.folder`) and
    `THRUM_ASSETS="$PWD/assets"`.
