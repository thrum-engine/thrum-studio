//! Studio workspace discovery, automatic `THRUM_ASSETS` / `THRUM_GAMES` wiring,
//! sealed holdout enforcement, RunPod GPU tunnel inspection, and fast entity enumerators.

use std::{
    collections::BTreeMap,
    env, fs,
    net::{SocketAddr, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ui::Refusal;

pub const SUBMODULES: &[&str] = &["engine", "world-builder", "assets"];
pub const LFS_SUBMODULES: &[&str] = &["assets", "world-builder"];

/// Canonical ports for Thrum Studio local authoring instruments.
pub const PORT_CHARACTER_STUDIO: u16 = 5210;
pub const PORT_SCULPT_INSPECTOR: u16 = 5173;
pub const PORT_WORLD_PREVIEW: u16 = 5747;

#[derive(Debug, Clone)]
pub struct StudioWorkspace {
    /// Root of `thrum-studio` (contains `engine/`, `world-builder/`, `assets/`, `ws`).
    pub root: PathBuf,
    /// Current working directory where the user invoked `thrum`.
    pub cwd: PathBuf,
    /// True if `cwd` is inside `root`.
    pub cwd_in_studio: bool,
    /// Detected project if `cwd` is inside `root/projects/<project>`.
    pub active_project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetEntry {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub biome: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub entry: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunpodTunnelStatus {
    pub pod_id: String,
    pub local_port: u16,
    pub listening: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunpodGuardSummary {
    pub active_tunnels: Vec<RunpodTunnelStatus>,
    pub idle_timeout_min: u64,
    pub idle_action: String,
    pub hard_cutoff_min: u64,
}

impl StudioWorkspace {
    pub fn discover() -> Option<Self> {
        let cwd = env::current_dir().ok()?;
        let cwd_canon = cwd.canonicalize().unwrap_or_else(|_| cwd.clone());

        if let Some(root) = find_studio_root_from(&cwd_canon) {
            let active_project = detect_active_project(&root, &cwd_canon);
            return Some(Self {
                root,
                cwd: cwd_canon,
                cwd_in_studio: true,
                active_project,
            });
        }

        if let Ok(env_root) = env::var("THRUM_STUDIO_ROOT") {
            let p = PathBuf::from(env_root);
            if is_studio_root(&p) {
                let root = p.canonicalize().unwrap_or(p);
                let cwd_in_studio = cwd_canon.starts_with(&root);
                let active_project = detect_active_project(&root, &cwd_canon);
                return Some(Self {
                    root,
                    cwd: cwd_canon,
                    cwd_in_studio,
                    active_project,
                });
            }
        }

        if let Ok(exe) = env::current_exe() {
            let exe_canon = exe.canonicalize().unwrap_or(exe);
            if let Some(root) = find_studio_root_from(&exe_canon) {
                let cwd_in_studio = cwd_canon.starts_with(&root);
                let active_project = detect_active_project(&root, &cwd_canon);
                return Some(Self {
                    root,
                    cwd: cwd_canon,
                    cwd_in_studio,
                    active_project,
                });
            }
        }

        None
    }

    /// Environment pairs injected into child tools (`thrum`, `grove`, `craft`, `engine/dev`).
    /// Eliminates manual `eval "$(./ws env)"`.
    pub fn child_env(&self, offline: bool) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        let assets = self.root.join("assets");
        let thrum_games = self.root.join("projects").join("thrum-games");
        let showcases = self.root.join("projects").join("showcases");
        let games = if thrum_games.exists() {
            thrum_games
        } else {
            showcases
        };

        pairs.push(("THRUM_STUDIO_ROOT".into(), self.root.display().to_string()));
        if env::var_os("THRUM_ASSETS").is_none() {
            pairs.push(("THRUM_ASSETS".into(), assets.display().to_string()));
        }
        if env::var_os("THRUM_GAMES").is_none() {
            pairs.push(("THRUM_GAMES".into(), games.display().to_string()));
        }

        let mut path_entries: Vec<PathBuf> = Vec::new();
        for rel in ["engine/target/release", "engine/target/debug"] {
            let dir = self.root.join(rel);
            if dir.join("thrum").is_file() {
                path_entries.push(dir);
                break;
            }
        }
        if let Some(existing) = env::var_os("PATH") {
            path_entries.extend(env::split_paths(&existing));
        }
        if let Ok(joined) = env::join_paths(path_entries) {
            pairs.push(("PATH".into(), joined.to_string_lossy().into_owned()));
        }

        if offline {
            pairs.push(("THRUM_OFFLINE".into(), "1".into()));
        }
        pairs
    }

    /// Locate the real engine `thrum` binary, carefully skipping our own studio front-door binary.
    pub fn resolve_engine_thrum_bin(&self) -> Option<PathBuf> {
        let self_exe = env::current_exe().ok().and_then(|p| p.canonicalize().ok());
        let is_not_self = |candidate: &Path| -> bool {
            if !is_executable(candidate) {
                return false;
            }
            match (&self_exe, candidate.canonicalize().ok()) {
                (Some(me), Some(cand)) => me != &cand,
                _ => true,
            }
        };

        if let Ok(env_bin) = env::var("THRUM_BIN") {
            let p = PathBuf::from(env_bin);
            if is_not_self(&p) {
                return Some(p);
            }
        }

        for candidate in [
            self.root.join("engine/target/release/thrum"),
            self.root.join("engine/target/debug/thrum"),
        ] {
            if is_not_self(&candidate) {
                return Some(candidate);
            }
        }

        if let Some(path_var) = env::var_os("PATH") {
            for dir in env::split_paths(&path_var) {
                let cand = dir.join("thrum");
                if cand.starts_with(&self.root) && cand.parent() == Some(self.root.as_path()) {
                    continue;
                }
                if is_not_self(&cand) {
                    return Some(cand);
                }
            }
        }

        if let Some(home) = env::var_os("HOME") {
            let passive = PathBuf::from(home).join(".thrum/programs/bin/thrum");
            if is_not_self(&passive) {
                return Some(passive);
            }
        }

        None
    }

    pub fn craft_python(&self) -> PathBuf {
        self.root.join("world-builder/craft/.venv/bin/python")
    }

    pub fn service_state_dir(&self) -> PathBuf {
        self.root.join("tmp/studio-services")
    }

    /// Resolve `--project <name>` inside `projects/` (or direct path).
    pub fn resolve_project_dir(&self, name: &str) -> Result<PathBuf, Refusal> {
        let direct = PathBuf::from(name);
        if direct.is_dir() && (direct.join("Cargo.toml").is_file() || direct.join("grove.json").is_file()) {
            return Ok(direct.canonicalize().unwrap_or(direct));
        }

        let under_projects = self.root.join("projects").join(name);
        if under_projects.is_dir() {
            return Ok(under_projects);
        }

        // Also check one level deeper (e.g. `--project lowwater` matching `projects/showcases/lowwater`).
        let projects_root = self.root.join("projects");
        if let Ok(entries) = fs::read_dir(&projects_root) {
            for entry in entries.flatten() {
                let sub = entry.path().join(name);
                if sub.is_dir() && (sub.join("Cargo.toml").is_file() || sub.join("grove.json").is_file()) {
                    return Ok(sub);
                }
            }
        }

        let known = self.list_projects();
        let sample = if known.is_empty() {
            "none mounted yet".to_owned()
        } else {
            known.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
        };
        Err(Refusal::usage(
            "unknown-project",
            format!("project `{name}` was not found under projects/"),
        )
        .with_received(name)
        .with_expected(format!("a mounted project ({sample})"))
        .with_try_next("thrum status")
        .with_try_next("thrum ws checkout showcases"))
    }

    /// Enumerate non-holdout character IDs for `<TAB>` completion and listing (`<2ms`).
    pub fn list_dev_characters(&self) -> Vec<String> {
        let mut names = Vec::new();
        for dir in [
            self.root.join("world-builder/craft/workspace/playground"),
            self.root.join("world-builder/craft/sources"),
        ] {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let ft = match entry.file_type() {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                    if !ft.is_dir() {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with('_') || name.starts_with('.') || is_holdout_subject(&name) {
                        continue;
                    }
                    names.push(name);
                }
            }
        }
        if self.root.join("world-builder/craft/workspace/mara-makehuman-10view").is_dir() {
            names.push("mara".into());
        }
        names.sort();
        names.dedup();
        names
    }

    /// Enumerate mounted projects and playable subcrates under `projects/` (`<2ms`).
    pub fn list_projects(&self) -> Vec<String> {
        let mut out = Vec::new();
        let base = self.root.join("projects");
        let Ok(entries) = fs::read_dir(&base) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if path.join("Cargo.toml").is_file() || path.join("grove.json").is_file() || path.join(".git").exists() {
                out.push(name.clone());
            }
            if let Ok(subs) = fs::read_dir(&path) {
                for sub in subs.flatten() {
                    let sp = sub.path();
                    if sp.is_dir() && (sp.join("Cargo.toml").is_file() || sp.join("grove.json").is_file()) {
                        let sname = sub.file_name().to_string_lossy().into_owned();
                        if !sname.starts_with('.') && sname != "target" {
                            out.push(format!("{name}/{sname}"));
                        }
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Parse verified kits from `assets/index.json` (`<2ms`).
    pub fn list_assets(&self) -> Vec<AssetEntry> {
        let index_path = self.root.join("assets/index.json");
        let Ok(raw) = fs::read_to_string(index_path) else {
            return Vec::new();
        };
        #[derive(Deserialize)]
        struct IndexDoc {
            #[serde(default)]
            assets: Vec<AssetEntry>,
        }
        serde_json::from_str::<IndexDoc>(&raw)
            .map(|d| d.assets)
            .unwrap_or_default()
    }

    /// Discover project-local skills and their one-line summary (`<3ms`).
    pub fn list_skills(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let dir = self.root.join(".agents/skills");
        let Ok(entries) = fs::read_dir(dir) else {
            return out;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let skill_md = entry.path().join("SKILL.md");
            if !skill_md.is_file() {
                continue;
            }
            let desc = fs::read_to_string(&skill_md)
                .ok()
                .and_then(|txt| extract_frontmatter_description(&txt))
                .unwrap_or_else(|| "Project-local Thrum skill".into());
            out.push((name, desc));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Inspect local RunPod SSH tunnels and `_gpu_guard.json` lease settings without network calls.
    pub fn inspect_runpod(&self) -> RunpodGuardSummary {
        let pg_dir = self.root.join("world-builder/craft/workspace/playground");
        let mut active_tunnels = Vec::new();

        if let Ok(raw) = fs::read_to_string(pg_dir.join("_machines.json")) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(tunnels) = val.get("tunnels").and_then(|v| v.as_object()) {
                    for (pod_id, info) in tunnels {
                        let port = info
                            .get("port")
                            .and_then(|p| p.as_u64())
                            .or_else(|| info.as_u64())
                            .unwrap_or(0) as u16;
                        if port > 0 {
                            let listening = port_is_listening(port);
                            if listening {
                                active_tunnels.push(RunpodTunnelStatus {
                                    pod_id: pod_id.clone(),
                                    local_port: port,
                                    listening,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Legacy single-tunnel fallback (:18188)
        if active_tunnels.is_empty() && port_is_listening(18188) {
            let pod_id = fs::read_to_string(pg_dir.join("_tunnel.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| v.get("pod_id").and_then(|p| p.as_str()).map(String::from))
                .unwrap_or_else(|| "legacy-tunnel".into());
            active_tunnels.push(RunpodTunnelStatus {
                pod_id,
                local_port: 18188,
                listening: true,
            });
        }

        let (mut idle_timeout_min, mut idle_action, mut hard_cutoff_min) =
            (15u64, "terminate".to_owned(), 120u64);
        if let Ok(raw) = fs::read_to_string(pg_dir.join("_gpu_guard.json")) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(n) = val.get("idle_timeout_min").and_then(|v| v.as_u64()) {
                    idle_timeout_min = n;
                }
                if let Some(act) = val.get("idle_action").and_then(|v| v.as_str()) {
                    idle_action = act.to_owned();
                }
                if let Some(n) = val.get("hard_cutoff_min").and_then(|v| v.as_u64()) {
                    hard_cutoff_min = n;
                }
            }
        }

        RunpodGuardSummary {
            active_tunnels,
            idle_timeout_min,
            idle_action,
            hard_cutoff_min,
        }
    }

    /// Check provider key *presence* (boolean only — never returns or logs secret values).
    pub fn inspect_provider_keys(&self) -> BTreeMap<&'static str, bool> {
        let mut present = BTreeMap::new();
        let keys = ["GEMINI_API_KEY", "RUNPOD_API_KEY", "OPENAI_API_KEY"];
        for k in keys {
            let env_set = env::var(k).map(|v| !v.trim().is_empty()).unwrap_or(false);
            present.insert(k, env_set);
        }

        for dotenv in [
            self.root.join(".env"),
            self.root.join("world-builder/craft/.env"),
        ] {
            if let Ok(content) = fs::read_to_string(dotenv) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    let stripped = trimmed.strip_prefix("export ").unwrap_or(trimmed);
                    if let Some((k, v)) = stripped.split_once('=') {
                        let key = k.trim();
                        let val = v.trim().trim_matches('"').trim_matches('\'');
                        if let Some(slot) = present.get_mut(key) {
                            if !val.is_empty() {
                                *slot = true;
                            }
                        }
                    }
                }
            }
        }
        present
    }
}

/// Non-negotiable sealed holdout check (`world-builder/AGENTS.md`).
pub fn is_holdout_subject(id: &str) -> bool {
    let lower = id.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "sanaa" | "lev" | "holdout_unseen_a" | "holdout_unseen_b"
    ) || lower.starts_with("holdout")
        || lower.contains("_holdout")
        || lower.contains("-holdout")
}

pub fn guard_holdout_subject(id: &str) -> Result<(), Refusal> {
    if is_holdout_subject(id) {
        return Err(Refusal::policy(
            "holdout-sealed",
            format!("`{id}` is a reserved holdout subject and cannot be tuned, sculpted, or opened in dev flows."),
        )
        .with_received(id)
        .with_expected("a development subject (e.g. mara, ciara, cohort_akiko)")
        .with_try_next("thrum studio character")
        .with_try_next("thrum studio sculpt --character mara"));
    }
    Ok(())
}

pub fn port_is_listening(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(90)).is_ok()
}

fn is_studio_root(dir: &Path) -> bool {
    dir.join("ws").is_file()
        && dir.join(".gitmodules").is_file()
        && dir.join("engine").exists()
        && dir.join("world-builder").exists()
}

fn find_studio_root_from(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        if is_studio_root(dir) {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    None
}

fn detect_active_project(root: &Path, cwd: &Path) -> Option<String> {
    let projects = root.join("projects");
    let rel = cwd.strip_prefix(&projects).ok()?;
    let comps: Vec<_> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if comps.is_empty() {
        None
    } else if comps.len() >= 2 {
        let two = projects.join(&comps[0]).join(&comps[1]);
        if two.join("Cargo.toml").is_file() || two.join("grove.json").is_file() {
            Some(format!("{}/{}", comps[0], comps[1]))
        } else {
            Some(comps[0].clone())
        }
    } else {
        Some(comps[0].clone())
    }
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

fn extract_frontmatter_description(md: &str) -> Option<String> {
    let mut lines = md.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        let t = line.trim();
        if t == "---" {
            break;
        }
        if let Some(rest) = t.strip_prefix("description:") {
            let clean = rest.trim().trim_matches('"').trim_matches('\'');
            if !clean.is_empty() {
                let first_sentence = clean.split(". ").next().unwrap_or(clean);
                return Some(first_sentence.trim_end_matches('.').to_owned());
            }
        }
    }
    None
}
