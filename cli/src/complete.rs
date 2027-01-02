//! Instant (`<10ms`) dynamic `<TAB>` autocomplete & shell activation (`zsh`, `bash`, `fish`).

use std::path::Path;

use crate::{
    ui::{Refusal, Ui, EXIT_OK},
    workspace::StudioWorkspace,
};

pub const TOP_LEVEL_COMMANDS: &[(&str, &str)] = &[
    // Studio daily workflow
    ("studio", "Start & supervise Character Studio (:5210), Sculpt (:5173) or World (:5747)"),
    ("status", "Inspect running studio services, RunPod GPU lease, submodules & projects"),
    ("doctor", "Audit toolchains, LFS payloads, hooks, skills & .env health"),
    ("setup", "Initialize studio workspace & install dynamic <TAB> shell autocomplete"),
    ("audio", "View a spectrogram or audition a soundscape. Use audio --schema for the JSON brief"),
    ("assets", "Search, list & inspect verified 3D asset kits in assets/"),
    // Studio authoring & contributor bridges
    ("world", "Run Landscapes / Grove terrain, blueprint, query, edit & preview commands"),
    ("craft", "Run Craft character, sculpt audit, hair & walkable building pipelines"),
    ("engine", "Run engine/dev contributor checks (quick, check, gpu-tests, pictures)"),
    ("ws", "Manage submodules, gitlink pins, skill symlinks & project checkouts"),
    ("completions", "Print dynamic shell completion script for zsh, bash, or fish"),
    ("init", "Print one-line shell activation hook (command + dynamic completions)"),
    // Engine Game SDK commands (forwarded with THRUM_ASSETS & THRUM_GAMES pre-wired)
    ("new", "Create a new Thrum game from a starter template"),
    ("run", "Build and play a Thrum game (--mac, --web, --ios, --offscreen)"),
    ("serve", "Host a multiplayer match without a window"),
    ("check", "Validate game rules and cook changed assets (--cook)"),
    ("shot", "Capture a PNG screenshot or film a scripted playthrough"),
    ("export", "Package a game build for --mac, --web, --ios, or --server"),
    ("trace", "Explain one simulation tick (inputs, rules, queries & state diffs)"),
    ("tools", "Open the live Thrum inspector & F1 tools page"),
    ("view", "Open a .glb/.gltf model in Thrum's PBR & clay viewer"),
    ("inspect", "Inspect a model, rig, clip pose, or cooker asset format"),
    ("playtest", "Run automated multi-seed or --explore gameplay verification"),
    ("takes", "Record, mark, compare & replay deterministic game takes"),
    ("cloth", "Inspect or verify deformable cloth companion metadata"),
    ("figure", "Inspect or verify character figure & gait metadata"),
    ("listen", "Capture or inspect game audio output"),
    ("docs", "Read or --search the Thrum SDK book & documentation"),
    ("describe", "Emit machine-readable JSON schemas for commands, tools & capabilities"),
    ("mcp", "Start the Thrum stdio MCP server for coding agents"),
    ("get", "Fetch or manage precompiled Thrum target toolchains"),
    ("editor", "Configure IDE/editor integration for a game package"),
];

pub const GAME_SDK_COMMANDS: &[&str] = &[
    "new", "run", "serve", "check", "shot", "export", "trace", "tools", "mcp", "docs", "inspect",
    "describe", "cloth", "figure", "get", "editor", "view", "listen", "takes", "playtest",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}

impl Shell {
    pub fn parse(s: &str) -> Option<Self> {
        let base = Path::new(s)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(s);
        match base.to_ascii_lowercase().as_str() {
            "zsh" => Some(Self::Zsh),
            "bash" => Some(Self::Bash),
            "fish" => Some(Self::Fish),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Zsh => "zsh",
            Self::Bash => "bash",
            Self::Fish => "fish",
        }
    }

    pub fn detect() -> Self {
        std::env::var("SHELL")
            .ok()
            .and_then(|s| Self::parse(&s))
            .unwrap_or(Self::Zsh)
    }
}

