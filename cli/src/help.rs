//! Categorized 2026 typographic `--help` with runnable examples on root and every studio subcommand.

use crate::ui::Ui;

pub fn print_root_help(ui: &Ui) {
    println!(
        "\n  {} — {}",
        ui.accent("thrum"),
        ui.bold("Unified CLI for Thrum Studio & Game SDK")
    );
    println!(
        "  {}\n",
        ui.dim("Automatically wires THRUM_ASSETS, THRUM_GAMES & PATH across studio & projects.")
    );

    println!("  {}", ui.bold("USAGE"));
    println!("    {} <command> [options]\n", ui.cyan("thrum"));

    section(
        ui,
        "DAILY STUDIO INSTRUMENTS",
        &[
            ("studio [surface]", "Start Character Studio (:5210), Sculpt (:5173), World (:5747) or all"),
            ("status", "Live snapshot of services, RunPod GPU lease, submodules & projects"),
            ("doctor [--fix]", "Audit toolchains, Git LFS, .githooks, skills & .env health"),
            ("setup [--shell]", "Initialize studio workspace & dynamic <TAB> shell autocomplete"),
            ("audio <file>", "View a spectrogram or audition a soundscape from a JSON brief"),
            ("assets [cmd|id]", "Browse, search & inspect verified 3D kits in assets/"),
        ],
    );

    section(
        ui,
        "GAME SDK (PLAY & PROVE — WORKS IN ANY PROJECT)",
        &[
            ("new <folder>", "Create a new Thrum game (--template 2d|3d|first-person|multiplayer|soundscape)"),
            ("run [flags]", "Build & play (--mac, --web, --ios, --offscreen, --project <name>)"),
            ("check [--cook]", "Validate rules & cook changed assets into src/art.rs"),
            ("shot <out>", "Capture a frame PNG or film a scripted playthrough"),
            ("playtest", "Run multi-seed scenarios or --explore automated playtesting"),
            ("takes", "Record, mark, compare & restore deterministic game takes"),
            ("trace", "Explain one simulation tick (inputs, rules, queries & state diffs)"),
            ("view <model>", "Open any .glb/.gltf in Thrum's PBR & clay viewer"),
            ("inspect [file]", "Inspect a model, rig, clip pose, cloth or figure"),
            ("tools", "Open the live Thrum F1 inspector page"),
            ("export", "Package a player build (--mac, --web, --ios, --server)"),
        ],
    );

    section(
        ui,
        "WORLD BUILDER & ENGINE BRIDGES",
        &[
            ("world <cmd>", "Landscapes / Grove CLI (describe, terrain, blueprint, why, seek, edit, preview)"),
            ("craft <cmd>", "Characters, sculpt audit (`craft audit`), hair & walkable buildings"),
            ("engine <cmd>", "Engine contributor runner (`quick`, `check`, `gpu-tests`, `pictures`)"),
            ("ws <cmd>", "Submodule & repo plumbing (`pin`, `checkout`, `sync-skills`, `env`)"),
        ],
    );

    section(
        ui,
        "DOCS, INTROSPECTION & SHELL",
        &[
            ("docs [topic]", "Read or `--search <words>` across the Thrum SDK book & skills"),
            ("describe [sec]", "Machine-readable JSON schemas for commands, MCP tools & errors"),
            ("completions", "Print dynamic <TAB> completion script (`zsh`, `bash`, `fish`)"),
            ("mcp", "Start stdio MCP server for Claude Code, Codex & Antigravity"),
        ],
    );

    println!("  {}", ui.bold("GLOBAL FLAGS"));
    flag_row(ui, "-h, --help", "Show help & copy-pasteable examples for any command");
    flag_row(ui, "-V, --version", "Print Thrum Studio CLI version");
    flag_row(ui, "--json", "Emit one structured JSON document on stdout (refusals included)");
    flag_row(ui, "--plain", "Disable colours, spinners, and terminal hyperlinks");
    flag_row(ui, "--no-input", "Never prompt interactively on stdin");

    println!("\n  {}", ui.bold("EXAMPLES"));
    example(ui, "Start the Character & Reference Studio (:5210) and open it in your browser", "thrum studio --open");
    example(ui, "Run Character Studio in free offline dry-run mode (zero paid API/GPU spend)", "thrum studio --offline");
    example(ui, "Open Sculpt Inspector directly on Mara Stage 0 bare clay", "thrum studio sculpt --character mara --open");
    example(ui, "Enable `thrum` + instant dynamic <TAB> completions in your shell", "./thrum setup --shell");
    example(ui, "Check a mounted showcase game directly from the studio root", "thrum check --cook --project showcases/lowwater");
    println!();
}

