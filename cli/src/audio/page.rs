//! One portable audition beside the WAVs. Only embed listener measurements and local stem names.
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

use serde_json::{json, Value};

pub(super) fn track(stem: &str, report: &Value) -> Value {
    json!({
        "stem": stem, "selector": report["alone"], "seconds": report["seconds"],
        "lufs": report["loudness"], "peak": report["peak"], "levels": report["momentary"]
    })
}

fn html(data: &Value) -> String {
    // A selector, sound name or engine message can contain HTML, including a closing script tag.
    let safe = data.to_string().replace('<', "\\u003c");
    include_str!("listen.html").replace("__THRUM_AUDITION__", &safe)
}

pub(super) fn write(path: &Path, name: &str, tracks: Vec<Value>, rows: &[Value]) -> io::Result<()> {
    let faults: Vec<_> = rows
        .iter()
        .flat_map(|row| row["faults"].as_array().into_iter().flatten())
        .collect();
    let data = json!({
        "name": name, "tracks": tracks, "faults": faults,
        "cues": rows[0]["metrics"]["cues"]
    });
    File::create_new(path)?.write_all(html(&data).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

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
