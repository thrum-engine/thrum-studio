//! Rerun a route through the engine for the full mix and each named solo.
//! The brief supplies data, never a command line.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;
use serde_json::{json, Value};

use super::{check_capture, listen, page, Checks, Review};
use crate::ui::{Refusal, Ui, EXIT_OK};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Audition {
    pub name: String,
    seconds: Option<u32>,
    plan: Option<PathBuf>,
    replay: Option<PathBuf>,
    take: Option<String>,
    scene: Option<String>,
    #[serde(default)]
    solos: BTreeMap<String, String>,
    #[serde(flatten)]
    pub checks: Checks,
}

// Each name becomes a path component. Lowercase avoids collisions on case-insensitive disks.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
}

impl Audition {
    pub(super) fn runs(&self) -> usize {
        1 + self.solos.len()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !valid(&self.name)
            || self
                .solos
                .iter()
                .any(|(name, selector)| name == "mix" || !valid(name) || selector.trim().is_empty())
        {
            return Err("use a-z, digits, - and _ for audition and solo names, reserve mix for the full mix, and give every solo a selector".into());
        }
        let ways = [
            self.seconds.is_some(),
            self.plan.is_some(),
            self.replay.is_some(),
            self.take.is_some(),
        ];
        if ways.iter().filter(|&&yes| yes).count() != 1
            || self.seconds.is_some_and(|s| !(1..=60).contains(&s))
            || self
                .take
                .as_ref()
                .is_some_and(|take| take.trim().is_empty())
            || [&self.plan, &self.replay]
                .into_iter()
                .flatten()
                .any(|path| path.to_string_lossy().trim().is_empty())
        {
            return Err(format!(
                "{} needs exactly one of seconds (1 to 60), plan, replay or take",
                self.name
            ));
        }
        if self
            .scene
            .as_ref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err(format!("{} needs a nonempty scene name", self.name));
        }
        Ok(())
    }

    fn record(
        &self,
        engine: &Path,
        game: &Path,
        out: &Path,
        only: Option<&str>,
    ) -> Result<Value, String> {
        let mut cmd = Command::new(engine);
        cmd.current_dir(game)
            .args(["listen", "--spectrogram", "--out"])
            .arg(out);
        if let Some(seconds) = self.seconds {
            cmd.arg("--for").arg(seconds.to_string());
        }
        if let Some(plan) = &self.plan {
            cmd.arg("--plan").arg(plan);
        }
        if let Some(replay) = &self.replay {
            cmd.arg("--replay").arg(replay);
        }
        if let Some(take) = &self.take {
            cmd.arg("--take").arg(take);
        }
        if let Some(scene) = &self.scene {
            cmd.arg("--scene").arg(scene);
        }
        if let Some(name) = only {
            cmd.arg("--only").arg(name);
        }
        listen(cmd)
    }

    pub(super) fn run(&self, engine: &Path, game: &Path, review: &mut Review<'_>) {
        let folder = match fresh(game, &self.name) {
            Ok(folder) => folder,
            Err(error) => {
                review.add(Path::new(&self.name), Err(error.to_string()), |_, _| {
                    Value::Null
                });
                return;
            }
        };
        let start = review.rows.len();
        let mut tracks = Vec::new();
        let mix = folder.join("mix.wav");
        let result = self.record(engine, game, &mix, None);
        let seconds = result
            .as_ref()
            .ok()
            .and_then(|doc| doc["report"]["seconds"].as_f64());
        review.add(&mix, result, |doc, faults| {
            tracks.push(page::track("mix", doc));
            check_capture(&self.checks, doc, faults)
        });
        let Some(seconds) = seconds else { return };
        for (stem, selector) in &self.solos {
            let path = folder.join(stem).with_extension("wav");
            let result = self.record(engine, game, &path, Some(selector));
            review.add(&path, result, |doc, faults| {
                let metrics = check_solo(doc, selector, seconds, faults);
                if faults.is_empty() {
                    tracks.push(page::track(stem, doc));
                }
                metrics
            });
        }
        let path = folder.join("listen.html");
        match page::write(&path, &self.name, tracks, &review.rows[start..]) {
            Ok(()) => {
                if !review.ui.json {
                    println!("Listen  {}", path.display());
                }
                review.pages.push(path);
            }
            Err(error) => review.add(&path, Err(error.to_string()), |_, _| Value::Null),
        }
    }
}

