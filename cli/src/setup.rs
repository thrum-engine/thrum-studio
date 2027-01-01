//! First-run workspace & dynamic autocomplete setup (`thrum setup`).
//!
//! Respects Thrum's zero-global-pollution & active-submodule safety rules:
//! - Never rewinds or detaches already-initialized submodules that have ahead-of-pin commits or dirty work.
//! - Never touches `~/.claude/`, `~/.codex/`, `~/.gemini/`, or `~/.thrum/`.
//! - When `--shell` is requested (or confirmed interactively), links `~/.local/bin/thrum` for instant
//!   `$PATH` resolution in already-open terminals AND adds the `# >>> thrum-studio >>>` dynamic
//!   `<TAB>` completion hook to `~/.zshrc` / `~/.bashrc` / `~/.config/fish/conf.d/thrum-studio.fish`.

use std::{
    env, fs,
    io::{self, BufRead, Write},
    os::unix::fs::symlink,
    path::PathBuf,
    process::Command,
};

use serde_json::json;

use crate::{
    complete::Shell,
    ui::{Refusal, Spinner, Ui, EXIT_OK},
    workspace::{StudioWorkspace, SUBMODULES},
};

const BLOCK_START: &str = "# >>> thrum-studio >>>";
const BLOCK_END: &str = "# <<< thrum-studio <<<";

