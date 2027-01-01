//! Unified workspace status (`thrum status`) and zero-arg inline Studio Overview card.

use std::{path::Path, process::Command};

use serde::Serialize;
use serde_json::json;

use crate::{
    studio::{inspect_services, print_runpod_banner},
    ui::{Refusal, Ui, EXIT_OK},
    workspace::{StudioWorkspace, SUBMODULES},
};

#[derive(Debug, Clone, Serialize)]
pub struct RepoGitState {
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub branch: Option<String>,
    pub head_sha: Option<String>,
    pub dirty_files: usize,
    pub pinned_sha: Option<String>,
    pub unpinned: bool,
}

pub fn git_out(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        None
    }
}

pub fn inspect_repo(label: &str, path: &Path, pinned_sha: Option<String>) -> RepoGitState {
    if !path.exists() {
        return RepoGitState {
            label: label.into(),
            path: path.display().to_string(),
            exists: false,
            branch: None,
            head_sha: None,
            dirty_files: 0,
            pinned_sha,
            unpinned: false,
        };
    }
    let branch = git_out(path, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .filter(|s| !s.is_empty());
    let head_sha = git_out(path, &["rev-parse", "HEAD"]).filter(|s| !s.is_empty());
    let dirty_files = git_out(path, &["status", "--porcelain"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let unpinned = match (&head_sha, &pinned_sha) {
        (Some(h), Some(p)) => h != p,
        _ => false,
    };

    RepoGitState {
        label: label.into(),
        path: path.display().to_string(),
        exists: true,
        branch,
        head_sha,
        dirty_files,
        pinned_sha,
        unpinned,
    }
}

fn pinned_submodule_sha(root: &Path, name: &str) -> Option<String> {
    let out = git_out(root, &["ls-tree", "HEAD", name])?;
    out.split_whitespace().nth(2).map(str::to_owned)
}

pub fn run_status(ws: &StudioWorkspace, ui: &Ui) -> Result<u8, Refusal> {
    let studio_git = inspect_repo("studio (root)", &ws.root, None);
    let submodules: Vec<RepoGitState> = SUBMODULES
        .iter()
        .map(|&name| {
            let pin = pinned_submodule_sha(&ws.root, name);
            inspect_repo(name, &ws.root.join(name), pin)
        })
        .collect();

    let mut project_git = Vec::new();
    if let Ok(entries) = std::fs::read_dir(ws.root.join("projects")) {
        let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for dir in dirs {
            if dir.is_dir() && dir.join(".git").exists() {
                let name = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                project_git.push(inspect_repo(&format!("projects/{name}"), &dir, None));
            }
        }
    }

    let services = inspect_services(ws);
    let runpod = ws.inspect_runpod();
    let assets_count = ws.list_assets().len();
    let skills_count = ws.list_skills().len();
    let provider_keys = ws.inspect_provider_keys();
    let engine_thrum = ws
        .resolve_engine_thrum_bin()
        .map(|p| p.display().to_string());

    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "studio_root": ws.root,
            "active_project": ws.active_project,
            "services": services,
            "runpod": runpod,
            "studio": studio_git,
            "submodules": submodules,
            "projects": project_git,
            "assets_count": assets_count,
            "skills_count": skills_count,
            "provider_keys": provider_keys,
            "engine_thrum_bin": engine_thrum,
        }));
        return Ok(EXIT_OK);
    }

    println!(
        "\n  {}  {}",
        ui.accent("THRUM STUDIO"),
        ui.dim(&ws.root.display().to_string())
    );
    if let Some(proj) = &ws.active_project {
        println!("  {}  {}", ui.dim("active project:"), ui.bold(proj));
    }

    println!("\n  {}", ui.bold("LOCAL SERVICES"));
    for svc in &services {
        let dot = if svc.listening {
            ui.green("●")
        } else {
            ui.dim("○")
        };
        let detail = if svc.listening {
            let mode = if svc.offline == Some(true) {
                format!(" {}", ui.amber("[offline]"))
            } else {
                String::new()
            };
            format!("{}{mode}", ui.url(false, &svc.url))
        } else {
            ui.dim(&format!("stopped (:{} · run `thrum studio {}`)", svc.port, svc.surface.key()))
        };
        println!("    {dot} {:<30} {detail}", svc.title);
    }

    print_runpod_banner(ui, &runpod, false);

    println!("\n  {}", ui.bold("REPOSITORIES & SUBMODULES"));
    print_repo_row(ui, &studio_git);
    for sub in &submodules {
        print_repo_row(ui, sub);
    }

    println!("\n  {}", ui.bold("MOUNTED PROJECTS (projects/)"));
    if project_git.is_empty() {
        println!(
            "    {}",
            ui.dim("none mounted · run `thrum ws checkout showcases`")
        );
    } else {
        for p in &project_git {
            print_repo_row(ui, p);
        }
    }

    println!("\n  {}", ui.bold("CATALOGUE, SKILLS & PROVIDERS"));
    println!(
        "    {} {:<22} {} verified kits ({})",
        ui.green("✓"),
        "Asset catalogue",
        ui.bold(&assets_count.to_string()),
        ui.file_link(
            false,
            &ws.root.join("assets/index.json").display().to_string(),
            "assets/index.json"
        )
    );
    println!(
        "    {} {:<22} {} synced project-local skills",
        ui.green("✓"),
        "Agent skills",
        ui.bold(&skills_count.to_string())
    );
    let key_badges: Vec<String> = provider_keys
        .iter()
        .map(|(&k, &ok)| {
            let short = k.trim_end_matches("_API_KEY");
            if ok {
                format!("{} {short}", ui.green("●"))
            } else {
                format!("{} {}", ui.dim("○"), ui.dim(short))
            }
        })
        .collect();
    println!(
        "    {} {:<22} {}",
        ui.cyan("◆"),
        "Provider keys (.env)",
        key_badges.join("   ")
    );
    println!(
        "    {} {:<22} {}",
        if engine_thrum.is_some() {
            ui.green("✓")
        } else {
            ui.amber("⚠")
        },
        "Engine CLI binary",
        engine_thrum
            .as_deref()
            .map(|p| ui.dim(p))
            .unwrap_or_else(|| ui.amber("not built · run `thrum setup`"))
    );
    println!();
    Ok(EXIT_OK)
}

