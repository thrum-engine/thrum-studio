//! Local authoring service supervisor (`thrum studio`).
//!
//! Manages:
//! - `character` (`:5210`): Character & Reference Studio (`python -m thrum_pipeline.playground`)
//! - `sculpt`    (`:5173`): 3D Sculpt & Normal Inspector (`npm --prefix craft run dev`)
//! - `world`     (`:5747`): Landscape Three.js Walk Preview (`node .../grove/cli.mjs preview`)
//! - `all`                : Starts all available surfaces together under one supervisor

use std::{
    env,
    fs::{self, File},
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    ui::{Refusal, Spinner, Ui, EXIT_OK},
    workspace::{
        guard_holdout_subject, port_is_listening, StudioWorkspace, PORT_CHARACTER_STUDIO,
        PORT_SCULPT_INSPECTOR, PORT_WORLD_PREVIEW,
    },
};

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_termination_signal(_sig: libc::c_int) {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    Character,
    Sculpt,
    World,
}

impl Surface {
    pub fn key(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Sculpt => "sculpt",
            Self::World => "world",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Character => "Character & Reference Studio",
            Self::Sculpt => "Sculpt Inspector",
            Self::World => "Landscape Preview",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Character => PORT_CHARACTER_STUDIO,
            Self::Sculpt => PORT_SCULPT_INSPECTOR,
            Self::World => PORT_WORLD_PREVIEW,
        }
    }

    pub fn parse(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "character" | "characters" | "playground" | "cast" | "references" => {
                Some(Self::Character)
            }
            "sculpt" | "inspector" => Some(Self::Sculpt),
            "world" | "landscape" | "landscapes" | "grove" | "preview" => Some(Self::World),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceReceipt {
    pub surface: Surface,
    pub pid: u32,
    pub port: u16,
    pub url: String,
    pub offline: bool,
    pub log_file: String,
    pub started_unix_s: u64,
}

#[derive(Debug, Default)]
pub struct StudioArgs {
    pub action: StudioAction,
    pub surfaces: Vec<Surface>,
    pub all: bool,
    pub offline: bool,
    pub open: bool,
    pub daemon: bool,
    pub restart: bool,
    pub no_reload: bool,
    pub port: Option<u16>,
    pub character: Option<String>,
    pub stage: Option<String>,
    pub view: Option<String>,
    pub mode: Option<String>,
    pub project: Option<String>,
    pub world_name: Option<String>,
    pub tail_lines: usize,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum StudioAction {
    #[default]
    Start,
    Stop,
    Status,
    Logs,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceLiveStatus {
    pub surface: Surface,
    pub title: &'static str,
    pub port: u16,
    pub url: String,
    pub listening: bool,
    pub managed_pid: Option<u32>,
    pub offline: Option<bool>,
    pub log_file: Option<String>,
}

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: Vec<String>) -> Result<u8, Refusal> {
    let parsed = parse_studio_args(&args)?;

    if let Some(ch) = &parsed.character {
        guard_holdout_subject(ch)?;
    }

    match parsed.action {
        StudioAction::Status => run_status(ws, ui),
        StudioAction::Stop => run_stop(ws, ui, &parsed),
        StudioAction::Logs => run_logs(ws, ui, &parsed),
        StudioAction::Start => run_start(ws, ui, &parsed),
    }
}

fn parse_studio_args(args: &[String]) -> Result<StudioArgs, Refusal> {
    let mut out = StudioArgs {
        tail_lines: 60,
        ..StudioArgs::default()
    };
    let mut it = args.iter().peekable();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "stop" | "--stop" => out.action = StudioAction::Stop,
            "status" | "--status" => out.action = StudioAction::Status,
            "logs" | "--logs" => out.action = StudioAction::Logs,
            "all" | "--all" => out.all = true,
            "--offline" => out.offline = true,
            "--open" | "-o" => out.open = true,
            "--daemon" | "-d" | "--background" => out.daemon = true,
            "--restart" => out.restart = true,
            "--no-reload" => out.no_reload = true,
            "--port" | "-p" => {
                let val = next_val(&mut it, arg)?;
                let p = val.parse::<u16>().ok().filter(|&p| p > 0).ok_or_else(|| {
                    Refusal::usage("invalid-port", format!("`{val}` is not a valid TCP port"))
                        .with_received(val)
                        .with_expected("an integer port between 1 and 65535 (e.g. 5210)")
                })?;
                out.port = Some(p);
            }
            "--character" | "-c" => out.character = Some(next_val(&mut it, arg)?),
            "--stage" => out.stage = Some(next_val(&mut it, arg)?),
            "--view" => out.view = Some(next_val(&mut it, arg)?),
            "--mode" => {
                let m = next_val(&mut it, arg)?;
                let normalized = if m == "normals" { "normal".into() } else { m };
                out.mode = Some(normalized);
            }
            "--project" | "--game" => out.project = Some(next_val(&mut it, arg)?),
            "--world" => out.world_name = Some(next_val(&mut it, arg)?),
            "--lines" | "-n" => {
                let val = next_val(&mut it, arg)?;
                out.tail_lines = val.parse::<usize>().unwrap_or(60).clamp(1, 2000);
            }
            other if other.starts_with('-') => {
                return Err(Refusal::usage(
                    "unknown-flag",
                    format!("unknown option `{other}` for `thrum studio`"),
                )
                .with_received(other)
                .with_expected(
                    "--offline, --open, --daemon, --stop, --status, --logs, --character, --port",
                )
                .with_try_next("thrum studio --help"));
            }
            token => {
                if let Some(s) = Surface::parse(token) {
                    if !out.surfaces.contains(&s) {
                        out.surfaces.push(s);
                    }
                } else {
                    return Err(Refusal::usage(
                        "unknown-surface",
                        format!("unknown studio surface `{token}`"),
                    )
                    .with_received(token)
                    .with_expected("character, sculpt, world, all (or stop, status, logs)")
                    .with_try_next("thrum studio")
                    .with_try_next("thrum studio sculpt --character mara --open"));
                }
            }
        }
    }

    if env::var("THRUM_OFFLINE").as_deref() == Ok("1") {
        out.offline = true;
    }

    if out.port.is_some() && (out.all || out.surfaces.len() > 1) {
        return Err(Refusal::usage(
            "ambiguous-port",
            "`--port` can only be set when starting a single studio surface",
        )
        .with_try_next("thrum studio character --port 5210"));
    }

    Ok(out)
}