pub fn run_init(ws: &StudioWorkspace, _ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let shell = match args.first() {
        Some(s) => Shell::parse(s).ok_or_else(|| {
            Refusal::usage("unknown-shell", format!("unsupported shell `{s}`"))
                .with_received(s)
                .with_expected("zsh, bash, or fish")
                .with_try_next("thrum init zsh")
        })?,
        None => Shell::detect(),
    };

    let launcher = ws.root.join("thrum");
    let fast_bin = ws.root.join("target/release/thrum-studio");
    print!(
        "{}",
        render_init_script(shell, &launcher.display().to_string(), &fast_bin.display().to_string())
    );
    Ok(EXIT_OK)
}

pub fn run_completions(ws: &StudioWorkspace, _ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let shell = match args.first() {
        Some(s) => Shell::parse(s).ok_or_else(|| {
            Refusal::usage("unknown-shell", format!("unsupported shell `{s}`"))
                .with_received(s)
                .with_expected("zsh, bash, or fish")
                .with_try_next("thrum completions zsh")
        })?,
        None => Shell::detect(),
    };

    let launcher = ws.root.join("thrum");
    let fast_bin = ws.root.join("target/release/thrum-studio");
    print!(
        "{}",
        render_completions_only(shell, &launcher.display().to_string(), &fast_bin.display().to_string())
    );
    Ok(EXIT_OK)
}

fn render_init_script(shell: Shell, launcher: &str, fast_bin: &str) -> String {
    match shell {
        Shell::Zsh => format!(
            r#"# Thrum Studio shell integration (zsh)
thrum() {{
  if [ -x "{fast_bin}" ]; then
    "{fast_bin}" "$@"
  else
    "{launcher}" "$@"
  fi
}}
{comp}"#,
            comp = render_completions_only(Shell::Zsh, launcher, fast_bin)
        ),
        Shell::Bash => format!(
            r#"# Thrum Studio shell integration (bash)
thrum() {{
  if [ -x "{fast_bin}" ]; then
    "{fast_bin}" "$@"
  else
    "{launcher}" "$@"
  fi
}}
{comp}"#,
            comp = render_completions_only(Shell::Bash, launcher, fast_bin)
        ),
        Shell::Fish => format!(
            r#"# Thrum Studio shell integration (fish)
function thrum --description "Thrum Studio unified CLI"
    if test -x "{fast_bin}"
        "{fast_bin}" $argv
    else
        "{launcher}" $argv
    end
end
{comp}"#,
            comp = render_completions_only(Shell::Fish, launcher, fast_bin)
        ),
    }
}

fn render_completions_only(shell: Shell, launcher: &str, fast_bin: &str) -> String {
    match shell {
        Shell::Zsh => format!(
            r#"_thrum_studio_complete() {{
  local bin="{fast_bin}"
  [[ -x "$bin" ]] || bin="{launcher}"
  local -a items
  local line
  local idx=$(( CURRENT - 1 ))
  while IFS= read -r line; do
    [[ -n "$line" ]] && items+=("$line")
  done < <("$bin" __complete zsh "$idx" "${{words[@]}}" 2>/dev/null)
  if (( ${{#items[@]}} > 0 )); then
    _describe -t commands 'thrum' items
  else
    _files
  fi
}}
if (( $+functions[compdef] )); then
  compdef _thrum_studio_complete thrum ./thrum thrum-studio
fi
"#
        ),
        Shell::Bash => format!(
            r#"_thrum_studio_complete() {{
  local bin="{fast_bin}"
  [[ -x "$bin" ]] || bin="{launcher}"
  local IFS=$'\n'
  COMPREPLY=($("$bin" __complete bash "$COMP_CWORD" "${{COMP_WORDS[@]}}" 2>/dev/null))
}}
complete -o default -F _thrum_studio_complete thrum ./thrum thrum-studio
"#
        ),
        Shell::Fish => format!(
            r#"function __thrum_studio_complete
    set -l bin "{fast_bin}"
    test -x "$bin"; or set bin "{launcher}"
    set -l tokens (commandline -opc)
    set -l current (commandline -ct)
    set -l idx (count $tokens)
    "$bin" __complete fish "$idx" $tokens "$current" 2>/dev/null
end
complete -c thrum -f -a "(__thrum_studio_complete)"
complete -c thrum-studio -f -a "(__thrum_studio_complete)"
"#
        ),
    }
}