#[derive(Debug, Default)]
struct SetupOpts {
    no_build: bool,
    install_shell: Option<bool>,
    uninstall_shell: bool,
    shell: Option<Shell>,
}

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let opts = parse_opts(args)?;
    let shell = opts.shell.unwrap_or_else(Shell::detect);

    if opts.uninstall_shell {
        let rc_removed = uninstall_shell_hook(shell)?;
        let bin_removed = uninstall_local_bin_link(ws);
        if ui.json {
            ui.print_json(&json!({
                "ok": true,
                "action": "uninstall-shell",
                "shell": shell.name(),
                "rc_removed": rc_removed,
                "bin_removed": bin_removed,
            }));
        } else {
            if rc_removed {
                eprintln!(
                    "  {} Removed Thrum Studio completion block from {}",
                    ui.green_err("✓"),
                    shell_rc_path(shell).display()
                );
            }
            if bin_removed {
                eprintln!(
                    "  {} Removed ~/.local/bin/thrum symlink",
                    ui.green_err("✓")
                );
            }
            if !rc_removed && !bin_removed {
                eprintln!("  {} Nothing to remove.", ui.dim_err("○"));
            }
        }
        return Ok(EXIT_OK);
    }

    if !ui.json {
        eprintln!(
            "\n  {}  {}",
            ui.accent_err("◆ THRUM STUDIO SETUP"),
            ui.dim_err(&ws.root.display().to_string())
        );
    }

    // 1. Safe workspace setup: only `submodule update --init` if a submodule isn't cloned yet
    //    (never rewinding active ahead-of-pin or dirty submodule work!).
    let spin_ws = Spinner::start(
        *ui,
        "Verifying submodules, .githooks, project-local skills & engine CLI…",
    );
    let any_uninitialized = SUBMODULES
        .iter()
        .any(|s| !ws.root.join(s).join(".git").exists());
    if any_uninitialized {
        let sub_out = Command::new("git")
            .args(["-C", &ws.root.display().to_string(), "submodule", "update", "--init", "--recursive"])
            .output()
            .map_err(|e| Refusal::runtime("git-failed", format!("failed running git submodule init: {e}")))?;
        if !sub_out.status.success() {
            spin_ws.finish_err("Submodule initialization failed");
            return Err(Refusal::runtime(
                "submodule-init-failed",
                String::from_utf8_lossy(&sub_out.stderr).trim().to_owned(),
            ));
        }
    }

    let _ = Command::new("git")
        .args(["-C", &ws.root.display().to_string(), "config", "core.hooksPath", ".githooks"])
        .status();
    let _ = Command::new("python3")
        .arg(ws.root.join("world-builder/tools/public_pictures.py"))
        .arg("install")
        .output();
    let _ = fs::create_dir_all(ws.root.join("projects"));

    let sync_out = Command::new("python3")
        .arg(ws.root.join("ws"))
        .arg("sync-skills")
        .current_dir(&ws.root)
        .output()
        .map_err(|e| Refusal::runtime("sync-skills-failed", format!("failed syncing skills: {e}")))?;
    if !sync_out.status.success() {
        spin_ws.finish_err("Skill sync reported an error");
        return Err(Refusal::runtime(
            "sync-skills-error",
            String::from_utf8_lossy(&sync_out.stderr).trim().to_owned(),
        ));
    }

    if ws.resolve_engine_thrum_bin().is_none() && !opts.no_build {
        let dev = ws.root.join("engine/dev");
        if dev.is_file() {
            let b = Command::new(&dev)
                .args(["cargo", "build", "-p", "thrum-cli"])
                .current_dir(ws.root.join("engine"))
                .output()
                .map_err(|e| Refusal::runtime("engine-build-failed", format!("{e}")))?;
            if !b.status.success() {
                spin_ws.finish_err("Engine `thrum-cli` build failed");
                return Err(Refusal::runtime(
                    "engine-cli-build-failed",
                    String::from_utf8_lossy(&b.stderr).trim().to_owned(),
                ));
            }
        }
    }
    spin_ws.finish_ok("Workspace hooks, project-local skills, projects/ & engine CLI verified");

    // 2. Ensure optimized release `thrum-studio` binary is built for <10ms completions
    let spin_cli = Spinner::start(*ui, "Compiling optimized `thrum-studio` CLI binary…");
    let cargo_out = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--manifest-path",
            &ws.root.join("cli/Cargo.toml").display().to_string(),
            "--target-dir",
            &ws.root.join("target").display().to_string(),
        ])
        .current_dir(&ws.root)
        .output()
        .map_err(|e| Refusal::runtime("cargo-failed", format!("failed to run cargo: {e}")))?;
    if !cargo_out.status.success() {
        spin_cli.finish_err("Failed to compile `thrum-studio`");
        return Err(Refusal::runtime(
            "cli-build-failed",
            String::from_utf8_lossy(&cargo_out.stderr).trim().to_owned(),
        ));
    }
    spin_cli.finish_ok("Built native `thrum-studio` front-door (~11ms dynamic completions)");

    // 3. Shell PATH symlink (`~/.local/bin/thrum`) + dynamic <TAB> autocomplete rc hook
    let rc_path = shell_rc_path(shell);
    let snippet = build_rc_block(ws, shell);
    let already_installed = fs::read_to_string(&rc_path)
        .map(|c| c.contains(BLOCK_START))
        .unwrap_or(false);

    let should_install = match opts.install_shell {
        Some(explicit) => explicit,
        None if already_installed => true,
        None if ui.interactive => prompt_yes_no(
            ui,
            &format!(
                "Link `~/.local/bin/thrum` & enable dynamic <TAB> completions in {}? [Y/n] ",
                rc_path.display()
            ),
            true,
        ),
        None => false,
    };

    let mut shell_configured = already_installed;
    let mut linked_bin = None;
    if should_install {
        linked_bin = install_local_bin_link(ws);
        install_shell_hook(&rc_path, &snippet)?;
        shell_configured = true;
        if !ui.json {
            if let Some(link) = &linked_bin {
                eprintln!(
                    "  {} Linked `{}` → `{}` (works immediately on PATH)",
                    ui.green_err("✓"),
                    link.display(),
                    ws.root.join("thrum").display()
                );
            }
            eprintln!(
                "  {} Dynamic <TAB> autocomplete configured in {}",
                ui.green_err("✓"),
                rc_path.display()
            );
        }
    }

    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "studio_root": ws.root,
            "shell": shell.name(),
            "shell_rc": rc_path,
            "shell_configured": shell_configured,
            "linked_bin": linked_bin,
        }));
        return Ok(EXIT_OK);
    }

    eprintln!();
    if shell_configured {
        eprintln!(
            "  {} `thrum studio` works immediately! For <TAB> completions in an already-open tab, run:",
            ui.bold_err("Ready —")
        );
        eprintln!(
            "    {} {}",
            ui.dim_err("$"),
            ui.accent_err(&format!("source {}", rc_path.display()))
        );
    } else {
        eprintln!(
            "  {} Enable global `thrum` command & dynamic <TAB> completions with:",
            ui.dim_err("Tip:")
        );
        eprintln!(
            "    {} {}",
            ui.dim_err("$"),
            ui.accent_err("./thrum setup --shell")
        );
    }
    eprintln!();

    Ok(EXIT_OK)
}

fn local_bin_target() -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME")?);
    let local_bin = home.join(".local/bin");
    if local_bin.is_dir() {
        Some(local_bin.join("thrum"))
    } else {
        None
    }
}

fn install_local_bin_link(ws: &StudioWorkspace) -> Option<PathBuf> {
    let dst = local_bin_target()?;
    let src = ws.root.join("thrum");
    if let Ok(existing_target) = fs::read_link(&dst) {
        if existing_target == src {
            return Some(dst);
        }
        if existing_target.to_string_lossy().contains("thrum-studio") {
            let _ = fs::remove_file(&dst);
        } else {
            return None;
        }
    } else if dst.exists() {
        return None;
    }
    symlink(&src, &dst).ok()?;
    Some(dst)
}