fn next_val<'a, I>(it: &mut I, flag: &str) -> Result<String, Refusal>
where
    I: Iterator<Item = &'a String>,
{
    it.next().cloned().ok_or_else(|| {
        Refusal::usage("missing-value", format!("`{flag}` requires a value"))
            .with_try_next("thrum studio --help")
    })
}

pub fn inspect_services(ws: &StudioWorkspace) -> Vec<ServiceLiveStatus> {
    [Surface::Character, Surface::Sculpt, Surface::World]
        .into_iter()
        .map(|surface| {
            let receipt = read_receipt(ws, surface);
            let port = receipt
                .as_ref()
                .map(|r| r.port)
                .unwrap_or_else(|| surface.default_port());
            let listening = port_is_listening(port);
            let alive_pid = receipt
                .as_ref()
                .map(|r| r.pid)
                .filter(|&pid| pid_is_alive(pid));
            let url = receipt
                .as_ref()
                .filter(|_| listening)
                .map(|r| r.url.clone())
                .unwrap_or_else(|| default_url(surface, port));
            ServiceLiveStatus {
                surface,
                title: surface.title(),
                port,
                url,
                listening,
                managed_pid: alive_pid,
                offline: receipt.as_ref().map(|r| r.offline),
                log_file: receipt.as_ref().map(|r| r.log_file.clone()),
            }
        })
        .collect()
}

fn run_status(ws: &StudioWorkspace, ui: &Ui) -> Result<u8, Refusal> {
    let services = inspect_services(ws);
    let runpod = ws.inspect_runpod();
    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "services": services,
            "runpod": runpod,
        }));
        return Ok(EXIT_OK);
    }

    println!("\n  {}", ui.bold("THRUM STUDIO SERVICES"));
    for svc in &services {
        let dot = if svc.listening {
            ui.green("●")
        } else {
            ui.dim("○")
        };
        let state = if svc.listening {
            let mode = match svc.offline {
                Some(true) => " (offline simulator)",
                _ => "",
            };
            format!("{}{mode}", ui.url(false, &svc.url))
        } else {
            ui.dim(&format!("stopped (:{})", svc.port))
        };
        println!("    {dot} {:<30} {state}", svc.title);
    }
    print_runpod_banner(ui, &runpod, false);
    println!();
    Ok(EXIT_OK)
}

