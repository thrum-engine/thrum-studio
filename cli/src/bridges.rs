//! Transparent process bridges to Engine Game SDK (`thrum`), Workspace (`./ws`),
//! Engine Contributor Runner (`engine/dev`), Landscapes (`grove`), and Craft (`thrum.py` / `audit_cli`).
//!
//! Every bridge pre-injects `THRUM_ASSETS`, `THRUM_GAMES`, and `PATH` automatically,
//! eliminating manual `eval "$(./ws env)"`.

use std::{os::unix::process::CommandExt, path::PathBuf, process::Command};

use crate::{
    ui::{Refusal, EXIT_RUNTIME},
    workspace::{guard_holdout_subject, StudioWorkspace},
};

/// Forward a Game SDK subcommand (`run`, `check`, `shot`, `playtest`, `takes`, `view`, `docs`, `mcp`, etc.)
/// straight to `engine`'s real `thrum` binary, supporting `--project <name>` from the studio root!
pub fn exec_engine_thrum(
    ws: Option<&StudioWorkspace>,
    subcmd: &str,
    raw_args: &[String],
) -> Result<u8, Refusal> {
    let (target_dir, forwarded_args) = extract_project_flag(ws, raw_args)?;

    if let Some(studio) = ws {
        let bin = studio.resolve_engine_thrum_bin().ok_or_else(|| {
            Refusal::runtime(
                "missing-engine-thrum",
                "the engine `thrum` binary is not built yet",
            )
            .with_try_next("thrum setup")
            .with_try_next("thrum engine cargo build -p thrum-cli")
        })?;

        let mut cmd = Command::new(&bin);
        cmd.arg(subcmd).args(&forwarded_args);
        if let Some(dir) = target_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in studio.child_env(false) {
            cmd.env(k, v);
        }
        let err = cmd.exec();
        return Err(Refusal::runtime(
            "exec-failed",
            format!("failed to exec `{}`: {err}", bin.display()),
        ));
    }

    // Outside thrum-studio: look for passive ~/.thrum/programs/bin/thrum
    if let Some(home) = std::env::var_os("HOME") {
        let passive = PathBuf::from(home).join(".thrum/programs/bin/thrum");
        if passive.is_file() {
            let err = Command::new(&passive).arg(subcmd).args(&forwarded_args).exec();
            return Err(Refusal::runtime(
                "exec-failed",
                format!("failed to exec `{}`: {err}", passive.display()),
            ));
        }
    }

    Err(Refusal::runtime(
        "thrum-not-found",
        "could not locate an installed `thrum` engine binary outside thrum-studio",
    ))
}

fn extract_project_flag(
    ws: Option<&StudioWorkspace>,
    args: &[String],
) -> Result<(Option<PathBuf>, Vec<String>), Refusal> {
    let mut rest = Vec::with_capacity(args.len());
    let mut target_dir = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--project" {
            let val = it.next().ok_or_else(|| {
                Refusal::usage("missing-value", "`--project` requires a project name")
                    .with_try_next("thrum status")
            })?;
            let studio = ws.ok_or_else(|| {
                Refusal::usage("not-in-studio", "`--project` is only valid inside thrum-studio")
            })?;
            target_dir = Some(studio.resolve_project_dir(val)?);
        } else if let Some(val) = a.strip_prefix("--project=") {
            let studio = ws.ok_or_else(|| {
                Refusal::usage("not-in-studio", "`--project` is only valid inside thrum-studio")
            })?;
            target_dir = Some(studio.resolve_project_dir(val)?);
        } else {
            rest.push(a.clone());
        }
    }
    Ok((target_dir, rest))
}

/// Bridge `thrum ws <args>` -> `./ws <args>`.
pub fn exec_ws(ws: &StudioWorkspace, args: &[String]) -> Result<u8, Refusal> {
    let script = ws.root.join("ws");
    let mut cmd = Command::new("python3");
    cmd.arg(&script)
        .args(args)
        .current_dir(&ws.root)
        .envs(ws.child_env(false));
    run_status_code(&mut cmd, "./ws")
}

/// Bridge `thrum engine <args>` -> `engine/dev <args>` from any working directory!
pub fn exec_engine_dev(ws: &StudioWorkspace, args: &[String]) -> Result<u8, Refusal> {
    let dev = ws.root.join("engine/dev");
    if !dev.is_file() {
        return Err(Refusal::runtime(
            "missing-engine-dev",
            format!("`{}` not found", dev.display()),
        )
        .with_try_next("thrum setup"));
    }
    let mut cmd = Command::new(&dev);
    cmd.args(args)
        .current_dir(ws.root.join("engine"))
        .envs(ws.child_env(false));
    run_status_code(&mut cmd, "engine/dev")
}

/// Bridge `thrum world <args>` -> `node world-builder/landscapes/factory/scripts/grove/cli.mjs <args>`
/// with `THRUM_ASSETS` and `THRUM_GAMES` pre-injected!
pub fn exec_world(ws: &StudioWorkspace, args: &[String]) -> Result<u8, Refusal> {
    let cli = ws
        .root
        .join("world-builder/landscapes/factory/scripts/grove/cli.mjs");
    if !cli.is_file() {
        return Err(Refusal::runtime(
            "missing-grove-cli",
            format!("Grove CLI missing at `{}`", cli.display()),
        )
        .with_try_next("thrum setup"));
    }
    let mut cmd = Command::new("node");
    cmd.arg(&cli)
        .args(args)
        .current_dir(&ws.cwd)
        .envs(ws.child_env(false));
    run_status_code(&mut cmd, "grove")
}

/// Bridge `thrum craft <args>` -> `world-builder/craft/.venv/bin/python thrum.py <args>`
/// (plus `thrum craft audit <args>` -> `audit_cli`), enforcing holdout guards!
pub fn exec_craft(ws: &StudioWorkspace, args: &[String]) -> Result<u8, Refusal> {
    for token in args {
        if !token.starts_with('-') {
            guard_holdout_subject(token)?;
        }
    }

    let py = ws.craft_python();
    if !py.is_file() {
        return Err(Refusal::runtime(
            "missing-craft-venv",
            format!("Craft Python (.venv) not found at `{}`", py.display()),
        )
        .with_try_next("thrum doctor"));
    }

    let craft_root = ws.root.join("world-builder/craft");
    let mut cmd = Command::new(&py);
    if args.first().map(String::as_str) == Some("audit") {
        cmd.arg("-P")
            .arg("-m")
            .arg("thrum_pipeline.verify.sculpt_fidelity.audit_cli")
            .args(&args[1..]);
    } else {
        cmd.arg(craft_root.join("thrum.py")).args(args);
    }
    cmd.current_dir(&craft_root).envs(ws.child_env(false));
    run_status_code(&mut cmd, "craft")
}

fn run_status_code(cmd: &mut Command, label: &str) -> Result<u8, Refusal> {
    let status = cmd.status().map_err(|e| {
        Refusal::runtime("spawn-failed", format!("failed to execute `{label}`: {e}"))
    })?;
    Ok(status
        .code()
        .and_then(|c| u8::try_from(c.clamp(0, 255)).ok())
        .unwrap_or(EXIT_RUNTIME))
}
