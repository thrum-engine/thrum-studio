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
├── world-builder/  (submodule → thrum-engine/thrum-world-builder)  Landscapes, buildings, characters & skills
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
4. Syncs all project-local skill symlinks into `.agents/skills/` and `.claude/skills/`.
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

**Open one sound.** Run `./thrum audio path/to/clip.wav` from Studio. WAV, Ogg Vorbis and
`.standin.ron` files all work. Open the printed `target/audio/recording/listen.html` path in a browser.
Each run creates a fresh folder. The source stays untouched. This preview runs no game.
Check the page for recording issues such as silence. With `--json`, see `files[0].metrics.diagnostics`.

**Start with a scene.** The [soundscape template](engine/book/sound.md#compose-a-soundscape) gives you
a 14-second walk from a meadow into a bell tower, fourteen editable sound recipes and a listening brief.
From a Studio checkout with its matching engine built, run

```sh
./thrum new projects/bellhouse --template soundscape
./thrum audio projects/bellhouse/audio.json --render
```

Open the printed `listen.html`. At four seconds compare the latch and hinge in **Door** with the full mix.
Choose **Steps** to hear the surface change. At ten seconds compare **Bell** with **Air** to hear the room
quiet down. Change one recipe in `assets/sounds/` or the blend in `src/screen.rs`, then repeat the second
command. The two pages stay available for comparison. Set `THRUM_BIN` to choose a matching engine build.

### Read the spectrogram

Time goes right and pitch goes up. The bright strokes near the beginning are the calls. The long horizontal
lines after the strike are the ringing bell. The brightest point across **all** sources sets the common
0 dB colour reference. Change **Range** to reveal quiet details. The frequency readings show the strongest
point in each band. Choose a reading to hear that moment in context.

- Click to seek. Drag or use Shift with the left and right arrows to mark a span, then choose **Repeat**
  or **Zoom in**. Up and down on the chart move the frequency probe. Escape clears a selection and zoom.
  Zoom magnifies the measured grid. A 1024-sample Hann window at 48 kHz spans about 21 ms.
- Hover or move the keyboard probe over the chart to see which events sounded then. They can overlap
  at different frequencies. **Jump to event** lists individual plays when the WAV carries a Thrum report.
  **Timeline** lines up event rows with the chart. Choose a mark to play that event or its row name
  for the next one. Change source at the same playback time using the menu or a row under **Listen**.
  Select a cue check to hear the full mix at its first play.
  The source bars show momentary loudness. Cue bars show estimated audible share and mark any minimum.
- The player works offline. For reviews up to 64 MiB of WAVs, the page also embeds lossless samples
  for precise loops in browsers with Web Audio and gzip decompression. Larger reviews and older browsers
  play the adjacent WAVs. Short repeats can have a gap there. Keep the WAVs and analysis PNGs beside
  the page for downloads. A page with embedded sound contains the recordings, so share it accordingly.

### Record a scene and its solos

Choose what happens once, what continues, what changes with the world and what the player must hear.
In a platformer that can mean landings, wind, height and the next jump warning. In a stealth game it can
mean cloth, guards, a doorway and an alarm. The [racing example](engine/book/sound.md#drive-a-soundscape-from-play)
uses the same controls for impacts, engine speed and grip.

An audition in `audio.json` beside the game's `Cargo.toml` can isolate a recording, every take of an
event, a whole layer or a single source. The template's brief uses these same selectors.

For an agent or editor, `./thrum audio --schema` prints the [JSON Schema](cli/src/audio/brief.schema.json)
with examples. Use `./thrum audio projects/bellhouse/audio.json --validate --json` to check the brief
and read `planned_game_runs` before rendering. The example below plans eight runs. Validation reads only
the brief. You can save the schema and reference it from the brief's optional `$schema` field for your
editor. Rendering verifies that the routes, recordings and selectors work in the game.

```json
{
  "auditions": [
    {
      "name": "bellhouse",
      "seconds": 14,
      "solos": {
        "air":"layer:air", "calls":"cue:calls", "steps":"cue:steps", "door":"cue:door",
        "drops":"cue:drops", "bell":"cue:bell", "rope":"cue:rope"
      },
      "require": {
        "layer:air":0.35, "cue:calls":0.65, "cue:steps":0.75, "cue:door":0.55,
        "cue:drops":0.5, "cue:bell":0.75, "cue:rope":0.65
      },
      "min_lufs":-28, "max_lufs":-22, "max_peak_dbtp":-2
    }
  ]
}
```

Run `./thrum audio projects/bellhouse/audio.json --render --json`. **Use `--render` only with a trusted
game.** It runs the game beside the brief. Each audition gets a new directory such as
`target/audio/bellhouse/` or `target/audio/bellhouse-2/`. Read `pages` for the HTML paths.

- Choose one of `seconds` (1 to 60), `plan` (input plan), `replay` (recording) or `take` (ID or label).
  An optional `scene` selects the starting scene. Paths inside the brief are relative to the brief.
- Use lowercase letters, digits, hyphens and underscores for audition and solo filenames. Reserve `mix`
  for the whole mix. A selector like `cue[2]:steps` or `layer[2]:wind` isolates source 2. A catalog
  name like `sounds/hinge` isolates one clip. Each solo repeats the run. Use repeatable clocks and input.
  Solos omit the shared echo and final limiter. A missing, silent or differently timed solo fails review.
- A `require` value is the minimum audible share, from 0 to 1. Zero still requires the sound to occur.
  Set thresholds for the particular scene. Group scores combine the audibility of individual voices
  in the full mix. Two different recordings within one cue can mask each other. A failure identifies
  the strongest masker if known. The loudness and true peak limits
  are optional. Going over full scale before limiting also fails.
- For an agent, `files[].metrics.groups` gives voice counts, first times, audible shares and maskers.
  For required cues, `first_second` uses the game clock and `position` uses playback time in this file.
  A rendered track or standalone preview has `metrics.bands` with approximate frequency and time of
  peak energy. Use [the engine listener](engine/book/sound.md#read-the-spectrogram) for the full grid.
  MCP `listen` takes the same selectors and reports `mix.groups`, live layers and frequency peaks.

### Find a sound that gets lost

Try a deliberate fault in a copy of Bellhouse. In `src/screen.rs`, lower the latch volume from
`0.53` to `0.0265` and the hinge from `0.37` to `0.0185`. Render the same brief again. The overall
loudness and peak still pass, but `cue:door` falls below its minimum of 0.55. The command exits
with 1 and still gives you a page. Select the failing cue to hear the wind over the door near
four seconds. Loop that span and switch between **Door**, **Air** and **Full mix**. Restore the
two levels and repeat to check the fix. Use the estimate to decide where to listen, then judge
whether a player would notice the door.

Compare the quiet and restored renders on one spectrogram. If you started with a clean template
and ran those three passes, use

```sh
./thrum audio --compare projects/bellhouse/target/audio/bellhouse-2/mix.wav \
  projects/bellhouse/target/audio/bellhouse-3/mix.wav --json
```

Choose **cue:door**. Press **A** and **B** to switch takes at the same instant, even during a loop.
The files line up at the start and keep their original levels. Use the same route and duration.
Any two recordings with the same frame count after conversion to 48 kHz work. Thrum captures
also show changes in named cues and layers. In JSON, `comparison.loudness_lu`, `peak_db` and
`groups[name].change` give B minus A. Group changes use fractions. A missing cue has a null
share and change. `before_at` and `after_at` are seconds into the respective files.

### Check a bank and a saved mix

After the first render, save the following as `projects/bellhouse/bank.json` and run
`./thrum audio projects/bellhouse/bank.json --json`. This checks local files without running a game
or writing a preview. Use an original full-mix WAV. Editors can strip the embedded Thrum report.

```json
{
  "clips": [
    {"path":"assets/sounds/wind.standin.ron","origin":"Thrum Gust","license":"project prototype","channels":1,"looped":true}
  ],
  "max_cooked_bytes": 800000,
  "captures": [
    {"path":"target/audio/bellhouse/mix.wav","require":{"cue:steps":0.75,"cue:bell":0.75,"layer:air":0.35},
     "min_lufs":-28,"max_lufs":-22,"max_peak_dbtp":-2}
  ]
}
```

List each clip once with its origin and licence. Studio checks that you supplied both, without verifying
rights. It reports recording faults and checks seams for entries marked `looped`. A seam needs at least 20 ms.
Set `channels` for mono (1) or stereo (2). The optional budget sums the 48 kHz sound effects including product
headers. A missing size fails a budget check. Streamed music and runtime buffers have separate costs.

One brief can combine `clips`, `captures` and `auditions`. Only briefs with auditions need `--render`.
Exit 0 means the checks passed, 1 means a file or measurement failed and 2 means the brief or command
needs correction. In JSON inspect `ok`, `bank.cooked_bytes`, `bank.fault` and each file's `faults` and
`metrics`. Omit `--json` for a short per-file report.

---

## AI Agent Onboarding (Project-Local, Zero Global Pollution)

Open **Claude Code**, **Codex**, or **Antigravity** directly in `thrum-studio/` — nothing is written to `~/.claude/`,
`~/.codex/`, `~/.gemini/`, or `~/.thrum/`:

- **Instructions:** [`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md) (`@AGENTS.md`).
- **Project-local skills:** `.agents/skills/` and `.claude/skills/` symlink engine skills from
  `engine/.agents/skills/` and authoring and inspection skills from `world-builder/skills/`. Refresh anytime with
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