fn run_stop(ws: &StudioWorkspace, ui: &Ui, args: &StudioArgs) -> Result<u8, Refusal> {
    let targets = if args.surfaces.is_empty() || args.all {
        vec![Surface::Character, Surface::Sculpt, Surface::World]
    } else {
        args.surfaces.clone()
    };

    let mut stopped = Vec::new();
    for surface in targets {
        if let Some(receipt) = read_receipt(ws, surface) {
            if pid_is_alive(receipt.pid) {
                terminate_process_group(receipt.pid);
                wait_for_port_close(receipt.port, Duration::from_secs(3));
                stopped.push(json!({
                    "surface": surface.key(),
                    "pid": receipt.pid,
                    "port": receipt.port,
                }));
                if !ui.json {
                    eprintln!(
                        "  {} Stopped {} (pid {}, :{})",
                        ui.green_err("✓"),
                        surface.title(),
                        receipt.pid,
                        receipt.port
                    );
                }
            }
            let _ = fs::remove_file(receipt_path(ws, surface));
        }
    }

    if ui.json {
        ui.print_json(&json!({ "ok": true, "stopped": stopped }));
    } else if stopped.is_empty() {
        eprintln!(
            "  {} No managed background studio services were running.",
            ui.dim_err("○")
        );
    }
    Ok(EXIT_OK)
}

fn run_logs(ws: &StudioWorkspace, ui: &Ui, args: &StudioArgs) -> Result<u8, Refusal> {
    let surface = args.surfaces.first().copied().unwrap_or(Surface::Character);
    let log_path = ws
        .service_state_dir()
        .join(format!("{}.log", surface.key()));
    if !log_path.is_file() {
        return Err(Refusal::usage(
            "no-service-log",
            format!("no background log found for `{}`", surface.key()),
        )
        .with_try_next(format!("thrum studio {} --daemon", surface.key())));
    }
    let content = fs::read_to_string(&log_path).unwrap_or_default();
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(args.tail_lines);
    let tail = &lines[start..];
    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "surface": surface.key(),
            "log_file": log_path,
            "lines": tail,
        }));
    } else {
        for line in tail {
            println!("{line}");
        }
    }
    Ok(EXIT_OK)
}

struct SpawnPlan {
    surface: Surface,
    port: u16,
    url: String,
    cwd: PathBuf,
    program: String,
    argv: Vec<String>,
}

