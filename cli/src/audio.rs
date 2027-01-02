//! Run the engine listener against a project's source inventory and captured routes.
mod page;
mod recordings;
mod render;
mod samples;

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

const SCHEMA: &str = include_str!("audio/brief.schema.json");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Measure,
    Render,
    Validate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    // Editor metadata only. Validation never opens a schema file or URL.
    #[serde(rename = "$schema")]
    _schema: Option<String>,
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

fn parse(bytes: &[u8], mode: Mode) -> Result<Brief, String> {
    let brief: Brief = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if brief.clips.is_empty() && brief.captures.is_empty() && brief.auditions.is_empty() {
        return Err("supply clips, captures or auditions".into());
    }
    if brief.max_cooked_bytes.is_some() && brief.clips.is_empty() {
        return Err("max_cooked_bytes needs a list of clips".into());
    }
    if brief
        .clips
        .iter()
        .map(|c| &c.path)
        .chain(brief.captures.iter().map(|c| &c.path))
        .any(|p| p.to_string_lossy().trim().is_empty())
    {
        return Err("each clip and capture needs a file path".into());
    }
    for clip in &brief.clips {
        if mode == Mode::Validate
            && (clip.origin.trim().is_empty() || clip.license.trim().is_empty())
        {
            return Err(format!(
                "{} needs an origin and license",
                clip.path.display()
            ));
        }
        if clip.channels.is_some_and(|count| !matches!(count, 1 | 2)) {
            return Err(format!("{} needs 1 or 2 channels", clip.path.display()));
        }
    }
    if !brief.auditions.is_empty() && mode == Mode::Measure {
        return Err("auditions run the game beside this brief. Use --validate to check the brief or --render for a trusted game".into());
    }
    if brief.auditions.is_empty() && mode == Mode::Render {
        return Err("--render needs at least one audition".into());
    }
    for audition in &brief.auditions {
        audition.validate()?;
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
            return Err(format!(
                "{} needs ordered loudness bounds and named shares from 0 to 1",
                name
            ));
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
        let detail = String::from_utf8_lossy(detail);
        let answer = serde_json::from_str::<Value>(&detail).unwrap_or_default();
        let message = answer["error"].as_str().unwrap_or_else(|| detail.trim());
        if message.contains("unexpected argument --spectrogram") {
            let engine = Path::new(command.get_program());
            return Err(format!(
                "{} predates the spectrogram grid. Build the engine pinned by Studio with `engine/dev cargo build -p thrum-cli` or set THRUM_BIN to a matching build.",
                engine.display()
            ));
        }
        return Err(format!("engine listener failed: {message}"));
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
        let recording = sounds
            .filter(|s| s["name"] == *name && s["seconds"].as_f64().is_some_and(|s| s > 0.0))
            .max_by(|a, b| {
                a["through"]
                    .as_f64()
                    .partial_cmp(&b["through"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        // The engine combines weighted measurements before equal recordings are grouped.
        // A cue can span many takes and a layer can share a clip with another source.
        let group = report["groups"]
            .get(name)
            .filter(|s| s["voices"].as_u64().unwrap_or(0) > 0);
        let Some(sound) = group.or(recording) else {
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
        let first = sound["first_second"].as_f64().or_else(|| {
            sound["plays"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|play| play["from"].as_f64())
                .min_by(f64::total_cmp)
        });
        // Retained audio can begin part way through a run. Keep both clocks explicit.
        let offset = report["from"].as_f64().unwrap_or(0.);
        let position = first.map(|time| (time - offset).max(0.));
        cues.insert(
            name,
            json!({
                "through":through, "min_through":min,
                "hidden_by":sound["hidden_by"], "first_second":first, "position":position
            }),
        );
    }
    json!({"seconds":report["seconds"],"lufs":loud,"peak_dbtp":peak,"cues":cues,
        "groups":report["groups"],"bands":doc["spectrogram"]["bands"]})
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

fn is_recording(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    [".wav", ".ogg", ".standin.ron"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let (name, mode) = match args {
        [flag, before, after] if flag == "--compare" => {
            let pair = [Path::new(before), Path::new(after)];
            if !pair.iter().all(|p| is_recording(p)) {
                return Err(Refusal::usage(
                    "audio-file",
                    "--compare takes two local WAV, Ogg Vorbis or .standin.ron recordings",
                ));
            }
            return recordings::preview(&listener(ws)?, &pair, ui);
        }
        [flag] if flag == "--schema" => {
            print!("{SCHEMA}");
            return Ok(EXIT_OK);
        }
        [name] if !name.starts_with("--") => (name, Mode::Measure),
        [name, flag] if flag == "--render" && !name.starts_with("--") => (name, Mode::Render),
        [flag, name] if flag == "--render" && !name.starts_with("--") => (name, Mode::Render),
        [name, flag] if flag == "--validate" && !name.starts_with("--") => (name, Mode::Validate),
        [flag, name] if flag == "--validate" && !name.starts_with("--") => (name, Mode::Validate),
        _ => return Err(Refusal::usage(
            "audio-brief",
            "use thrum audio <brief.json> [--validate|--render], thrum audio --schema, thrum audio <recording> or thrum audio --compare <before> <after>. Add --json for measurements",
        )),
    };
    let path = Path::new(name);
    if is_recording(path) {
        if mode != Mode::Measure {
            return Err(Refusal::usage(
                "audio-file",
                "--render and --validate take a brief. Omit them to inspect a recording",
            ));
        }
        return recordings::preview(&listener(ws)?, &[path], ui);
    }
    let bad =
        |message: String| Refusal::usage("audio-brief", format!("{}: {message}", path.display()));
    let bytes = fs::read(path).map_err(|e| bad(e.to_string()))?;
    let brief = parse(&bytes, mode).map_err(bad)?;
    if mode == Mode::Validate {
        let runs: usize = brief.auditions.iter().map(render::Audition::runs).sum();
        let (clips, captures, auditions) = (
            brief.clips.len(),
            brief.captures.len(),
            brief.auditions.len(),
        );
        if ui.json {
            ui.print_json(
                &json!({"ok":true,"validated":"brief","clips":clips,"captures":captures,
                "auditions":auditions,"planned_game_runs":runs}),
            );
        } else {
            println!("Valid brief · {clips} clips · {captures} captures · {auditions} auditions · {runs} planned game runs");
            println!("No recordings opened or games run.");
        }
        return Ok(EXIT_OK);
    }
    let base = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let engine = listener(ws)?;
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
    if mode == Mode::Render {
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

fn listener(ws: &StudioWorkspace) -> Result<PathBuf, Refusal> {
    ws.resolve_engine_thrum_bin()
        .and_then(|path| path.canonicalize().ok())
        .ok_or_else(|| Refusal::runtime("missing-engine-thrum", "build thrum-cli first"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_examples_validate_offline_and_auditions_still_need_render() {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let examples = schema["examples"].as_array().unwrap();
        let mut runs = Vec::new();
        for example in examples {
            let bytes = serde_json::to_vec(example).unwrap();
            let brief = parse(&bytes, Mode::Validate).unwrap();
            let count = brief
                .auditions
                .iter()
                .map(render::Audition::runs)
                .sum::<usize>();
            runs.push(count);
            assert_eq!(parse(&bytes, Mode::Measure).is_ok(), count == 0);
            assert_eq!(parse(&bytes, Mode::Render).is_ok(), count > 0);
        }
        assert_eq!(runs, [3, 2, 0, 0]);
        let mut local = examples[0].clone();
        local["$schema"] = json!("./target/audio-brief.schema.json");
        assert!(parse(&serde_json::to_vec(&local).unwrap(), Mode::Validate).is_ok());
    }

    #[test]
    fn validation_catches_mistakes_before_opening_any_recording_or_game() {
        for brief in [
            json!({"auditions":[]}),
            json!({"clips":[{"path":"field.wav","origin":"   ","license":"mine"}]}),
            json!({"captures":[{"path":"  "}]}),
            json!({"captures":[{"path":"walk.wav","require":{"cue:steps":1.1}}]}),
            json!({"auditions":[{"name":"room","plan":"  "}]}),
            json!({"auditions":[{"name":"room","seconds":3,"scene":""}]}),
            json!({"auditions":[{"name":"room","seconds":3,"min_lufs":-14,"max_lufs":-20}]}),
            json!({"auditions":[{"name":"room","seconds":3,"solos":{"mix":"cue:door"}}]}),
        ] {
            let bytes = serde_json::to_vec(&brief).unwrap();
            assert!(parse(&bytes, Mode::Validate).is_err(), "{brief}");
        }
    }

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

    #[test]
    fn named_events_and_layers_use_the_group_measurement_and_the_local_playback_clock() {
        let checks: Checks = serde_json::from_value(json!({"require":{
            "cue:step":0.45,"cue[2]:step":0.3,"layer:rain":0.05
        }}))
        .unwrap();
        let doc = json!({"report":{"from":8,"seconds":4,"loudness":-21,"peak":-3,
            "groups":{"cue:step":{"voices":8,"first_second":8.3,"through":0.5},
                "cue[2]:step":{"voices":4,"first_second":9.25,"through":0.2,"hidden_by":["wind",0.6]},
                "layer:rain":{"voices":2,"first_second":8,"through":0.1}},
            "sounds":[{"name":"sounds/step-a","through":0.9,"seconds":0.1}]
        }});
        let mut faults = vec![];
        let metrics = check_capture(&checks, &doc, &mut faults);
        assert_eq!(faults.len(), 1);
        assert!(faults[0].contains("cue[2]:step") && faults[0].contains("wind"));
        assert_eq!(metrics["cues"]["cue[2]:step"]["position"], 1.25);
        assert_eq!(metrics["cues"]["cue:step"]["through"], 0.5);
        assert_eq!(metrics["cues"]["layer:rain"]["position"], 0.);
    }
}