/// Compact inline Studio Overview rendered when running `thrum` with zero arguments in a TTY.
/// Preserves terminal scrollback cleanly while surfacing live services, GPU burn, and top commands.
pub fn run_inline_overview(ws: &StudioWorkspace, ui: &Ui) -> u8 {
    let services = inspect_services(ws);
    let runpod = ws.inspect_runpod();
    let assets_count = ws.list_assets().len();
    let projects = ws.list_projects();

    println!(
        "\n  {} {}  {}",
        ui.accent("◆ THRUM STUDIO"),
        ui.dim("v0.2"),
        ui.dim(&ws.root.display().to_string())
    );
    if let Some(active) = &ws.active_project {
        println!("    {} {}", ui.dim("Project:"), ui.bold(active));
    } else if !projects.is_empty() {
        println!(
            "    {} {} mounted in projects/",
            ui.dim("Projects:"),
            projects.len()
        );
    }

    println!("\n  {}", ui.bold("LIVE INSTRUMENTS"));
    for svc in &services {
        let dot = if svc.listening {
            ui.green("●")
        } else {
            ui.dim("○")
        };
        let right = if svc.listening {
            ui.url(false, &svc.url)
        } else {
            ui.dim(&format!(":{} (stopped)", svc.port))
        };
        println!("    {dot} {:<30} {right}", svc.title);
    }
    print_runpod_banner(ui, &runpod, false);

    println!("\n  {}", ui.bold("QUICK COMMANDS"));
    let rows = [
        ("thrum studio", "Start Character & Reference Studio (:5210)"),
        ("thrum studio --offline", "Start Character Studio in free offline simulator mode"),
        ("thrum studio sculpt --open", "Launch 3D Sculpt & Normal Inspector (:5173)"),
        ("thrum status", "Inspect submodules, projects, RunPod lease & services"),
        ("thrum doctor", "Verify toolchains, LFS, skills, hooks & .env health"),
        (
            "thrum assets",
            &format!("Browse & search all {assets_count} verified 3D kits"),
        ),
        ("thrum run / check / shot", "Build, play & verify a Thrum SDK game"),
        ("thrum setup", "Configure workspace & dynamic <TAB> shell autocomplete"),
    ];
    for (cmd, desc) in rows {
        println!("    {:<28} {}", ui.cyan(cmd), ui.dim(desc));
    }
    println!(
        "\n  {}\n",
        ui.dim("Run `thrum --help` for the complete command reference or `thrum <cmd> --help` for examples.")
    );
    EXIT_OK
}

fn print_repo_row(ui: &Ui, repo: &RepoGitState) {
    if !repo.exists {
        println!("    {} {:<26} {}", ui.red("✖"), repo.label, ui.red("missing"));
        return;
    }
    let branch = repo
        .branch
        .as_deref()
        .map(|b| ui.cyan(&format!("{b:<18}")))
        .unwrap_or_else(|| ui.amber(&format!("{:<18}", "DETACHED HEAD")));
    let sha = repo
        .head_sha
        .as_deref()
        .map(|s| &s[..s.len().min(10)])
        .unwrap_or("no-head");
    let mut badges = Vec::new();
    if repo.dirty_files == 0 {
        badges.push(ui.green("clean"));
    } else {
        badges.push(ui.amber(&format!("dirty:{}", repo.dirty_files)));
    }
    if repo.unpinned {
        if let Some(pin) = &repo.pinned_sha {
            badges.push(ui.dim(&format!("ahead-of-pin:{}", &pin[..pin.len().min(8)])));
        }
    }
    let dot = if repo.branch.is_none() {
        ui.amber("⚠")
    } else {
        ui.green("●")
    };
    println!(
        "    {dot} {:<26} {branch} {}  [{}]",
        repo.label,
        ui.dim(sha),
        badges.join(", ")
    );
}