fn build_plan(
    ws: &StudioWorkspace,
    surface: Surface,
    args: &StudioArgs,
) -> Result<SpawnPlan, Refusal> {
    let port = args.port.unwrap_or_else(|| surface.default_port());
    match surface {
        Surface::Character => {
            let py = ws.craft_python();
            if !py.is_file() {
                return Err(Refusal::runtime(
                    "missing-craft-venv",
                    format!(
                        "Python 3.13 environment missing at `{}`",
                        py.display()
                    ),
                )
                .with_expected("world-builder/craft/.venv with requirements.txt installed")
                .with_try_next("thrum doctor")
                .with_try_next(
                    "uv venv --python 3.13 world-builder/craft/.venv && uv pip install --python world-builder/craft/.venv/bin/python -r world-builder/craft/requirements.txt",
                ));
            }
            let mut argv = vec![
                "-m".into(),
                "thrum_pipeline.playground".into(),
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                port.to_string(),
            ];
            if args.no_reload || args.daemon {
                argv.push("--no-reload".into());
            }
            let url = match (&args.character, &args.stage) {
                (Some(ch), Some(st)) => format!("http://127.0.0.1:{port}/characters/{ch}/{st}"),
                (Some(ch), None) => format!("http://127.0.0.1:{port}/characters/{ch}"),
                (None, _) => format!("http://127.0.0.1:{port}"),
            };
            Ok(SpawnPlan {
                surface,
                port,
                url,
                cwd: ws.root.join("world-builder/craft"),
                program: py.display().to_string(),
                argv,
            })
        }
        Surface::Sculpt => {
            let craft_dir = ws.root.join("world-builder/craft");
            if !craft_dir.join("node_modules").is_dir() {
                return Err(Refusal::runtime(
                    "missing-craft-node-modules",
                    "Node dependencies are not installed in `world-builder/craft`",
                )
                .with_try_next("npm --prefix world-builder/craft ci --ignore-scripts --no-fund --no-audit"));
            }
            let argv = vec![
                "run".into(),
                "dev".into(),
                "--".into(),
                "--port".into(),
                port.to_string(),
                "--strictPort".into(),
            ];
            let url = build_sculpt_url(
                port,
                args.character.as_deref(),
                args.stage.as_deref(),
                args.view.as_deref(),
                args.mode.as_deref(),
            );
            Ok(SpawnPlan {
                surface,
                port,
                url,
                cwd: craft_dir,
                program: "npm".into(),
                argv,
            })
        }
        Surface::World => {
            let landscapes_dir = ws.root.join("world-builder/landscapes");
            let cli_mjs = landscapes_dir.join("factory/scripts/grove/cli.mjs");
            if !cli_mjs.is_file() {
                return Err(Refusal::runtime(
                    "missing-grove-cli",
                    format!("Grove CLI not found at `{}`", cli_mjs.display()),
                ));
            }
            let game_dir = resolve_world_game_dir(ws, args.project.as_deref())?;
            let mut argv = vec![
                cli_mjs.display().to_string(),
                "preview".into(),
            ];
            if let Some(w) = &args.world_name {
                argv.push(w.clone());
            }
            argv.push("--port".into());
            argv.push(port.to_string());
            argv.push("--game".into());
            argv.push(game_dir.display().to_string());

            Ok(SpawnPlan {
                surface,
                port,
                url: format!("http://127.0.0.1:{port}"),
                cwd: landscapes_dir,
                program: "node".into(),
                argv,
            })
        }
    }
}

fn resolve_world_game_dir(
    ws: &StudioWorkspace,
    explicit_project: Option<&str>,
) -> Result<PathBuf, Refusal> {
    if let Some(proj) = explicit_project {
        let dir = ws.resolve_project_dir(proj)?;
        if dir.join("grove.json").is_file() {
            return Ok(dir);
        }
        return Err(Refusal::usage(
            "missing-grove-json",
            format!("project `{}` has no `grove.json` landscape recipe", dir.display()),
        )
        .with_try_next(format!("thrum world init thrum --game {}", dir.display())));
    }

    if ws.cwd.join("grove.json").is_file() {
        return Ok(ws.cwd.clone());
    }

    // Check mounted projects for one containing grove.json
    for proj in ws.list_projects() {
        let candidate = ws.root.join("projects").join(&proj);
        if candidate.join("grove.json").is_file() {
            return Ok(candidate);
        }
    }

    Err(Refusal::usage(
        "no-landscape-project",
        "no project with `grove.json` was specified or found in the current directory",
    )
    .with_expected("run inside a game folder containing `grove.json` or pass `--project <name>`")
    .with_try_next("thrum world init thrum --game projects/my-world"))
}

fn run_start(ws: &StudioWorkspace, ui: &Ui, args: &StudioArgs) -> Result<u8, Refusal> {
    let requested = if args.all {
        let mut v = vec![Surface::Character, Surface::Sculpt];
        if resolve_world_game_dir(ws, args.project.as_deref()).is_ok() {
            v.push(Surface::World);
        }
        v
    } else if args.surfaces.is_empty() {
        vec![Surface::Character]
    } else {
        args.surfaces.clone()
    };

    if args.restart {
        let stop_args = StudioArgs {
            surfaces: requested.clone(),
            ..StudioArgs::default()
        };
        let _ = run_stop(ws, ui, &stop_args);
    }

    let mut plans = Vec::new();
    let mut already_up = Vec::new();

    for surface in requested {
        let plan = build_plan(ws, surface, args)?;
        if port_is_listening(plan.port) {
            already_up.push(plan);
        } else {
            plans.push(plan);
        }
    }

    let runpod = ws.inspect_runpod();

    // If every requested surface is already up, report immediately and open if asked!
    if plans.is_empty() {
        if ui.json {
            let items: Vec<_> = already_up
                .iter()
                .map(|p| {
                    json!({
                        "surface": p.surface.key(),
                        "port": p.port,
                        "url": p.url,
                        "already_running": true,
                    })
                })
                .collect();
            ui.print_json(&json!({ "ok": true, "services": items }));
        } else {
            for p in &already_up {
                eprintln!(
                    "  {} {} is already running → {}",
                    ui.green_err("●"),
                    ui.bold_err(p.surface.title()),
                    ui.url(true, &p.url)
                );
                if args.open {
                    maybe_open_browser(&p.url);
                }
            }
            print_runpod_banner(ui, &runpod, true);
        }
        return Ok(EXIT_OK);
    }

    // In JSON mode, always run non-blocking (`--daemon`) so agent callers never hang!
    if args.daemon || ui.json {
        return start_daemon(ws, ui, args, plans, already_up);
    }

    start_foreground(ws, ui, args, plans, already_up)
}