fn check_solo(doc: &Value, selector: &str, seconds: f64, faults: &mut Vec<String>) -> Value {
    let report = &doc["report"];
    if report["alone"] != selector {
        faults.push(format!("expected a solo of {selector}"));
    }
    if report["seconds"].as_f64() != Some(seconds) {
        faults.push("solo duration differs from the full mix".into());
    }
    // Two individually audible sources can cancel. Also check the rendered solo
    // against the true peak meter's floor (1e-5, or -100 dBTP).
    if report["sounds"].as_array().is_none_or(Vec::is_empty)
        || !report["peak"].as_f64().is_some_and(|db| db > -100.0)
    {
        faults.push(format!("no sound heard for {selector}"));
    }
    json!({"solo":selector,"seconds":report["seconds"],"lufs":report["loudness"],"peak_dbtp":report["peak"],"bands":doc["spectrogram"]["bands"]})
}

/// Inspect a single local file without executing any game, writing beside it or modifying it.
pub(super) fn inspect_file(engine: &Path, file: &Path, ui: &Ui) -> Result<u8, Refusal> {
    let bad =
        |error: String| Refusal::runtime("audio-file", format!("{}: {error}", file.display()));
    let input = file.canonicalize().map_err(|e| bad(e.to_string()))?;
    if !input.is_file() {
        return Err(bad("supply a regular file".into()));
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let here = std::env::current_dir().map_err(|e| bad(e.to_string()))?;
    let folder = fresh(&here, "recording").map_err(|e| bad(e.to_string()))?;
    let preview = folder.join("mix.wav");
    let mut command = Command::new(engine);
    command
        .arg("listen")
        .arg(input)
        .args(["--spectrogram", "--out"])
        .arg(&preview);
    let doc = listen(command).map_err(|e| {
        // Only remove an empty directory on failure.
        let _ = fs::remove_dir(&folder);
        bad(e)
    })?;
    let report = &doc["report"];
    let row = json!({"path":file,"preview":preview,"metrics":{
        "recording":true, "seconds":report["seconds"],"lufs":report["loudness"],
        "peak_dbtp":report["peak"],"bands":doc["spectrogram"]["bands"],"groups":report["groups"],
        "diagnostics":doc["recording"]["faults"]
    }});
    let path = folder.join("listen.html");
    page::write(
        &path,
        &name,
        vec![page::track("mix", &doc)],
        std::slice::from_ref(&row),
    )
    .map_err(|e| bad(e.to_string()))?;
    if ui.json {
        ui.print_json(&json!({"ok":true,"files":[row],"pages":[path]}));
    } else {
        for issue in row["metrics"]["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(issue) = issue.as_str() {
                println!("Note    {issue}");
            }
        }
        println!("Listen  {}", path.display());
    }
    Ok(EXIT_OK)
}

fn fresh(game: &Path, name: &str) -> io::Result<PathBuf> {
    let root = game.join("target/audio");
    fs::create_dir_all(&root)?;
    let mut folder = root.join(name);
    let mut number = 1;
    loop {
        match fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                number += 1;
                folder = root.join(format!("{name}-{number}"));
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_route_and_separate_names_are_required() {
        let valid = json!({"name":"launch","seconds":6,"require":{"start":0.5},"solos":{"car":"layer[2]:drive"}});
        let read = |doc| serde_json::from_value::<Audition>(doc);
        assert!(read(valid.clone()).unwrap().validate().is_ok());
        for change in [
            json!({"name":"../assets"}),
            json!({"solos":{"mix":"car"}}),
            json!({"seconds":61}),
            json!({"plan":"other.json"}),
            json!({"solos":{"car":""}}),
        ] {
            let mut bad = valid.clone();
            bad.as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            assert!(read(bad).unwrap().validate().is_err());
        }
        assert!(read(json!({"name":"race","seconds":6,"min_luf":-20})).is_err());
    }

    #[test]
    fn silent_wrong_or_short_solos_fail() {
        let mut faults = vec![];
        check_solo(
            &json!({"report":{"seconds":4,"alone":"layer:road","sounds":[{}],"peak":-20.0}}),
            "layer:road",
            4.,
            &mut faults,
        );
        assert!(faults.is_empty());
        check_solo(
            &json!({"report":{"seconds":3,"alone":"layer:other","sounds":[]}}),
            "layer:road",
            4.,
            &mut faults,
        );
        assert_eq!(faults.len(), 3);
        faults.clear();
        check_solo(
            &json!({"report":{"seconds":4,"alone":"layer:road","sounds":[{},{}],"peak":-100.0}}),
            "layer:road",
            4.,
            &mut faults,
        );
        assert_eq!(faults, ["no sound heard for layer:road"]);
    }
}
