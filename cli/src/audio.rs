//! Run the engine listener against a project's source inventory and captured routes.
mod page;
mod render;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    ui::{Refusal, Ui, EXIT_OK, EXIT_RUNTIME},
    workspace::StudioWorkspace,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    #[serde(default)]
    clips: Vec<Clip>,
    max_cooked_bytes: Option<u64>,
    #[serde(default)]
    captures: Vec<Capture>,
    #[serde(default)]
    auditions: Vec<render::Audition>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clip {
    path: PathBuf,
    origin: String,
    license: String,
    channels: Option<u8>,
    #[serde(default)]
    looped: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capture {
    path: PathBuf,
    #[serde(flatten)]
    checks: Checks,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checks {
    #[serde(default)]
    require: BTreeMap<String, f64>,
    min_lufs: Option<f64>,
    max_lufs: Option<f64>,
    max_peak_dbtp: Option<f64>,
}

fn read(path: &Path, render: bool) -> Result<Brief, Refusal> {
    let bad =
        |message: String| Refusal::usage("audio-brief", format!("{}: {message}", path.display()));
    let bytes = fs::read(path).map_err(|e| bad(e.to_string()))?;
    let brief: Brief = serde_json::from_slice(&bytes).map_err(|e| bad(e.to_string()))?;
    if brief.clips.is_empty() && brief.captures.is_empty() && brief.auditions.is_empty() {
        return Err(bad("supply clips, captures or auditions".into()));
    }
    if brief.max_cooked_bytes.is_some() && brief.clips.is_empty() {
        return Err(bad("max_cooked_bytes needs a list of clips".into()));
    }
    for clip in &brief.clips {
        if clip.channels.is_some_and(|count| !matches!(count, 1 | 2)) {
            return Err(bad(format!(
                "{} needs 1 or 2 channels",
                clip.path.display()
            )));
        }
    }
    if !brief.auditions.is_empty() && !render {
        return Err(bad(
            "auditions run the game beside this brief. Use --render for a trusted game".into(),
        ));
    }
    if brief.auditions.is_empty() && render {
        return Err(bad("--render needs at least one audition".into()));
    }
    for audition in &brief.auditions {
        audition.validate().map_err(bad)?;
    }
    let captures = brief
        .captures
        .iter()
        .map(|c| (c.path.display().to_string(), &c.checks));
    let runs = brief.auditions.iter().map(|a| (a.name.clone(), &a.checks));
    for (name, capture) in captures.chain(runs) {
        if capture
            .min_lufs
            .zip(capture.max_lufs)
            .is_some_and(|(lo, hi)| lo > hi)
            || capture
                .require
                .iter()
                .any(|(name, v)| name.trim().is_empty() || !(0.0..=1.0).contains(v))
        {
            return Err(bad(format!(
                "{} needs ordered loudness bounds and named shares from 0 to 1",
                name
            )));
        }
    }
    Ok(brief)
}

fn inspect(engine: &Path, path: &Path) -> Result<Value, String> {
    let file = path.canonicalize().map_err(|e| e.to_string())?;
    if !file.is_file() {
        return Err("expected a local audio file".into());
    }
    let mut command = Command::new(engine);
    command.arg("listen").arg(file).arg("--no-picture");
    listen(command)
}

fn listen(mut command: Command) -> Result<Value, String> {
    let output = command
        .args(["--message-format", "json"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let detail = if output.stdout.is_empty() {
            &output.stderr
        } else {
            &output.stdout
        };
        return Err(format!(
            "engine listener failed: {}",
            String::from_utf8_lossy(detail).trim()
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("expected thrum listen JSON: {e}"))
}

fn check_clip(clip: &Clip, doc: &Value, faults: &mut Vec<String>) -> Value {
    if clip.origin.trim().is_empty() || clip.license.trim().is_empty() {
        faults.push("record the origin and license".into());
    }
    let recording = &doc["recording"];
    let cooked = &recording["cooked"];
    if let Some(expected) = clip.channels {
        match cooked["channels"].as_u64() {
            Some(found) if found != u64::from(expected) => {
                faults.push(format!(
                    "expected {expected} audio channel(s), found {found}"
                ));
            }
            None => faults.push("engine did not report cooked channels".into()),
            _ => {}
        }
    }
    for field in ["faults", "loop_faults"] {
        if field == "loop_faults" && !clip.looped {
            continue;
        }
        if let Some(issues) = recording[field].as_array() {
            faults.extend(issues.iter().filter_map(Value::as_str).map(str::to_owned));
        } else {
            faults.push("expected a source recording with engine diagnostics".into());
            break;
        }
    }
    if clip.looped {
        // Count frames at the 20 ms boundary. A duration rounded to f32 can fall just short of it.
        let long_enough = match (cooked["frames"].as_u64(), cooked["rate_hz"].as_u64()) {
            (Some(frames), Some(rate)) if rate > 0 => frames >= rate.div_ceil(50),
            _ => recording["levels"]["seconds"]
                .as_f64()
                .is_some_and(|s| s >= f64::from(0.02_f32)),
        };
        if !long_enough {
            faults.push("expected at least 20 ms to judge the seam".into());
        }
    }
    json!({"origin":clip.origin,"license":clip.license,"levels":recording["levels"],
        "join":recording["join"],"cooked":cooked})
}

// Sum each source entry once. An unreadable file means the total is unknown.
fn bank_size(clips: &[Value], limit: Option<u64>) -> (Option<u64>, Option<String>) {
    let size = clips.iter().try_fold(0_u64, |sum, clip| {
        sum.checked_add(clip["metrics"]["cooked"]["bytes"].as_u64()?)
    });
    let issue = match (size, limit) {
        (Some(bytes), Some(max)) if bytes > max => Some(format!(
            "cooked clips use {bytes} bytes, {} above the {max} byte budget",
            bytes - max
        )),
        (None, Some(_)) => Some("missing cooked size, cannot check the clip budget".into()),
        _ => None,
    };
    (size, issue)
}

fn check_capture(capture: &Checks, doc: &Value, faults: &mut Vec<String>) -> Value {
    let report = &doc["report"];
    if doc.get("recording").is_some() || !report["seconds"].as_f64().is_some_and(|s| s > 0.0) {
        faults.push("supply an original thrum listen WAV with its embedded report".into());
        return Value::Null;
    }
    if report["alone"].is_string() {
        faults.push("capture the whole mix without --only".into());
    }
    let loud = report["loudness"].as_f64();
    let peak = report["peak"].as_f64();
    if loud.is_none() || peak.is_none() {
        faults.push("missing mix levels".into());
    }
    if let Some((level, min)) = loud.zip(capture.min_lufs).filter(|(l, m)| l < m) {
        faults.push(format!("{level:.1} LUFS below {min}"));
    }
    if let Some((level, max)) = loud.zip(capture.max_lufs).filter(|(l, m)| l > m) {
        faults.push(format!("{level:.1} LUFS above {max}"));
    }
    if let Some((level, max)) = peak.zip(capture.max_peak_dbtp).filter(|(l, m)| l > m) {
        faults.push(format!("{level:.1} dBTP above {max}"));
    }
    if report["limited"]["over"]
        .as_f64()
        .is_some_and(|over| over > 0.0)
    {
        faults.push(format!(
            "over full scale before limiting, loudest sources {}",
            report["limited"]["by"]
        ));
    }
    let mut cues = BTreeMap::new();
    for (name, min) in &capture.require {
        let sounds = report["sounds"].as_array().into_iter().flatten();
        let Some(sound) = sounds
            .filter(|s| s["name"] == *name && s["seconds"].as_f64().is_some_and(|s| s > 0.0))
            .max_by(|a, b| {
                a["through"]
                    .as_f64()
                    .partial_cmp(&b["through"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        else {
            faults.push(format!("{name} was never heard"));
            continue;
        };
        let through = sound["through"].as_f64().unwrap_or(-1.);
        if through < *min {
            let masker = sound["hidden_by"][0].as_str().unwrap_or("unknown");
            faults.push(format!(
                "{name} came through {through:.2}, below {min}, masked by {masker}"
            ));
        }
        let first = sound["plays"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|play| play["from"].as_f64())
            .min_by(f64::total_cmp);
        cues.insert(
            name,
            json!({
                "through":through, "min_through":min,
                "hidden_by":sound["hidden_by"], "first_second":first
            }),
        );
    }
    json!({"seconds":report["seconds"],"lufs":loud,"peak_dbtp":peak,"cues":cues})
}

struct Review<'a> {
    ui: &'a Ui,
    passed: bool,
    rows: Vec<Value>,
    pages: Vec<PathBuf>,
}

impl Review<'_> {
    fn add(
        &mut self,
        file: &Path,
        result: Result<Value, String>,
        judge: impl FnOnce(&Value, &mut Vec<String>) -> Value,
    ) {
        let mut faults = Vec::new();
        let metrics = match result {
            Ok(doc) => judge(&doc, &mut faults),
            Err(error) => {
                faults.push(error);
                Value::Null
            }
        };
        self.passed &= faults.is_empty();
        if !self.ui.json {
            println!(
                "{}  {}",
                if faults.is_empty() { "PASS" } else { "FAIL" },
                file.display()
            );
            for issue in &faults {
                println!("  {issue}");
            }
        }
        self.rows
            .push(json!({"path":file,"metrics":metrics,"faults":faults}));
    }
}

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let (name, render) = match args {
        [name] if name != "--render" => (name, false),
        [name, flag] if flag == "--render" => (name, true),
        [flag, name] if flag == "--render" => (name, true),
        _ => {
            return Err(Refusal::usage(
                "audio-brief",
                "use thrum audio <brief.json> [--render] [--json]",
            ))
        }
    };
    let path = Path::new(name);
    let brief = read(path, render)?;
    let base = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let engine = ws
        .resolve_engine_thrum_bin()
        .and_then(|path| path.canonicalize().ok())
        .ok_or_else(|| Refusal::runtime("missing-engine-thrum", "build thrum-cli first"))?;
    let mut review = Review {
        ui,
        passed: true,
        rows: Vec::new(),
        pages: Vec::new(),
    };
    for clip in &brief.clips {
        review.add(
            &clip.path,
            inspect(&engine, &base.join(&clip.path)),
            |doc, faults| check_clip(clip, doc, faults),
        );
    }
    let (size, budget_fault) = bank_size(&review.rows, brief.max_cooked_bytes);
    if let Some(issue) = &budget_fault {
        review.passed = false;
        if !ui.json {
            println!("FAIL  {issue}");
        }
    } else if let Some(bytes) = size.filter(|_| !brief.clips.is_empty()) {
        if !ui.json {
            println!("{} cooked clip(s), {bytes} bytes", brief.clips.len());
        }
    }
    for capture in &brief.captures {
        review.add(
            &capture.path,
            inspect(&engine, &base.join(&capture.path)),
            |doc, faults| check_capture(&capture.checks, doc, faults),
        );
    }
    if render {
        let game = base
            .canonicalize()
            .map_err(|why| Refusal::runtime("audio-game", why.to_string()))?;
        for audition in &brief.auditions {
            audition.run(&engine, &game, &mut review);
        }
    }
    if ui.json {
        ui.print_json(&json!({
            "ok":review.passed, "files":review.rows, "pages":review.pages,
            "bank":{"clips":brief.clips.len(), "cooked_bytes":size,
                    "max_cooked_bytes":brief.max_cooked_bytes,"fault":budget_fault}
        }));
    }
    Ok(if review.passed { EXIT_OK } else { EXIT_RUNTIME })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_faults_apply_only_to_loops_and_need_attribution() {
        let mut clip: Clip =
            serde_json::from_value(json!({"path":"tap.wav","origin":"own","license":"private"}))
                .unwrap();
        let recording =
            json!({"recording":{"levels":{"seconds":0.5},"faults":[],"loop_faults":["click"]}});
        let mut faults = vec![];
        check_clip(&clip, &recording, &mut faults);
        assert!(faults.is_empty());
        clip.looped = true;
        clip.origin.clear();
        check_clip(&clip, &recording, &mut faults);
        assert_eq!(faults, ["record the origin and license", "click"]);
    }

    #[test]
    fn exactly_twenty_milliseconds_can_be_checked_for_a_seam() {
        let clip: Clip = serde_json::from_value(json!({
            "path":"buzz.wav","origin":"own","license":"private","looped":true
        }))
        .unwrap();
        let mut doc = json!({"recording":{
            "cooked":{"frames":960,"rate_hz":48000}, "levels":{"seconds":0.02_f32},
            "faults":[], "loop_faults":[]
        }});
        let mut faults = vec![];
        check_clip(&clip, &doc, &mut faults);
        assert!(faults.is_empty());
        doc["recording"]["cooked"]["frames"] = json!(959);
        check_clip(&clip, &doc, &mut faults);
        assert!(faults[0].contains("20 ms"));
    }

    #[test]
    fn channels_and_bank_budget_report_the_actual_cost() {
        let clip: Clip = serde_json::from_value(json!({
            "path":"road.ogg","origin":"own","license":"private","channels":1
        }))
        .unwrap();
        let recording = json!({"recording":{
            "cooked":{"channels":2,"bytes":4096},"levels":{"seconds":0.5},"faults":[]
        }});
        let mut faults = vec![];
        let metrics = check_clip(&clip, &recording, &mut faults);
        assert!(faults[0].contains("found 2"));
        let rows = vec![json!({"metrics":metrics}), json!({"metrics":metrics})];
        assert_eq!(bank_size(&rows, Some(8192)), (Some(8192), None));
        assert!(bank_size(&rows, Some(8191)).1.unwrap().contains("1 above"));
        assert!(bank_size(&[Value::Null], Some(10000)).1.is_some());
    }

    #[test]
    fn thresholds_include_the_boundary_and_identify_the_masker_and_missing_cue() {
        let capture: Capture = serde_json::from_value(json!({
            "path": "race.wav", "require": {"horn":0.6, "bell":0.2}, "min_lufs":-23, "max_peak_dbtp":-1
        })).unwrap();
        let mut doc = json!({"report":{"seconds":4,"loudness":-23,"peak":-1,"sounds":[{"name":"horn","seconds":0.1,"through":0.6},{"name":"bell","seconds":0.2,"through":0.2}]}});
        let mut faults = vec![];
        doc["report"]["sounds"][0]["plays"] = json!([{"from":1.5},{"from":0.7}]);
        let metrics = check_capture(&capture.checks, &doc, &mut faults);
        assert!(faults.is_empty());
        assert_eq!(metrics["cues"]["horn"]["first_second"], 0.7);
        assert_eq!(metrics["cues"]["horn"]["min_through"], 0.6);
        assert!(metrics["cues"]["bell"]["first_second"].is_null());
        doc["report"]["sounds"][0]["hidden_by"] = json!(["motor", 0.9]);
        doc["report"]["sounds"][0]["through"] = json!(0.1);
        doc["report"]["sounds"][1]["seconds"] = json!(0);
        doc["report"]["peak"] = json!(-0.2);
        doc["report"]["limited"] = json!({"by":["motor"],"over":1.5});
        check_capture(&capture.checks, &doc, &mut faults);
        assert_eq!(faults.len(), 4);
        assert!(faults.iter().any(|f| f.contains("masked by motor")));
        assert!(faults.iter().any(|f| f.contains("bell was never heard")));
    }

    #[test]
    fn a_solo_or_plain_recording_cannot_pass_as_a_mix() {
        let capture: Capture = serde_json::from_value(json!({"path":"race.wav"})).unwrap();
        let mut faults = vec![];
        check_capture(
            &capture.checks,
            &json!({"recording":{},"report":{"seconds":4}}),
            &mut faults,
        );
        check_capture(
            &capture.checks,
            &json!({"report":{"alone":"wind","seconds":4,"loudness":-21,"peak":-6}}),
            &mut faults,
        );
        assert_eq!(faults.len(), 2);
    }
}