fn start_daemon(
    ws: &StudioWorkspace,
    ui: &Ui,
    args: &StudioArgs,
    plans: Vec<SpawnPlan>,
    already_up: Vec<SpawnPlan>,
) -> Result<u8, Refusal> {
    let state_dir = ws.service_state_dir();
    fs::create_dir_all(&state_dir).map_err(|e| {
        Refusal::runtime(
            "io-error",
            format!("failed to create `{}`: {e}", state_dir.display()),
        )
    })?;

    let env_pairs = ws.child_env(args.offline);
    let mut receipts = Vec::new();

    for plan in plans {
        let spin = Spinner::start(
            *ui,
            format!("Starting {} on :{}…", plan.surface.title(), plan.port),
        );
        let log_path = state_dir.join(format!("{}.log", plan.surface.key()));
        let log_out = File::create(&log_path).map_err(|e| {
            Refusal::runtime("io-error", format!("failed to open log file: {e}"))
        })?;
        let log_err = log_out.try_clone().map_err(|e| {
            Refusal::runtime("io-error", format!("failed to clone log handle: {e}"))
        })?;

        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.argv)
            .current_dir(&plan.cwd)
            .envs(env_pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .env("THRUM_STUDIO_PORT", plan.port.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_out))
            .stderr(Stdio::from(log_err))
            .process_group(0);

        let mut child = cmd.spawn().map_err(|e| {
            Refusal::runtime(
                "spawn-failed",
                format!("failed to launch `{}`: {e}", plan.program),
            )
        })?;
        let pid = child.id();

        if !wait_for_service_ready(&mut child, plan.port, Duration::from_secs(18)) {
            spin.finish_err(format!("{} failed to listen on :{}", plan.surface.title(), plan.port));
            terminate_process_group(pid);
            let tail = fs::read_to_string(&log_path)
                .unwrap_or_default()
                .lines()
                .rev()
                .take(12)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n    ");
            return Err(Refusal::runtime(
                "startup-failed",
                format!(
                    "{} exited or timed out before opening port {}{}",
                    plan.surface.title(),
                    plan.port,
                    if tail.is_empty() {
                        String::new()
                    } else {
                        format!("\n    {tail}")
                    }
                ),
            )
            .with_try_next(format!("thrum studio logs {}", plan.surface.key())));
        }

        let receipt = ServiceReceipt {
            surface: plan.surface,
            pid,
            port: plan.port,
            url: plan.url.clone(),
            offline: args.offline,
            log_file: log_path.display().to_string(),
            started_unix_s: unix_now(),
        };
        write_receipt(ws, &receipt)?;
        spin.finish_ok(format!(
            "{} ready → {}{}",
            plan.surface.title(),
            ui.url(true, &plan.url),
            if args.offline {
                format!(" {}", ui.amber_err("[offline simulator]"))
            } else {
                String::new()
            }
        ));
        if args.open {
            maybe_open_browser(&plan.url);
        }
        receipts.push(receipt);
    }

    if ui.json {
        let mut all_services: Vec<_> = receipts
            .iter()
            .map(|r| {
                json!({
                    "surface": r.surface.key(),
                    "pid": r.pid,
                    "port": r.port,
                    "url": r.url,
                    "offline": r.offline,
                    "log_file": r.log_file,
                    "already_running": false,
                })
            })
            .collect();
        for p in &already_up {
            all_services.push(json!({
                "surface": p.surface.key(),
                "port": p.port,
                "url": p.url,
                "already_running": true,
            }));
        }
        ui.print_json(&json!({
            "ok": true,
            "mode": "daemon",
            "services": all_services,
        }));
    } else {
        eprintln!(
            "  {} Stop anytime with {} or view logs with {}",
            ui.dim_err("↳"),
            ui.accent_err("thrum studio stop"),
            ui.accent_err("thrum studio logs")
        );
        print_runpod_banner(ui, &ws.inspect_runpod(), true);
    }

    Ok(EXIT_OK)
}

