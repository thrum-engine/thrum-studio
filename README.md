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

## Review a soundscape

Start with the engine's [six-second motor and road audition](engine/book/sound.md#drive-a-soundscape-from-play).
From the Studio root, `./thrum listen projects/my-game/assets/sounds/idle.standin.ron --out target/idle.wav`
previews one recording. Use a fresh WAV name outside the asset tree. In the game folder, run the engine's
`thrum listen --for 6 --out target/race.wav` for the whole mix. A plan or replay can drive the same route
after each edit. The original WAV carries its report, which other audio editors can strip.

Keep a brief such as `projects/my-game/audio.json` beside the game. Choose limits for this route and the
cues a player must hear. The following example checks a loop and a captured race.

```json
{
  "clips": [
    {"path":"assets/sounds/idle.standin.ron","origin":"Thrum Motor","license":"project prototype","channels":1,"looped":true}
  ],
  "max_cooked_bytes": 400000,
  "captures": [
    {"path":"target/race.wav","require":{"sounds/pull":0.35,"sounds/roll":0.5,"sounds/slide":0.6},
     "min_lufs":-23,"max_lufs":-16,"max_peak_dbtp":-1}
  ]
}
```

Run `./thrum audio projects/my-game/audio.json --json` from Studio. Paths inside the brief are relative
to the brief. The command calls the engine listener offline for each file and writes no previews. Use
`THRUM_BIN` to select a matching engine build when several are available.

- **Clips** can be WAV, Ogg Vorbis or `.standin.ron`. Supply the origin and license for each. Studio checks
  that you recorded them, without verifying rights. It reports recording faults and checks seams for
  entries marked `looped`. Clips shorter than 20 ms cannot be checked for a seam.
  Add `channels` to expect mono (1) or stereo (2). The optional `max_cooked_bytes` caps the sum of
  all listed sound effects at 48 kHz, including each product header. List each clip once.
  The JSON response gives per-clip sizes and the total in `bank.cooked_bytes`. A missing size
  fails a budget check. Streamed music, runtime buffers and the rest of the game have separate costs.
- **Captures** are full mixes. Each `require` value is the minimum audible share, from 0 to 1, for a
  catalog name. Zero still requires the cue to occur. A failure names the strongest masker if known.
  Optional `min_lufs`, `max_lufs` and `max_peak_dbtp` check the mix. Going over full scale before limiting
  fails even when the final peak passes. Use `--only` for diagnosis, then recapture the full mix.

### Record a route and its solos

For an automated audition, put the brief next to the game's `Cargo.toml`. This example runs the SDK
motor scene, saves the whole mix and isolates the motor of source zero and all the tyres.

```json
{
  "auditions": [
    {
      "name": "launch",
      "seconds": 6,
      "solos": {"motor":"layer[0]:drive", "tyres":"layer:tyres"},
      "require": {"sounds/pull":0.35, "sounds/roll":0.5, "sounds/slide":0.6},
      "min_lufs": -23, "max_lufs": -16, "max_peak_dbtp": -1
    }
  ]
}
```

Run `./thrum audio projects/my-game/audio.json --render --json` from Studio. **Use `--render` only with
a trusted game.** It runs the game beside the brief. Each audition gets a fresh folder such as
`target/audio/launch/` or `target/audio/launch-2/`, with `mix.wav`, `motor.wav`, `tyres.wav` and
the listening pictures. The command checks the full mix against the same limits as a capture.
It fails a missing or silent solo or a mismatch in duration.

Open `listen.html` in the output folder to hear the results offline. Choose a row to change sources
at the same point in the route. Select a cue to hear the full mix just before its first play.
The bars beside sources show momentary loudness. Cue bars show the engine's estimate of audible
share, with each minimum marked. Use them to pick moments to listen to. Keep the WAV and PNG
files beside the page. The JSON result lists the page paths in `pages` and the cue times in
`files[].metrics.cues[name].first_second`.

- Choose one of `seconds` (1 to 60), `plan` (input plan file), `replay` (recording file) or `take`
  (ID or label). An optional `scene` selects the starting scene.
- Give auditions and solos short names using lowercase letters, digits, hyphens or underscores.
  Reserve `mix` for the whole mix. Solo selectors take the same names as `thrum listen --only`.
  Each solo reruns the route. Use repeatable input and clocks. Solos leave out the shared echo
  and final limiter, so adding them together can differ from the mix.
- A brief can combine `clips`, `captures` and `auditions`. Only `auditions` need `--render`.
  Exit 0 means all files passed, 1 means a file or measurement failed, and 2 means the brief
  or command needs correction. In JSON, check `ok`, `bank.fault` and each file's `faults` and
  `metrics`. Omit `--json` for a short per-file report.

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
