//! One offline audition beside the WAVs. Embed measurements, local names and bounded preview audio.
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

use serde_json::{json, Value};

pub(super) fn track(stem: &str, doc: &Value) -> Value {
    let report = &doc["report"];
    let mut events = Vec::new();
    let offset = report["from"].as_f64().unwrap_or_default();
    for sound in report["sounds"].as_array().into_iter().flatten() {
        if sound["kind"] != "play" {
            continue;
        }
        for play in sound["plays"].as_array().into_iter().flatten() {
            if let (Some(from), Some(to)) = (play["from"].as_f64(), play["to"].as_f64()) {
                events.push(json!({
                    "start":(from - offset).max(0.), "end":(to - offset).max(0.),
                    "asset":sound["name"], "cue":play["cue"]
                }));
            }
        }
    }
    events.sort_by(|a, b| {
        a["start"]
            .as_f64()
            .partial_cmp(&b["start"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    json!({
        "stem": stem, "selector": report["alone"], "seconds": report["seconds"],
        "spectrum": doc["spectrogram"], "events":events,
        "lufs": report["loudness"], "peak": report["peak"], "levels": report["momentary"]
    })
}

fn html(data: &Value) -> String {
    // A selector, sound name or engine message can contain HTML, including a closing script tag.
    let safe = data.to_string().replace('<', "\\u003c");
    include_str!("listen.html")
        .replace("/* spectrum.css */", include_str!("spectrum.css"))
        .replace("/* player.js */", include_str!("player.js"))
        .replace("/* timeline.js */", include_str!("timeline.js"))
        .replace("/* spectrum.js */", include_str!("spectrum.js"))
        .replace("__THRUM_AUDITION__", &safe)
}

pub(super) fn write(
    path: &Path,
    name: &str,
    tracks: Vec<Value>,
    rows: &[Value],
    comparison: Option<&Value>,
) -> io::Result<()> {
    let faults: Vec<_> = rows
        .iter()
        .flat_map(|row| row["faults"].as_array().into_iter().flatten())
        .collect();
    let metrics = &rows[0]["metrics"];
    let data = json!({
        "name": name, "tracks": tracks, "faults": faults,
        "cues": metrics["cues"], "groups":metrics["groups"], "recording": metrics["recording"],
        "diagnostics": metrics["diagnostics"], "comparison":comparison
    });
    let markup = html(&data);
    let (start, end) = markup.split_once("<!-- audio -->").expect("audio slot");
    let mut out = io::BufWriter::new(File::create_new(path)?);
    out.write_all(start.as_bytes())?;
    super::samples::embed(&mut out, path, &tracks)?;
    out.write_all(end.as_bytes())?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_picker_orders_takes_by_playback_time_and_omits_loops() {
        let doc = json!({"report":{"from":7.0,"sounds":[
            {"kind":"play","name":"knock","plays":[{"from":8.5,"to":9.0,"cue":{"name":"door","source":"2"}}]},
            {"kind":"loop","name":"air","plays":[{"from":7,"to":12}]},
            {"kind":"play","name":"step","plays":[{"from":6.9,"to":7.25}]}
        ]}});
        let track = track("mix", &doc);
        assert_eq!(track["events"].as_array().unwrap().len(), 2);
        assert_eq!(track["events"][0]["asset"], "step");
        assert_eq!(track["events"][0]["start"], 0.);
        assert_eq!(track["events"][0]["end"], 0.25);
        assert_eq!(track["events"][1]["cue"]["source"], "2");
        assert_eq!(track["events"][1]["start"], 1.5);
    }

    #[test]
    fn report_text_stays_inside_the_data_element() {
        let data = json!({"name":"</script><img src=x>", "cue":"<horn>"});
        let page = html(&data);
        assert!(!page.contains("<img src=x>"));
        let embedded = page
            .split_once(r#"<script type="application/json" id="data">"#)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert_eq!(serde_json::from_str::<Value>(embedded).unwrap(), data);
    }
}