fn start_foreground(
    ws: &StudioWorkspace,
    ui: &Ui,
    args: &StudioArgs,
    plans: Vec<SpawnPlan>,
    already_up: Vec<SpawnPlan>,
) -> Result<u8, Refusal> {
    install_signal_handlers();
    let env_pairs = ws.child_env(args.offline);
    let mut children: Vec<(Surface, Child)> = Vec::new();
    let mut log_threads = Vec::new();
    let quiet_until_ready = Arc::new(AtomicBool::new(true));

    eprintln!();
    for p in &already_up {
        eprintln!(
            "  {} {} already running → {}",
            ui.green_err("●"),
            ui.bold_err(p.surface.title()),
            ui.url(true, &p.url)
        );
        if args.open {
            maybe_open_browser(&p.url);
        }
    }

    for plan in &plans {
        let spin = Spinner::start(
            *ui,
            format!("Starting {} on :{}…", plan.surface.title(), plan.port),
        );
        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.argv)
            .current_dir(&plan.cwd)
            .envs(env_pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .env("THRUM_STUDIO_PORT", plan.port.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                spin.finish_err(format!("Failed to launch {}", plan.surface.title()));
                cleanup_children(&mut children);
                return Err(Refusal::runtime(
                    "spawn-failed",
                    format!("failed to start `{}`: {e}", plan.program),
                ));
            }
        };

        let tag = format!("[{}]", plan.surface.key());
        if let Some(out) = child.stdout.take() {
            log_threads.push(spawn_log_forwarder(*ui, tag.clone(), out, Arc::clone(&quiet_until_ready)));
        }
        if let Some(err) = child.stderr.take() {
            log_threads.push(spawn_log_forwarder(*ui, tag, err, Arc::clone(&quiet_until_ready)));
        }

        if !wait_for_service_ready(&mut child, plan.port, Duration::from_secs(18)) {
            spin.finish_err(format!("{} failed to open :{}", plan.surface.title(), plan.port));
            terminate_process_group(child.id());
            cleanup_children(&mut children);
            return Err(Refusal::runtime(
                "startup-failed",
                format!("{} exited before listening on port {}", plan.surface.title(), plan.port),
            ));
        }

        spin.finish_ok(format!(
            "{} → {}{}",
            ui.bold_err(plan.surface.title()),
            ui.url(true, &plan.url),
            if args.offline {
                format!("  {}", ui.amber_err("[offline simulator · zero paid spend]"))
            } else {
                String::new()
            }
        ));
        if args.open {
            maybe_open_browser(&plan.url);
        }
        children.push((plan.surface, child));
    }

    print_runpod_banner(ui, &ws.inspect_runpod(), true);
    eprintln!(
        "  {}\n",
        ui.dim_err("Streaming logs · Press Ctrl-C to stop cleanly (or use --daemon for background mode)")
    );
    quiet_until_ready.store(false, Ordering::SeqCst);

    while !SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
        let mut all_exited = true;
        for (_, child) in &mut children {
            match child.try_wait() {
                Ok(None) => all_exited = false,
                _ => {}
            }
        }
        if all_exited {
            break;
        }
        thread::sleep(Duration::from_millis(120));
    }

    eprintln!("\n  {} Stopping studio services…", ui.dim_err("○"));
    cleanup_children(&mut children);
    for h in log_threads {
        let _ = h.join();
    }
    eprintln!("  {} All studio services stopped.", ui.green_err("✓"));
    Ok(EXIT_OK)
}

