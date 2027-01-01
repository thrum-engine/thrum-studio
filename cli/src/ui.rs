//! Stream-hygienic 2026 terminal presentation, motion, OSC-8 links, and structured refusals.
//!
//! Rules enforced everywhere:
//! - Primary output and `--json` documents go strictly to `stdout`.
//! - Spinners, step trees, warnings, GPU lease badges, and refusals go strictly to `stderr`.
//! - Colours, OSC-8 links, and animations auto-disable when `!is_terminal`, `NO_COLOR` is set,
//!   `TERM=dumb`, `CI` or `AGENT_ROLE` is set, or `--json` / `--plain` is passed.

use std::{
    env,
    io::{self, IsTerminal, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::json;

/// Exit codes following POSIX / clig.dev conventions.
pub const EXIT_OK: u8 = 0;
pub const EXIT_RUNTIME: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_REFUSED: u8 = 3;

#[derive(Debug, Clone, Copy)]
pub struct Ui {
    pub json: bool,
    pub stdout_color: bool,
    pub stderr_color: bool,
    pub animate: bool,
    pub interactive: bool,
    pub hyperlinks: bool,
    pub terminal_width: usize,
}

impl Ui {
    pub fn detect(json: bool, plain: bool, no_input: bool) -> Self {
        let no_color = env::var_os("NO_COLOR").is_some();
        let dumb = env::var("TERM").map(|t| t == "dumb").unwrap_or(false);
        let ci = env::var_os("CI").is_some();
        let agent = env::var_os("AGENT_ROLE").is_some();

        let out_tty = io::stdout().is_terminal();
        let err_tty = io::stderr().is_terminal();
        let in_tty = io::stdin().is_terminal();

        let allow_decor = !json && !plain && !no_color && !dumb && !agent;
        let stdout_color = allow_decor && out_tty;
        let stderr_color = allow_decor && err_tty;
        let animate = stderr_color && !ci;
        let interactive = in_tty && err_tty && !json && !no_input && !ci && !agent && !dumb;
        let hyperlinks = allow_decor && (out_tty || err_tty);
        let terminal_width = detect_terminal_width();

        Self {
            json,
            stdout_color,
            stderr_color,
            animate,
            interactive,
            hyperlinks,
            terminal_width,
        }
    }

    #[allow(dead_code)]
    pub fn rule(&self) -> String {
        let w = self.terminal_width.saturating_sub(4).clamp(36, 88);
        self.dim(&"─".repeat(w))
    }

    pub fn style(&self, err_stream: bool, code: &str, text: &str) -> String {
        let on = if err_stream {
            self.stderr_color
        } else {
            self.stdout_color
        };
        if on {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.style(false, "1", text)
    }
    pub fn bold_err(&self, text: &str) -> String {
        self.style(true, "1", text)
    }
    pub fn dim(&self, text: &str) -> String {
        self.style(false, "38;5;245", text)
    }
    pub fn dim_err(&self, text: &str) -> String {
        self.style(true, "38;5;245", text)
    }
    pub fn accent(&self, text: &str) -> String {
        self.style(false, "1;38;5;44", text)
    }
    pub fn accent_err(&self, text: &str) -> String {
        self.style(true, "1;38;5;44", text)
    }
    pub fn cyan(&self, text: &str) -> String {
        self.style(false, "38;5;44", text)
    }
    pub fn green(&self, text: &str) -> String {
        self.style(false, "38;5;42", text)
    }
    pub fn green_err(&self, text: &str) -> String {
        self.style(true, "38;5;42", text)
    }
    pub fn amber(&self, text: &str) -> String {
        self.style(false, "38;5;214", text)
    }
    pub fn amber_err(&self, text: &str) -> String {
        self.style(true, "38;5;214", text)
    }
    pub fn red(&self, text: &str) -> String {
        self.style(false, "1;38;5;203", text)
    }
    pub fn red_err(&self, text: &str) -> String {
        self.style(true, "1;38;5;203", text)
    }

    /// Standard OSC-8 clickable terminal hyperlink (supported in Ghostty, Kitty, iTerm2, WezTerm, VS Code).
    pub fn link(&self, err_stream: bool, url: &str, label: &str) -> String {
        let on = self.hyperlinks
            && if err_stream {
                io::stderr().is_terminal()
            } else {
                io::stdout().is_terminal()
            };
        if on {
            format!("\x1b]8;;{url}\x1b\\{label}\x1b]8;;\x1b\\")
        } else {
            label.to_owned()
        }
    }

    pub fn url(&self, err_stream: bool, url: &str) -> String {
        let styled = self.style(err_stream, "4;38;5;44", url);
        self.link(err_stream, url, &styled)
    }

    pub fn file_link(&self, err_stream: bool, abs_path: &str, label: &str) -> String {
        let uri = format!("file://{abs_path}");
        let styled = self.style(err_stream, "38;5;117", label);
        self.link(err_stream, &uri, &styled)
    }

    pub fn print_json<T: Serialize>(&self, value: &T) {
        if let Ok(out) = serde_json::to_string_pretty(value) {
            println!("{out}");
        }
    }
}

fn detect_terminal_width() -> usize {
    if let Ok(cols) = env::var("COLUMNS") {
        if let Ok(n) = cols.parse::<usize>() {
            if n >= 40 {
                return n;
            }
        }
    }
    #[cfg(unix)]
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col >= 40 {
            return ws.ws_col as usize;
        }
        if libc::ioctl(libc::STDERR_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col >= 40 {
            return ws.ws_col as usize;
        }
    }
    96
}

/// Non-blocking 60ms braille spinner written exclusively to `stderr`.
pub struct Spinner {
    ui: Ui,
    label: String,
    started: Instant,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    pub fn start(ui: Ui, label: impl Into<String>) -> Self {
        let label = label.into();
        let started = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = if ui.animate {
            let stop_flag = Arc::clone(&stop);
            let text = label.clone();
            Some(thread::spawn(move || {
                const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
                let mut idx = 0usize;
                while !stop_flag.load(Ordering::Relaxed) {
                    let elapsed = format_duration(started.elapsed());
                    let frame = ui.accent_err(FRAMES[idx % FRAMES.len()]);
                    let timer = ui.dim_err(&elapsed);
                    let mut err = io::stderr().lock();
                    let _ = write!(err, "\r\x1b[2K  {frame} {text}  {timer}");
                    let _ = err.flush();
                    idx += 1;
                    thread::sleep(Duration::from_millis(65));
                }
            }))
        } else {
            None
        };
        Self {
            ui,
            label,
            started,
            stop,
            handle,
        }
    }

    fn stop_thread(&mut self) -> Duration {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
            let mut err = io::stderr().lock();
            let _ = write!(err, "\r\x1b[2K");
            let _ = err.flush();
        }
        self.started.elapsed()
    }

    pub fn finish_ok(mut self, summary: impl AsRef<str>) {
        let elapsed = self.stop_thread();
        if self.ui.json {
            return;
        }
        let icon = self.ui.green_err("✓");
        let dur = self.ui.dim_err(&format_duration(elapsed));
        eprintln!("  {icon} {}  {dur}", summary.as_ref());
    }

    pub fn finish_warn(mut self, summary: impl AsRef<str>) {
        let elapsed = self.stop_thread();
        if self.ui.json {
            return;
        }
        let icon = self.ui.amber_err("⚠");
        let dur = self.ui.dim_err(&format_duration(elapsed));
        eprintln!("  {icon} {}  {dur}", summary.as_ref());
    }

    pub fn finish_err(mut self, summary: impl AsRef<str>) {
        let elapsed = self.stop_thread();
        if self.ui.json {
            return;
        }
        let icon = self.ui.red_err("✖");
        let dur = self.ui.dim_err(&format_duration(elapsed));
        eprintln!("  {icon} {}  {dur}", summary.as_ref());
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        if self.handle.is_some() {
            let _ = self.stop_thread();
            let _ = self.label.len();
        }
    }
}

pub fn format_duration(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

/// Rust/Elm-inspired diagnostic refusal with machine-readable code and next-step commands.
#[derive(Debug, Clone, Serialize)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub try_next: Vec<String>,
    #[serde(skip)]
    pub exit_code: u8,
}

impl Refusal {
    pub fn usage(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            received: None,
            expected: None,
            try_next: Vec::new(),
            exit_code: EXIT_USAGE,
        }
    }

    pub fn policy(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            received: None,
            expected: None,
            try_next: Vec::new(),
            exit_code: EXIT_REFUSED,
        }
    }

    pub fn runtime(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            received: None,
            expected: None,
            try_next: Vec::new(),
            exit_code: EXIT_RUNTIME,
        }
    }

    pub fn with_received(mut self, val: impl Into<String>) -> Self {
        self.received = Some(val.into());
        self
    }

    pub fn with_expected(mut self, val: impl Into<String>) -> Self {
        self.expected = Some(val.into());
        self
    }

    pub fn with_try_next(mut self, cmd: impl Into<String>) -> Self {
        self.try_next.push(cmd.into());
        self
    }

    pub fn emit(&self, ui: &Ui) -> u8 {
        if ui.json {
            let doc = json!({
                "ok": false,
                "exit_code": self.exit_code,
                "error": self,
            });
            ui.print_json(&doc);
            return self.exit_code;
        }

        let head = ui.red_err(&format!("✖ Refused [{}]:", self.code));
        eprintln!("\n  {head} {}", ui.bold_err(&self.message));
        if self.received.is_some() || self.expected.is_some() {
            eprintln!();
        }
        if let Some(rec) = &self.received {
            eprintln!("    {}  {rec}", ui.dim_err("Received:"));
        }
        if let Some(exp) = &self.expected {
            eprintln!("    {}  {exp}", ui.dim_err("Expected:"));
        }
        if !self.try_next.is_empty() {
            eprintln!("\n    {}", ui.dim_err("Try next:"));
            for cmd in &self.try_next {
                eprintln!("      {} {}", ui.dim_err("$"), ui.accent_err(cmd));
            }
        }
        eprintln!();
        self.exit_code
    }
}

/// Rank nearest candidate names for typo forgiveness ("Did you mean ...?").
pub fn nearest_matches<'a>(query: &str, candidates: &[&'a str], limit: usize) -> Vec<&'a str> {
    let q = query.to_ascii_lowercase();
    let mut scored: Vec<(usize, &'a str)> = candidates
        .iter()
        .copied()
        .filter_map(|cand| {
            let c = cand.to_ascii_lowercase();
            if c.starts_with(&q) || q.starts_with(&c) {
                return Some((1, cand));
            }
            if c.contains(&q) {
                return Some((2, cand));
            }
            let dist = levenshtein(&q, &c);
            let threshold = (q.len().max(c.len()) / 2).max(2);
            if dist <= threshold {
                Some((2 + dist, cand))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, c)| c).collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_bytes: Vec<char> = a.chars().collect();
    let b_bytes: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_bytes.len()).collect();
    let mut curr = vec![0usize; b_bytes.len() + 1];
    for (i, &ca) in a_bytes.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_bytes.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_bytes.len()]
}