/// Hidden `<10ms>` responder invoked by the shell on `<TAB>`:
/// `thrum __complete <zsh|bash|fish> <cword_index> <word0> <word1> ...`
pub fn respond_dynamic(ws: Option<&StudioWorkspace>, args: &[String]) -> u8 {
    let Some(shell) = args.first().and_then(|s| Shell::parse(s)) else {
        return EXIT_OK;
    };
    let cword: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let words: &[String] = args.get(2..).unwrap_or(&[]);
    let current = words.get(cword).map(String::as_str).unwrap_or("");
    let prev = if cword > 0 {
        words.get(cword - 1).map(String::as_str).unwrap_or("")
    } else {
        ""
    };
    let subcmd = words.get(1).map(String::as_str).unwrap_or("");

    let candidates = compute_candidates(ws, cword, subcmd, prev, current, words);
    let cur_lower = current.to_ascii_lowercase();

    for (val, desc) in candidates {
        if !current.is_empty() && !val.to_ascii_lowercase().starts_with(&cur_lower) {
            continue;
        }
        match shell {
            Shell::Zsh => {
                let escaped = val.replace(':', "\\:");
                if desc.is_empty() {
                    println!("{escaped}");
                } else {
                    println!("{escaped}:{desc}");
                }
            }
            Shell::Fish => {
                if desc.is_empty() {
                    println!("{val}");
                } else {
                    println!("{val}\t{desc}");
                }
            }
            Shell::Bash => {
                println!("{val}");
            }
        }
    }
    EXIT_OK
}