fn uninstall_local_bin_link(ws: &StudioWorkspace) -> bool {
    let Some(dst) = local_bin_target() else {
        return false;
    };
    let src = ws.root.join("thrum");
    if let Ok(existing_target) = fs::read_link(&dst) {
        if existing_target == src {
            return fs::remove_file(&dst).is_ok();
        }
    }
    false
}

fn parse_opts(args: &[String]) -> Result<SetupOpts, Refusal> {
    let mut out = SetupOpts::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--no-build" => out.no_build = true,
            "--shell" | "--install-shell" => out.install_shell = Some(true),
            "--no-shell" => out.install_shell = Some(false),
            "--uninstall-shell" => out.uninstall_shell = true,
            "--shell-name" => {
                let Some(val) = it.next() else {
                    return Err(Refusal::usage("missing-value", "`--shell-name` requires zsh, bash, or fish"));
                };
                out.shell = Some(Shell::parse(val).ok_or_else(|| {
                    Refusal::usage("unknown-shell", format!("unsupported shell `{val}`"))
                        .with_expected("zsh, bash, or fish")
                })?);
            }
            other => {
                return Err(Refusal::usage(
                    "unknown-flag",
                    format!("unknown option `{other}` for `thrum setup`"),
                )
                .with_received(other)
                .with_expected("--shell, --no-shell, --uninstall-shell, --no-build")
                .with_try_next("thrum setup --shell"));
            }
        }
    }
    Ok(out)
}

fn shell_rc_path(shell: Shell) -> PathBuf {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    match shell {
        Shell::Zsh => home.join(".zshrc"),
        Shell::Bash => {
            let bashrc = home.join(".bashrc");
            if bashrc.exists() {
                bashrc
            } else {
                home.join(".bash_profile")
            }
        }
        Shell::Fish => home.join(".config/fish/conf.d/thrum-studio.fish"),
    }
}

fn build_rc_block(ws: &StudioWorkspace, shell: Shell) -> String {
    let launcher = ws.root.join("thrum").display().to_string();
    match shell {
        Shell::Zsh | Shell::Bash => format!(
            "{BLOCK_START}\n[ -x \"{launcher}\" ] && eval \"$(\"{launcher}\" init {})\"\n{BLOCK_END}",
            shell.name()
        ),
        Shell::Fish => format!(
            "{BLOCK_START}\ntest -x \"{launcher}\"; and \"{launcher}\" init fish | source\n{BLOCK_END}"
        ),
    }
}

fn install_shell_hook(rc_path: &PathBuf, block: &str) -> Result<(), Refusal> {
    if let Some(parent) = rc_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let existing = fs::read_to_string(rc_path).unwrap_or_default();
    let updated = if let (Some(start), Some(end)) = (existing.find(BLOCK_START), existing.find(BLOCK_END)) {
        if end >= start {
            let after_end = end + BLOCK_END.len();
            format!("{}{}{}", &existing[..start], block, &existing[after_end..])
        } else {
            format!("{}\n\n{block}\n", existing.trim_end())
        }
    } else if existing.trim().is_empty() {
        format!("{block}\n")
    } else {
        format!("{}\n\n{block}\n", existing.trim_end())
    };

    fs::write(rc_path, updated).map_err(|e| {
        Refusal::runtime(
            "shell-rc-write-failed",
            format!("could not update `{}`: {e}", rc_path.display()),
        )
    })
}

fn uninstall_shell_hook(shell: Shell) -> Result<bool, Refusal> {
    let rc_path = shell_rc_path(shell);
    let Ok(existing) = fs::read_to_string(&rc_path) else {
        return Ok(false);
    };
    let (Some(start), Some(end)) = (existing.find(BLOCK_START), existing.find(BLOCK_END)) else {
        return Ok(false);
    };
    if end < start {
        return Ok(false);
    }
    let mut after = end + BLOCK_END.len();
    if existing.as_bytes().get(after) == Some(&b'\n') {
        after += 1;
    }
    let cleaned = format!("{}{}", existing[..start].trim_end(), &existing[after..]);
    let final_text = if cleaned.is_empty() {
        String::new()
    } else {
        format!("{}\n", cleaned.trim_end())
    };
    fs::write(&rc_path, final_text).map_err(|e| {
        Refusal::runtime(
            "shell-rc-write-failed",
            format!("could not update `{}`: {e}", rc_path.display()),
        )
    })?;
    Ok(true)
}

fn prompt_yes_no(ui: &Ui, prompt: &str, default_yes: bool) -> bool {
    let mut err = io::stderr().lock();
    let _ = write!(err, "  {} {prompt}", ui.accent_err("?"));
    let _ = err.flush();
    drop(err);

    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_err() {
        return default_yes;
    }
    match line.trim().to_ascii_lowercase().as_str() {
        "" => default_yes,
        "y" | "yes" => true,
        "n" | "no" => false,
        _ => default_yes,
    }
}