pub fn print_subcommand_help(ui: &Ui, cmd: &str) -> bool {
    match cmd {
        "studio" => {
            header(ui, "thrum studio", "Start and supervise local Thrum authoring instruments");
            println!("  {}\n    thrum studio [character|sculpt|world|all|status|stop|logs] [options]\n", ui.bold("USAGE"));
            section(
                ui,
                "SURFACES & ACTIONS",
                &[
                    ("character", "Character & Reference Studio on http://127.0.0.1:5210 (default)"),
                    ("sculpt", "3D Sculpt & Normal Inspector on http://127.0.0.1:5173"),
                    ("world", "Three.js Landscape Walk Preview on http://127.0.0.1:5747"),
                    ("all", "Launch all available surfaces together under one supervisor"),
                    ("status", "Inspect active studio ports, URLs & RunPod GPU tunnels"),
                    ("stop [surface]", "Gracefully stop background (`--daemon`) studio services"),
                    ("logs [surface]", "Tail recent logs from a background studio service"),
                ],
            );
            println!("  {}", ui.bold("OPTIONS"));
            flag_row(ui, "--offline", "Force THRUM_OFFLINE=1 (free studio simulator, zero paid spend)");
            flag_row(ui, "-o, --open", "Open active URL(s) in default browser once healthy");
            flag_row(ui, "-d, --daemon", "Run in background, write PID receipt & return immediately");
            flag_row(ui, "--restart", "Stop existing managed service(s) before starting");
            flag_row(ui, "-c, --character <id>", "Deep-link directly to a dev character (blocks sealed holdouts)");
            flag_row(ui, "--stage <stage>", "Character stage or sculpt stage index (e.g. `0` or `sheets`)");
            flag_row(ui, "--view <view>", "Sculpt camera view (`front`, `left`, `back`, `right`, …)");
            flag_row(ui, "--mode <clay|normal>", "Sculpt Inspector surface shading mode");
            flag_row(ui, "-p, --port <port>", "Override TCP port for a single surface");
            flag_row(ui, "--project <name>", "Mounted game folder with `grove.json` for `world` preview");
            flag_row(ui, "--json", "Emit structured JSON readiness receipt on stdout");
            println!("\n  {}", ui.bold("EXAMPLES"));
            example(ui, "Start Character Studio on :5210", "thrum studio");
            example(ui, "Start Character Studio offline in the background and print JSON", "thrum studio --offline --daemon --json");
            example(ui, "Open Mara Stage 0 normal map in Sculpt Inspector", "thrum studio sculpt --character mara --mode normal --open");
            example(ui, "Stop all background studio services", "thrum studio stop");
            println!();
            true
        }
        "status" => {
            header(ui, "thrum status", "Live workspace snapshot across services, RunPod, submodules & projects");
            println!("  {}\n    thrum status [--json]\n", ui.bold("USAGE"));
            example(ui, "Human-readable workspace overview", "thrum status");
            example(ui, "Machine-readable JSON snapshot for scripts & agents", "thrum status --json");
            println!();
            true
        }
        "doctor" => {
            header(ui, "thrum doctor", "Verify Rust, Engine CLI, Python/bpy, Node, Git LFS, hooks, skills & .env");
            println!("  {}\n    thrum doctor [--fix] [--json]\n", ui.bold("USAGE"));
            flag_row(ui, "--fix", "Automatically repair .githooks, skill symlinks, missing LFS & engine CLI");
            flag_row(ui, "--json", "Emit structured JSON health report");
            println!("\n  {}", ui.bold("EXAMPLES"));
            example(ui, "Run full workspace diagnostics", "thrum doctor");
            example(ui, "Auto-repair hooks, skill symlinks, LFS & missing CLI build", "thrum doctor --fix");
            println!();
            true
        }
        "setup" => {
            header(ui, "thrum setup", "One-command studio bring-up & dynamic <TAB> shell autocomplete installer");
            println!("  {}\n    thrum setup [--shell | --no-shell | --uninstall-shell] [--no-build] [--json]\n", ui.bold("USAGE"));
            flag_row(ui, "--shell", "Install `thrum` & dynamic <TAB> completions into ~/.zshrc / ~/.bashrc / fish");
            flag_row(ui, "--no-shell", "Skip shell rc prompt");
            flag_row(ui, "--uninstall-shell", "Cleanly remove the thrum-studio block from your shell rc");
            flag_row(ui, "--no-build", "Skip building engine `thrum-cli` if missing");
            println!("\n  {}", ui.bold("EXAMPLES"));
            example(ui, "Set up workspace and enable dynamic <TAB> completions", "./thrum setup --shell");
            example(ui, "Activate completions in current shell without editing files", "eval \"$(./thrum init zsh)\"");
            println!();
            true
        }
        "audio" => {
            header(ui, "thrum audio", "Inspect recordings, game soundscapes and their spectrograms");
            println!("  thrum audio <clip.wav|clip.ogg|clip.standin.ron> [--json]");
            println!("  thrum audio --compare <before.wav> <after.wav> [--json]");
            println!("  thrum audio <brief.json> [--validate|--render] [--json]");
            println!("  thrum audio --schema\n");
            println!("  --schema prints JSON Schema and examples for the brief.");
            println!("  --validate checks the brief and counts runs without opening clips or running a game.");
            println!("  A single file gets an offline player and spectrogram under target/audio.");
            println!("  --compare lines up equal-length recordings from the start. Use A and B");
            println!("  to switch at the same moment. JSON reports level and cue changes.");
            println!("  Paths are relative to the brief. Each capture comes from thrum listen.");
            println!("  With --render, auditions run the game beside the brief and save mixes");
            println!("  and solos in new folders under target/audio. Only run trusted games.");
            println!("  Open listen.html to compare sources, jump to events and loop a selection.");
            println!("  Name a recording (sounds/wind), cue (cue:steps), layer (layer:air)");
            println!("  or individual source (cue[2]:steps) in solos and require.");
            println!("  Try ./thrum new projects/bellhouse --template soundscape");
            println!("  then ./thrum audio projects/bellhouse/audio.json --render");
            println!("  Exit 1 means a file or mix failed. See README.md for the brief format.");
            println!(r#"  {{"clips":[{{"path":"wind.wav","looped":true,"origin":"field","license":"own"}}],"captures":[{{"path":"tower.wav","require":{{"sounds/bell":0.55}}}}]}}"#);
            true
        }
        "assets" => {
            header(ui, "thrum assets", "Explore verified MIT/CC0 3D asset kits in assets/index.json");
            println!("  {}\n    thrum assets [list | search <query> | info <id>] [--kind <k>] [--biome <b>] [--json]\n", ui.bold("USAGE"));
            println!("  {}", ui.bold("EXAMPLES"));
            example(ui, "List all verified kits", "thrum assets list");
            example(ui, "Filter prop kits only", "thrum assets list --kind prop");
            example(ui, "Search kits matching 'trail' or 'board'", "thrum assets search trail");
            example(ui, "Inspect a specific kit & get its 3D viewer command", "thrum assets info rock");
            println!();
            true
        }
        "completions" | "init" => {
            header(ui, &format!("thrum {cmd}"), "Shell activation and dynamic <10ms> <TAB> completion scripts");
            println!("  {}\n    thrum {cmd} [zsh|bash|fish]\n", ui.bold("USAGE"));
            example(ui, "Activate `thrum` + completions in your current zsh session", "eval \"$(./thrum init zsh)\"");
            example(ui, "Persist into your shell rc automatically", "./thrum setup --shell");
            println!();
            true
        }
        _ => false,
    }
}

fn header(ui: &Ui, title: &str, subtitle: &str) {
    println!("\n  {} — {}\n", ui.accent(title), ui.bold(subtitle));
}

fn section(ui: &Ui, heading: &str, rows: &[(&str, &str)]) {
    println!("  {}", ui.bold(heading));
    for (cmd, desc) in rows {
        println!("    {:<24} {}", ui.cyan(cmd), desc);
    }
    println!();
}

fn flag_row(ui: &Ui, flag: &str, desc: &str) {
    println!("    {:<24} {}", ui.cyan(flag), desc);
}

fn example(ui: &Ui, comment: &str, cmd: &str) {
    println!("    {}", ui.dim(&format!("# {comment}")));
    println!("    {} {}\n", ui.dim("$"), ui.accent(cmd));
}
