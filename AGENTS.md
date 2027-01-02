# Thrum Studio — Agent Guide

`thrum-studio` is one checkout of everything needed to make games with Thrum. [VISION.md](VISION.md) says what it is for.

| Path | What it is |
| --- | --- |
| `engine/` | The Rust 2D/3D engine, the public `thrum` SDK, its command line and `thrum mcp`. Submodule |
| `world-builder/` | Tools that make landscapes, plants, buildings and characters, and their skills. Submodule |
| `assets/` | Finished, verified MIT kits made by `world-builder/`. Submodule, Git LFS |
| `projects/` | Gitignored. Games, and extra checkouts of the three modules on other branches |

Each module and game has its own `AGENTS.md`. Read it before you change anything there. Work in `engine/`,
`world-builder/` and `assets/` themselves; an extra checkout in `projects/` belongs to the task it was made for, so use
one only when that is your task.

Work that is open now is in [TODO.md](TODO.md) and in each module's roadmap. Keep it there and out of the guides and
skills, and delete it when it is done.

## Fix things where they belong

A game often shows a fault or a gap that isn't its own. Fix it in the repository that owns it, so every game benefits:

- Rendering, water, sky, physics, performance or something the SDK can't do: `engine/`. Games use only the public SDK.
- Terrain, planting, or how an asset is made or exported: the generator in `world-builder/`. Then publish the kit to
  `assets/` again. Never mend a finished asset by hand, because the next build would bring the fault back.
- Scene, camera or rules of one game: that game.

## The workspace command

`./ws --help` lists everything. The ones you need most:

- `./ws setup` after cloning, `./ws status` for the state of every checkout.
- `eval "$(./ws env)"` puts `thrum` on the path and sets `THRUM_ASSETS` and `THRUM_GAMES`. Engine scripts look for
  games in the wrong place without it.
- `./ws checkout showcases` brings the showcases into `projects/`.
- `./ws sync-skills` links the skills again after one is added or removed.
- `./ws pin <module>` stages a module's new commit. Push the module to its `main` first, then commit here with
  `THRUM_WS_PIN=1`. The commit hook refuses a module pointer without it, so none moves by accident.

## Limits

- **Public repositories.** All of these are public except `thrum-characters` (`projects/characters`). Unclothed
  character pictures, clay, normals and depth never go into a public one. A push stops at pictures nobody has approved,
  but in `engine/` and `assets/` only at copies of known character files, so look at new character renders there
  yourself. Never push with `--no-verify`.
- **Paid services.** Set `THRUM_OFFLINE=1` for tests and replays, so nothing calls a paid image service or GPU. Keys
  live only in the gitignored `.env`.
- **This checkout only.** Agent setup stays in this folder: `.agents/skills/`, `.claude/`, `.codex/` and `.mcp.json`.
  Don't change `~/.claude`, `~/.codex`, `~/.gemini` or `~/.thrum` from here.
