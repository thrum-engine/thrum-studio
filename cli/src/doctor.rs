//! Workspace & toolchain diagnostics (`thrum doctor [--fix]`).

use std::process::Command;

use serde::Serialize;
use serde_json::json;

use crate::{
    status::git_out,
    ui::{Refusal, Spinner, Ui, EXIT_OK, EXIT_RUNTIME},
    workspace::{StudioWorkspace, LFS_SUBMODULES, SUBMODULES},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckState {
    Pass,
    Warn,
    Fail,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorCheck {
    pub id: &'static str,
    pub title: &'static str,
    pub state: CheckState,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let mut fix = false;
    for arg in args {
        match arg.as_str() {
            "--fix" => fix = true,
            other => {
                return Err(Refusal::usage(
                    "unknown-flag",
                    format!("unknown option `{other}` for `thrum doctor`"),
                )
                .with_received(other)
                .with_expected("--fix")
                .with_try_next("thrum doctor --fix"));
            }
        }
    }

    if fix {
        run_autofixes(ws, ui)?;
    }

    let spin = Spinner::start(*ui, "Auditing Thrum Studio toolchains, submodules & LFS…");
    let checks = collect_checks(ws);
    let fails = checks.iter().filter(|c| c.state == CheckState::Fail).count();
    let warns = checks.iter().filter(|c| c.state == CheckState::Warn).count();

    if fails == 0 && warns == 0 {
        spin.finish_ok("All Thrum Studio health checks passed");
    } else if fails == 0 {
        spin.finish_warn(format!("Studio ready with {warns} advisory warning(s)"));
    } else {
        spin.finish_err(format!("{fails} check(s) failed, {warns} warning(s)"));
    }

    if ui.json {
        ui.print_json(&json!({
            "ok": fails == 0,
            "failures": fails,
            "warnings": warns,
            "checks": checks,
        }));
        return Ok(if fails == 0 { EXIT_OK } else { EXIT_RUNTIME });
    }

    println!();
    for c in &checks {
        let icon = match c.state {
            CheckState::Pass => ui.green("✓"),
            CheckState::Warn => ui.amber("⚠"),
            CheckState::Fail => ui.red("✖"),
            CheckState::Info => ui.cyan("◆"),
        };
        println!("  {icon} {:<24} {}", ui.bold(c.title), c.detail);
        if let Some(hint) = &c.fix_hint {
            if c.state == CheckState::Fail || c.state == CheckState::Warn {
                println!("    {} {}", ui.dim("fix:"), ui.accent(hint));
            }
        }
    }
    println!();

    Ok(if fails == 0 { EXIT_OK } else { EXIT_RUNTIME })
}

fn run_autofixes(ws: &StudioWorkspace, ui: &Ui) -> Result<(), Refusal> {
    let spin = Spinner::start(*ui, "Applying safe studio repairs (hooks, skills, projects/)…");
    let _ = Command::new("git")
        .args(["-C", &ws.root.display().to_string(), "config", "core.hooksPath", ".githooks"])
        .status();
    let _ = Command::new("python3")
        .arg(ws.root.join("world-builder/tools/public_pictures.py"))
        .arg("install")
        .output();
    let _ = std::fs::create_dir_all(ws.root.join("projects"));
    let ws_script = ws.root.join("ws");
    if ws_script.is_file() {
        let _ = Command::new("python3")
            .arg(&ws_script)
            .arg("sync-skills")
            .current_dir(&ws.root)
            .output();
    }
    for sub in LFS_SUBMODULES {
        let sub_dir = ws.root.join(sub);
        if let Some(out) = git_out(&sub_dir, &["lfs", "ls-files"]) {
            if out.lines().any(|l| l.contains(" - ")) {
                let _ = Command::new("git")
                    .args(["-C", &sub_dir.display().to_string(), "lfs", "pull"])
                    .status();
            }
        }
    }
    if ws.resolve_engine_thrum_bin().is_none() {
        let dev = ws.root.join("engine/dev");
        if dev.is_file() {
            let _ = Command::new(&dev)
                .args(["cargo", "build", "-p", "thrum-cli"])
                .current_dir(ws.root.join("engine"))
                .status();
        }
    }
    spin.finish_ok("Applied workspace autofixes");
    Ok(())
}

fn collect_checks(ws: &StudioWorkspace) -> Vec<DoctorCheck> {
    let mut out = Vec::new();

    // 1. Rust toolchain
    match cmd_version("rustc", &["--version"]) {
        Some(v) => out.push(DoctorCheck {
            id: "rust",
            title: "Rust toolchain",
            state: CheckState::Pass,
            detail: v,
            fix_hint: None,
        }),
        None => out.push(DoctorCheck {
            id: "rust",
            title: "Rust toolchain",
            state: CheckState::Fail,
            detail: "rustc not found on PATH".into(),
            fix_hint: Some("rustup toolchain install stable".into()),
        }),
    }

    // 2. Engine thrum CLI
    match ws.resolve_engine_thrum_bin() {
        Some(bin) => out.push(DoctorCheck {
            id: "engine-cli",
            title: "Engine `thrum` CLI",
            state: CheckState::Pass,
            detail: bin.display().to_string(),
            fix_hint: None,
        }),
        None => out.push(DoctorCheck {
            id: "engine-cli",
            title: "Engine `thrum` CLI",
            state: CheckState::Warn,
            detail: "not built in engine/target/ yet".into(),
            fix_hint: Some("thrum doctor --fix".into()),
        }),
    }

    // 3. Submodule branches
    let mut detached = Vec::new();
    for &sub in SUBMODULES {
        let dir = ws.root.join(sub);
        if !dir.exists() {
            detached.push(format!("{sub} (missing)"));
        } else if git_out(&dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]).is_none() {
            detached.push(format!("{sub} (detached HEAD)"));
        }
    }
    if detached.is_empty() {
        out.push(DoctorCheck {
            id: "submodules",
            title: "Submodule branches",
            state: CheckState::Pass,
            detail: "engine, world-builder, and assets attached to branches".into(),
            fix_hint: None,
        });
    } else {
        out.push(DoctorCheck {
            id: "submodules",
            title: "Submodule branches",
            state: CheckState::Warn,
            detail: detached.join(", "),
            fix_hint: Some("thrum setup".into()),
        });
    }

    // 4. Git LFS
    if cmd_version("git-lfs", &["--version"]).is_none() {
        out.push(DoctorCheck {
            id: "git-lfs",
            title: "Git LFS payloads",
            state: CheckState::Warn,
            detail: "git-lfs binary not found on PATH".into(),
            fix_hint: Some("brew install git-lfs && git lfs install".into()),
        });
    } else {
        let mut unmaterialized = 0usize;
        let mut total = 0usize;
        for &sub in LFS_SUBMODULES {
            if let Some(ls) = git_out(&ws.root.join(sub), &["lfs", "ls-files"]) {
                for line in ls.lines().filter(|l| !l.trim().is_empty()) {
                    total += 1;
                    if line.contains(" - ") {
                        unmaterialized += 1;
                    }
                }
            }
        }
        if unmaterialized == 0 {
            out.push(DoctorCheck {
                id: "git-lfs",
                title: "Git LFS payloads",
                state: CheckState::Pass,
                detail: format!("{total} LFS objects materialized across assets & world-builder"),
                fix_hint: None,
            });
        } else {
            out.push(DoctorCheck {
                id: "git-lfs",
                title: "Git LFS payloads",
                state: CheckState::Fail,
                detail: format!("{unmaterialized} unmaterialized LFS pointer(s)"),
                fix_hint: Some("thrum doctor --fix".into()),
            });
        }
    }

    // 5. Git pre-commit guardrail
    let hook = git_out(&ws.root, &["config", "--get", "core.hooksPath"]).unwrap_or_default();
    if hook == ".githooks" {
        out.push(DoctorCheck {
            id: "git-hooks",
            title: "Pre-commit guardrail",
            state: CheckState::Pass,
            detail: "core.hooksPath = .githooks".into(),
            fix_hint: None,
        });
    } else {
        out.push(DoctorCheck {
            id: "git-hooks",
            title: "Pre-commit guardrail",
            state: CheckState::Warn,
            detail: format!("core.hooksPath is `{}` (expected `.githooks`)", if hook.is_empty() { "unset" } else { &hook }),
            fix_hint: Some("thrum doctor --fix".into()),
        });
    }

    // 6. Skills symlinks
    let skills = ws.list_skills();
    if !skills.is_empty() {
        out.push(DoctorCheck {
            id: "skills",
            title: "Project-local skills",
            state: CheckState::Pass,
            detail: format!("{} skills linked in .agents/skills/ & .claude/skills/", skills.len()),
            fix_hint: None,
        });
    } else {
        out.push(DoctorCheck {
            id: "skills",
            title: "Project-local skills",
            state: CheckState::Warn,
            detail: "no skills found in .agents/skills/".into(),
            fix_hint: Some("thrum doctor --fix".into()),
        });
    }

    // 7. Craft Python 3.13 + bpy
    let py = ws.craft_python();
    if py.is_file() {
        let py_ver = cmd_version(&py.display().to_string(), &["--version"])
            .unwrap_or_else(|| "Python (.venv)".into());
        out.push(DoctorCheck {
            id: "craft-python",
            title: "Craft Python (.venv)",
            state: CheckState::Pass,
            detail: format!("{py_ver} ({})", py.display()),
            fix_hint: None,
        });
    } else {
        out.push(DoctorCheck {
            id: "craft-python",
            title: "Craft Python (.venv)",
            state: CheckState::Warn,
            detail: "world-builder/craft/.venv missing (required for Character Studio)".into(),
            fix_hint: Some(
                "uv venv --python 3.13 world-builder/craft/.venv && uv pip install --python world-builder/craft/.venv/bin/python -r world-builder/craft/requirements.txt".into(),
            ),
        });
    }

    // 8. Node 24 & packages
    match cmd_version("node", &["--version"]) {
        Some(nv) => {
            let craft_nm = ws.root.join("world-builder/craft/node_modules").is_dir();
            let land_nm = ws
                .root
                .join("world-builder/landscapes/factory/node_modules")
                .is_dir();
            if craft_nm && land_nm {
                out.push(DoctorCheck {
                    id: "node",
                    title: "Node & web viewers",
                    state: CheckState::Pass,
                    detail: format!("Node {nv} · craft & landscapes node_modules ready"),
                    fix_hint: None,
                });
            } else {
                out.push(DoctorCheck {
                    id: "node",
                    title: "Node & web viewers",
                    state: CheckState::Warn,
                    detail: format!(
                        "Node {nv} · craft node_modules={}, landscapes node_modules={}",
                        craft_nm, land_nm
                    ),
                    fix_hint: Some(
                        "npm --prefix world-builder/craft ci --ignore-scripts && npm --prefix world-builder/landscapes/factory ci --ignore-scripts".into(),
                    ),
                });
            }
        }
        None => out.push(DoctorCheck {
            id: "node",
            title: "Node & web viewers",
            state: CheckState::Fail,
            detail: "node not found on PATH".into(),
            fix_hint: Some("brew install node".into()),
        }),
    }

    // 9. MCP & Provider keys (advisory info)
    let mcp_ok = ws.root.join(".mcp.json").is_file() && ws.root.join(".codex/config.toml").is_file();
    out.push(DoctorCheck {
        id: "mcp",
        title: "Project-local MCP",
        state: if mcp_ok { CheckState::Pass } else { CheckState::Warn },
        detail: if mcp_ok {
            ".mcp.json & .codex/config.toml configured".into()
        } else {
            "missing .mcp.json or .codex/config.toml".into()
        },
        fix_hint: None,
    });

    let keys = ws.inspect_provider_keys();
    let configured: Vec<&str> = keys
        .iter()
        .filter_map(|(&k, &on)| on.then_some(k))
        .collect();
    out.push(DoctorCheck {
        id: "providers",
        title: "AI provider keys (.env)",
        state: CheckState::Info,
        detail: if configured.is_empty() {
            "none set · offline simulator (`thrum studio --offline`) works free without keys".into()
        } else {
            format!("configured: {}", configured.join(", "))
        },
        fix_hint: None,
    });

    out
}

fn cmd_version(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next().map(|l| l.trim().to_owned())
}