fn compute_candidates(
    ws: Option<&StudioWorkspace>,
    cword: usize,
    subcmd: &str,
    prev: &str,
    current: &str,
    words: &[String],
) -> Vec<(String, String)> {
    // 1. Value-taking flags completed dynamically across any command
    match prev {
        "--character" | "-c" => {
            if let Some(w) = ws {
                return w
                    .list_dev_characters()
                    .into_iter()
                    .map(|c| (c, "Development character".into()))
                    .collect();
            }
        }
        "--project" | "--game" => {
            if let Some(w) = ws {
                return w
                    .list_projects()
                    .into_iter()
                    .map(|p| (p, "Mounted studio project".into()))
                    .collect();
            }
        }
        "--mode" => {
            return vec![
                ("clay".into(), "Lit bare-clay surface shading".into()),
                ("normal".into(), "Camera/world surface normal inspection".into()),
            ];
        }
        "--view" => {
            return ["front", "front_left", "left", "back_left", "back", "back_right", "right", "front_right"]
                .into_iter()
                .map(|v| (v.into(), "Turntable camera view".into()))
                .collect();
        }
        "--template" => {
            return ["2d", "platformer", "top-down", "3d", "3d-empty", "first-person", "stealth", "multiplayer", "soundscape"]
                .into_iter()
                .map(|t| (t.into(), "Thrum game starter template".into()))
                .collect();
        }
        _ => {}
    }

    // 2. First positional argument: top-level command
    if cword <= 1 {
        let mut out: Vec<(String, String)> = TOP_LEVEL_COMMANDS
            .iter()
            .map(|(k, d)| ((*k).into(), (*d).into()))
            .collect();
        if current.starts_with('-') {
            out.extend([
                ("--help".into(), "Show grouped command reference".into()),
                ("--version".into(), "Show Thrum Studio CLI version".into()),
                ("--json".into(), "Emit machine-readable JSON on stdout".into()),
            ]);
        }
        return out;
    }

    // 3. Subcommand-specific dynamic completions
    match subcmd {
        "studio" => vec![
            ("character".into(), "Character & Reference Studio (:5210)".into()),
            ("sculpt".into(), "3D Sculpt & Normal Inspector (:5173)".into()),
            ("world".into(), "Three.js Landscape Preview (:5747)".into()),
            ("all".into(), "Launch all active studio surfaces together".into()),
            ("status".into(), "Check running studio services & ports".into()),
            ("stop".into(), "Stop background studio services".into()),
            ("logs".into(), "Print recent background service logs".into()),
            ("--offline".into(), "Free offline simulator mode (THRUM_OFFLINE=1)".into()),
            ("--open".into(), "Open surface URL in default browser when ready".into()),
            ("--daemon".into(), "Run in background and return immediately".into()),
            ("--restart".into(), "Restart running studio service(s)".into()),
            ("--character".into(), "Deep-link directly to a character ID".into()),
            ("--port".into(), "Override listening TCP port".into()),
            ("--mode".into(), "Sculpt Inspector shading mode (clay or normal)".into()),
            ("--view".into(), "Sculpt Inspector camera angle".into()),
            ("--project".into(), "Target game project for world preview".into()),
            ("--json".into(), "Output structured JSON receipt".into()),
        ],
        "audio" => vec![
            ("--compare".into(), "Switch between two matching recordings and measure changes".into()),
            ("--schema".into(), "Print the JSON Schema and examples for audio briefs".into()),
            ("--validate".into(), "Check a brief and count game runs without running anything".into()),
            ("--render".into(), "Run the game beside the brief to capture mixes and solos".into()),
            ("--json".into(), "Emit file paths, measurements and faults".into()),
        ],
        "assets" => {
            let third = words.get(2).map(String::as_str).unwrap_or("");
            if cword == 2 {
                let mut v = vec![
                    ("list".into(), "List verified 3D kits in assets/index.json".into()),
                    ("search".into(), "Search kits by ID, label, kind, or biome".into()),
                    ("info".into(), "Show paths, fingerprint & 3D viewer command for a kit".into()),
                ];
                if let Some(w) = ws {
                    for a in w.list_assets() {
                        v.push((a.id, format!("{} ({})", a.label, a.kind)));
                    }
                }
                v
            } else if matches!(third, "info" | "show" | "inspect") && cword == 3 {
                ws.map(|w| {
                    w.list_assets()
                        .into_iter()
                        .map(|a| (a.id, format!("{} [{} · {}]", a.label, a.kind, a.biome)))
                        .collect()
                })
                .unwrap_or_default()
            } else {
                vec![
                    ("--kind".into(), "Filter by kit kind (family, prop, species)".into()),
                    ("--biome".into(), "Filter by biome".into()),
                    ("--json".into(), "Emit JSON output".into()),
                ]
            }
        }
        "setup" => vec![
            ("--shell".into(), "Install `thrum` & dynamic <TAB> completions into shell rc".into()),
            ("--no-shell".into(), "Skip shell rc setup".into()),
            ("--uninstall-shell".into(), "Remove thrum-studio block from shell rc".into()),
            ("--no-build".into(), "Skip building engine thrum-cli if missing".into()),
            ("--json".into(), "Emit JSON setup receipt".into()),
        ],
        "doctor" => vec![
            ("--fix".into(), "Automatically repair hooks, skill symlinks, LFS & engine CLI".into()),
            ("--json".into(), "Emit JSON diagnostic report".into()),
        ],
        "status" => vec![("--json".into(), "Emit JSON workspace snapshot".into())],
        "completions" | "init" => vec![
            ("zsh".into(), "Zsh shell integration".into()),
            ("bash".into(), "Bash shell integration".into()),
            ("fish".into(), "Fish shell integration".into()),
        ],
        "ws" => vec![
            ("setup".into(), "Init submodules, pull LFS, attach main, sync skills".into()),
            ("status".into(), "Inspect git status across root, submodules & projects".into()),
            ("pin".into(), "Verify & stage submodule gitlink updates".into()),
            ("checkout".into(), "Clone showcases or a game repo into projects/".into()),
            ("sync-skills".into(), "Rebuild .agents/skills/ & .claude/skills/ symlinks".into()),
            ("env".into(), "Print THRUM_ASSETS, THRUM_GAMES & PATH exports".into()),
            ("mcp".into(), "Exec engine `thrum mcp` over stdio".into()),
        ],
        "engine" => [
            ("quick", "Format, lint & test only what your edit reaches"),
            ("check", "Full pre-push CPU verification gate"),
            ("check-all", "All CPU tests, script suites & guard controls"),
            ("check-docs", "Verify links, maturity ledger, crate policy & SDK book"),
            ("gpu-tests", "Run GPU tests (--changed, --short, --workspace)"),
            ("long-tests", "Run long & device tests"),
            ("pictures", "Render reference images and compare or --accept"),
            ("selection", "Explain what ./dev check would run for current diff"),
            ("fmt", "Format all Rust crates"),
            ("scene", "Build, cook & open a scene package with live reload"),
            ("starter", "Open the starter scene"),
            ("check-web", "Lint WebGPU browser configurations"),
            ("cargo", "Run Cargo with the engine's pinned compiler"),
        ]
        .into_iter()
        .map(|(k, d)| (k.into(), d.into()))
        .collect(),
        "world" => [
            ("describe", "Inspect Grove commands, schemas, biomes, species & tools"),
            ("doctor", "Identify game profile, worlds & landscape toolchain"),
            ("init", "Initialize editable landscape inputs (grove.json)"),
            ("terrain", "Generate or verify elevation & physical field maps"),
            ("blueprint", "Render contour, route & sightline map (--perspective)"),
            ("why", "Inspect ground, habitat & prefab fit at (x, z)"),
            ("seek", "Suggest nearby sites matching physical terrain ranges"),
            ("field", "Survey habitat coverage, walkability or physical atlas"),
            ("edit", "Non-destructively carve, link, embed, thin or remove"),
            ("embed", "Fit game GLBs & test foundations, doorways & walkways"),
            ("build", "Rebuild changed landscape inputs offline"),
            ("preview", "Walk the local Three.js landscape build (:5747)"),
            ("check", "Verify entire landscape against memory & frame budgets"),
            ("sdk", "Compile worlds & verified kits to public Thrum SDK"),
            ("deliver", "Verify and deliver world to target game"),
            ("list", "Search landscape families & props"),
            ("asset", "Publish standalone family GLBs and materials"),
            ("review", "Inspect exported botanical/prop models"),
        ]
        .into_iter()
        .map(|(k, d)| (k.into(), d.into()))
        .collect(),
        "craft" => [
            ("status", "Inspect local character captures & builds"),
            ("audit", "Run 11-region empirical sculpt fidelity audit (audit_cli)"),
            ("asset", "Plan or manufacture building & street asset packages"),
            ("building", "Build & audit a walkable multi-storey building"),
            ("street", "Assemble & check a street frontage"),
            ("quarter", "Compile an urban quarter"),
            ("hair", "Build, refit or --verify strand/card grooms"),
            ("review", "Prepare offline camera, geometry & evidence review"),
            ("rebuild", "Rebake GLBs and .blend masters offline from cached captures"),
            ("verify", "Run geometry, rig & glTF format validation"),
        ]
        .into_iter()
        .map(|(k, d)| (k.into(), d.into()))
        .collect(),
        "docs" => {
            let mut v = vec![
                ("--search".into(), "Full-text search across Thrum documentation".into()),
                ("--full".into(), "Print complete chapter text".into()),
            ];
            if let Some(w) = ws {
                for (name, desc) in w.list_skills() {
                    v.push((name, desc));
                }
            }
            v
        }
        "run" | "check" | "shot" | "playtest" | "takes" | "trace" | "export" => vec![
            ("--project".into(), "Run against a mounted project in projects/".into()),
            ("--mac".into(), "Target native macOS Metal".into()),
            ("--web".into(), "Target Chrome WebGPU".into()),
            ("--ios".into(), "Target iPhone Simulator".into()),
            ("--offscreen".into(), "Headless execution for agents & tests".into()),
            ("--cook".into(), "Cook changed assets into src/art.rs".into()),
            ("--scene".into(), "Start in a named scene".into()),
            ("--message-format".into(), "Output text or json".into()),
        ],
        _ => Vec::new(),
    }
}