fn spawn_log_forwarder<R: std::io::Read + Send + 'static>(
    ui: Ui,
    tag: String,
    reader: R,
    quiet: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        let styled_tag = ui.accent_err(&format!("{tag:<11}"));
        for line in buf.lines().map_while(Result::ok) {
            if !quiet.load(Ordering::Relaxed) {
                eprintln!("  {styled_tag} {line}");
            }
        }
    })
}

pub fn print_runpod_banner(
    ui: &Ui,
    runpod: &crate::workspace::RunpodGuardSummary,
    err_stream: bool,
) {
    if runpod.active_tunnels.is_empty() {
        return;
    }
    let pods = runpod
        .active_tunnels
        .iter()
        .map(|t| format!("{} (:{} tunnel)", t.pod_id, t.local_port))
        .collect::<Vec<_>>()
        .join(", ");
    let msg = format!(
        "⚠ RunPod GPU active: {} · auto-{} after {}m idle ({}m hard lease)",
        pods, runpod.idle_action, runpod.idle_timeout_min, runpod.hard_cutoff_min
    );
    if err_stream {
        eprintln!("  {}", ui.amber_err(&msg));
    } else {
        println!("  {}", ui.amber(&msg));
    }
}

fn build_sculpt_url(
    port: u16,
    character: Option<&str>,
    stage: Option<&str>,
    view: Option<&str>,
    mode: Option<&str>,
) -> String {
    let Some(ch) = character else {
        return format!("http://127.0.0.1:{port}/sculpt.html");
    };
    let st = stage.unwrap_or("0");
    let vw = view.unwrap_or("front");
    let md = mode.unwrap_or("clay");
    if ch == "mara" {
        format!(
            "http://127.0.0.1:{port}/sculpt.html?character=mara&subject=mara_makehuman_10view&stage={st}&view={vw}&mode={md}"
        )
    } else {
        format!("http://127.0.0.1:{port}/sculpt.html?character={ch}&stage={st}&view={vw}&mode={md}")
    }
}

fn default_url(surface: Surface, port: u16) -> String {
    match surface {
        Surface::Character | Surface::World => format!("http://127.0.0.1:{port}"),
        Surface::Sculpt => format!("http://127.0.0.1:{port}/sculpt.html"),
    }
}

fn wait_for_service_ready(child: &mut Child, port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if port_is_listening(port) {
            return true;
        }
        if let Ok(Some(_)) = child.try_wait() {
            return port_is_listening(port);
        }
        thread::sleep(Duration::from_millis(90));
    }
    port_is_listening(port)
}

fn wait_for_port_close(port: u16, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline && port_is_listening(port) {
        thread::sleep(Duration::from_millis(75));
    }
}

fn cleanup_children(children: &mut [(Surface, Child)]) {
    for (_, child) in children.iter_mut() {
        terminate_process_group(child.id());
        let _ = child.wait();
    }
}

fn terminate_process_group(pid: u32) {
    let pid_i32 = pid as i32;
    unsafe {
        if libc::kill(-pid_i32, libc::SIGTERM) != 0 {
            let _ = libc::kill(pid_i32, libc::SIGTERM);
        }
    }
}

fn pid_is_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

fn install_signal_handlers() {
    SHUTDOWN_REQUESTED.store(false, Ordering::SeqCst);
    unsafe {
        libc::signal(
            libc::SIGINT,
            handle_termination_signal as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGTERM,
            handle_termination_signal as *const () as libc::sighandler_t,
        );
    }
}

fn maybe_open_browser(url: &str) {
    if env::var("THRUM_BACKGROUND").as_deref() == Ok("1") || env::var_os("CI").is_some() {
        return;
    }
    let _ = Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn receipt_path(ws: &StudioWorkspace, surface: Surface) -> PathBuf {
    ws.service_state_dir()
        .join(format!("{}.json", surface.key()))
}

fn write_receipt(ws: &StudioWorkspace, r: &ServiceReceipt) -> Result<(), Refusal> {
    let path = receipt_path(ws, r.surface);
    let data = serde_json::to_string_pretty(r).unwrap_or_default();
    fs::write(&path, data).map_err(|e| {
        Refusal::runtime(
            "io-error",
            format!("failed writing `{}`: {e}", path.display()),
        )
    })
}

fn read_receipt(ws: &StudioWorkspace, surface: Surface) -> Option<ServiceReceipt> {
    let raw = fs::read_to_string(receipt_path(ws, surface)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
