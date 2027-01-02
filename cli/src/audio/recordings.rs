//! Preview a recording, or listen across a mix edit without running a game.
use std::{collections::BTreeSet, fs, path::Path, process::Command};

use serde_json::{json, Value};

use super::{listen, page, render::fresh};
use crate::ui::{Refusal, Ui, EXIT_OK};

fn change(a: &Value, b: &Value) -> Option<f64> {
    Some(b.as_f64()? - a.as_f64()?)
}

// Missing is different from playing and being masked. A row for a lost cue
// keeps its original position, even when the capture started midway through play.
fn compare(a: &Value, b: &Value) -> Value {
    let names: BTreeSet<_> = [a, b]
        .into_iter()
        .filter_map(|m| m["groups"].as_object())
        .flat_map(|groups| groups.keys())
        .collect();
    let mut groups = json!({});
    for name in names {
        let before = &a["groups"][name];
        let after = &b["groups"][name];
        let at = |group: &Value, metrics: &Value| {
            let from = metrics["from"].as_f64().unwrap_or_default();
            group["first_second"].as_f64().map(|t| (t - from).max(0.))
        };
        groups[name] = json!({
            "before":before["through"], "after":after["through"],
            "change":change(&before["through"], &after["through"]),
            "before_at":at(before, a), "after_at":at(after, b)
        });
    }
    json!({
        "loudness_lu":change(&a["lufs"], &b["lufs"]),
        "peak_db":change(&a["peak_dbtp"], &b["peak_dbtp"]),
        "groups":groups
    })
}

fn read(engine: &Path, file: &Path, folder: &Path, stem: &str) -> Result<(Value, Value), String> {
    let input = file.canonicalize().map_err(|e| e.to_string())?;
    if !input.is_file() {
        return Err("supply a regular file".into());
    }
    let preview = folder.join(stem).with_extension("wav");
    let mut command = Command::new(engine);
    command
        .arg("listen")
        .arg(input)
        .args(["--spectrogram", "--out"])
        .arg(&preview);
    let doc = listen(command)?;
    let report = &doc["report"];
    let row = json!({"path":file,"preview":preview,"metrics":{
        "recording":true, "seconds":doc["spectrogram"]["seconds"], "from":report["from"],
        "lufs":report["loudness"], "peak_dbtp":report["peak"],
        "bands":doc["spectrogram"]["bands"],"groups":report["groups"],
        "diagnostics":doc["recording"]["faults"]
    }});
    let mut track = page::track(stem, &doc);
    track["seconds"] = row["metrics"]["seconds"].clone();
    if stem != "mix" {
        track["selector"] = json!(file.file_name().unwrap_or_default().to_string_lossy());
        track["notes"] = row["metrics"]["diagnostics"].clone();
    }
    Ok((track, row))
}

pub(super) fn preview(engine: &Path, files: &[&Path], ui: &Ui) -> Result<u8, Refusal> {
    let bad = |error: String| Refusal::runtime("audio-file", error);
    let here = std::env::current_dir().map_err(|e| bad(e.to_string()))?;
    let pair = files.len() == 2;
    let stems: &[&str] = if pair { &["before", "after"] } else { &["mix"] };
    let folder = fresh(&here, if pair { "comparison" } else { "recording" })
        .map_err(|e| bad(e.to_string()))?;
    let result = write_preview(engine, files, ui, &folder, stems);
    if result.is_err() {
        // Only discard the previews this command requested in its fresh directory.
        // Never recurse into an unexpected entry or touch a source recording.
        for stem in stems {
            for ext in ["wav", "listen.png"] {
                let _ = fs::remove_file(folder.join(stem).with_extension(ext));
            }
        }
        let _ = fs::remove_dir(&folder);
    }
    result
}

fn write_preview(
    engine: &Path,
    files: &[&Path],
    ui: &Ui,
    folder: &Path,
    stems: &[&str],
) -> Result<u8, Refusal> {
    let bad = |error: String| Refusal::runtime("audio-file", error);
    let pair = files.len() == 2;
    let path = folder.join("listen.html");
    let mut rows = Vec::new();
    let mut tracks = Vec::new();
    for (&file, &stem) in files.iter().zip(stems) {
        let (track, row) = read(engine, file, folder, stem)
            .map_err(|e| bad(format!("{}: {e}", file.display())))?;
        tracks.push(track);
        rows.push(row);
    }
    let name = files[0].file_name().unwrap_or_default().to_string_lossy();
    let mut result = json!({"ok":true,"pages":[path]});
    if pair {
        // The listener writes both previews as plain 48 kHz stereo PCM with the same header.
        // Compare frames exactly. Duration rounded to seconds can hide a one-sample drift.
        let bytes = |stem: &str| {
            fs::metadata(folder.join(stem).with_extension("wav"))
                .map(|m| m.len())
                .map_err(|e| bad(e.to_string()))
        };
        if bytes("before")? != bytes("after")? {
            let seconds = |i: usize| tracks[i]["seconds"].as_f64().unwrap_or_default();
            return Err(bad(format!(
                "comparison needs matching lengths ({:.5} s and {:.5} s). Record the same duration or open each file with thrum audio",
                seconds(0), seconds(1)
            )));
        }
        result["comparison"] = compare(&rows[0]["metrics"], &rows[1]["metrics"]);
    }
    page::write(
        &path,
        if pair { "Compare takes" } else { &name },
        tracks,
        &rows,
        result.get("comparison"),
    )
    .map_err(|e| bad(e.to_string()))?;
    if ui.json {
        result["files"] = Value::Array(rows);
        ui.print_json(&result);
    } else {
        for row in &rows {
            for issue in row["metrics"]["diagnostics"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                println!(
                    "Note    {}  {issue}",
                    row["path"].as_str().unwrap_or_default()
                );
            }
        }
        println!("Listen  {}", path.display());
    }
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comparison_keeps_absences_sources_and_both_file_clocks() {
        let before = json!({"from":10.,"lufs":-23.,"peak_dbtp":-5.,"groups":{
            "cue:step":{"through":0.25,"first_second":11.},
            "cue[1]:step":{"through":0.,"first_second":9.8}
        }});
        let after = json!({"from":20.,"lufs":-22.,"peak_dbtp":-5.5,"groups":{
            "cue:step":{"through":0.75,"first_second":22.},
            "cue[2]:step":{"through":1.,"first_second":21.}
        }});
        let delta = compare(&before, &after);
        assert_eq!(delta["loudness_lu"], 1.);
        assert_eq!(delta["peak_db"], -0.5);
        let groups = &delta["groups"];
        assert_eq!(
            groups["cue:step"],
            json!({"before":0.25,"after":0.75,"change":0.5,"before_at":1.,"after_at":2.})
        );
        assert_eq!(groups["cue[1]:step"]["before_at"], 0.);
        assert_eq!(groups["cue[1]:step"]["before"], 0.);
        assert!(groups["cue[1]:step"]["change"].is_null());
        assert!(groups["cue[2]:step"]["before"].is_null());
        assert_eq!(groups["cue[2]:step"]["after"], 1.);
        assert_eq!(
            compare(&Value::Null, &Value::Null),
            json!({"groups":{},"loudness_lu":null,"peak_db":null})
        );
    }
}
