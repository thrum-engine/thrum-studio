# Vision for Thrum Studio

## The goal

> Thrum Studio is the unified, project-local studio workspace for building games with Thrum — composing the
> [Thrum engine](https://github.com/thrum-engine/thrum), the
> [Thrum World Builder](https://github.com/thrum-engine/thrum-world-builder) toolchain, verified
> [Thrum Assets](https://github.com/thrum-engine/thrum-assets), and on-demand game checkouts inside one clean,
> reproducible directory without ever polluting global agent settings or collapsing independent repositories into a
> monolith.

## Why AI-first changes everything

Coordinating an engine, an offline world-and-character creation suite, a Git LFS asset catalogue, and a game project
usually breaks down in two ways: either every developer and AI agent configures fragile global paths by hand, or teams
shove everything into a single tangled repository that leaks authoring tools into shipped games. Thrum Studio starts from
a cleaner premise:

- **Make the full creative stack immediately discoverable in one checkout.** Cloning `thrum-studio` recursively gives
  both human engineers and AI agents the engine (`engine/`), the authoring pipelines (`world-builder/`), the pre-built
  asset kits (`assets/`), and a dedicated slot for active games (`projects/`) wired together from day one.
- **Keep AI tooling strictly project-local.** Agent instructions (`AGENTS.md`, `CLAUDE.md`), project skills
  (`.agents/skills/`, `.claude/skills/`), and MCP wiring (`.mcp.json`, `.codex/config.toml`, `.claude/settings.json`)
  live inside the repository so Claude Code, Codex, and Antigravity pick up the exact workspace capabilities without
  touching `~/.claude/`, `~/.codex/`, `~/.gemini/`, or `~/.thrum/`.
- **Respect real Git boundaries with lightweight guardrails.** Submodules keep each upstream repository independent and
  reusable on its own, while `./ws` and `.githooks/pre-commit` eliminate the classic submodule papercuts — detached
  `HEAD`s, silent pointer bumps, and broken relative asset paths — without wrapping `thrum` or `git` in opaque magic.

## The ambitions

1. **One-command studio bring-up (`./ws setup`).**
   *Reproducible, safe, zero tribal knowledge.*
   From a fresh `git clone --recursive`, `./ws setup` materializes Git LFS objects, safely attaches `engine/`,
   `world-builder/`, and `assets/` to `main` without force-resetting work, activates local pre-commit guardrails,
   symlinks all 13 engine and world-builder skills project-locally, and builds `thrum-cli` when missing.

2. **Safe, explicit submodule coordination.**
   *Independent repos, intentional pins, no detached-HEAD surprises.*
   Keep `branch = main` and `ignore = dirty` across all three submodules so local edits inside `engine/`,
   `world-builder/`, or `assets/` stay clean and independent, while `./ws status`, `./ws pin`, and
   `.githooks/pre-commit` prevent accidental gitlink bumps.

3. **Zero-pollution project-local agent configuration.**
   *Ready for Claude Code, Codex, and Antigravity out of the box.*
   Expose the combined engine and world-builder skill set under `.agents/skills/` and `.claude/skills/`, wire `thrum mcp`
   via `.mcp.json` and `.codex/config.toml`, and document local viewers, Blender, and `.env` provider keys in
   [AGENTS.md](AGENTS.md) with zero writes to user-global host directories.

4. **Clean separation between studio workspace and game projects.**
   *On-demand game mounting via gitignored `projects/`.*
   Mount [`thrum-engine/thrum-showcases`](https://github.com/thrum-engine/thrum-showcases) (`./ws checkout showcases`) or
   any standalone game inside `projects/` and bridge `engine/scripts/thrum_projects.py` cleanly via `./ws env`
   (`THRUM_GAMES`, `THRUM_ASSETS`) without ever modifying `thrum-engine/thrum` or leaking game code into the studio
   meta-repo.

5. **Direct, honest tool interfaces.**
   *Thin workspace glue, real upstream CLIs.*
   Run `engine/dev`, `thrum`, `grove`, `thrum.py`, Blender, and local web viewers directly where they live. `./ws`
   handles workspace wiring and stdio `thrum mcp` binary discovery (`os.execv`) — never masking upstream tools behind a
   fake wrapper.

## Who it is for

- **AI agents** operating across engine, world-builder, asset, and game boundaries inside one predictable directory
  with project-local skills and MCP access.
- **Game engineers and technical directors** who want the complete Thrum creative stack cloned, linked, and ready to
  run in minutes without global dotfile churn.
- **Contributors** working inside any individual `thrum-engine/*` repository who want cross-repo integration tests and
  showcase mounting right beside their checkout.

## What Thrum Studio will not become

- **Not a monorepo.** `thrum`, `thrum-world-builder`, `thrum-assets`, and `thrum-showcases` remain independent public
  repositories with clean release, LFS, and licensing boundaries.
- **Not a fake CLI wrapper over `thrum` or `git`.** `./ws` manages studio wiring (`setup`, `status`, `pin`,
  `checkout`, `sync-skills`, `env`, and `os.execv` `mcp` lookup) and never invents redundant command aliases over
  `engine/dev` or `thrum`.
- **Not a global host installer.** Studio setup never modifies `~/.claude/`, `~/.codex/`, `~/.gemini/`, or the passive
  `~/.thrum/` depot.
- **Not a place for game source code or secrets.** Games live under gitignored `projects/`, and API credentials stay
  strictly in gitignored `.env` files.

---

*Only the owner changes this vision. Workspace rules and agent setup live in [AGENTS.md](AGENTS.md), and day-to-day
onboarding in [README.md](README.md).*
