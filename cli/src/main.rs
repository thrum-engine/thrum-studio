//! `thrum-studio` unified CLI front door.

mod assets;
mod audio;
mod bridges;
mod complete;
mod doctor;
mod help;
mod setup;
mod status;
mod studio;
mod ui;
mod workspace;
#[cfg(test)]
mod tests;

use std::{env, process::ExitCode};

use serde_json::json;

use crate::{
    complete::{GAME_SDK_COMMANDS, TOP_LEVEL_COMMANDS},
    ui::{nearest_matches, Refusal, Ui, EXIT_OK},
    workspace::StudioWorkspace,
};

fn main() -> ExitCode {
    let raw: Vec<String> = env::args().skip(1).collect();

    // Fast-path (<5ms): dynamic shell completion callback (`thrum __complete <shell> <idx> ...`)
    if raw.first().map(String::as_str) == Some("__complete") {
        let ws = StudioWorkspace::discover();
        return ExitCode::from(complete::respond_dynamic(ws.as_ref(), &raw[1..]));
    }

    let ws = StudioWorkspace::discover();

    // If invoked OUTSIDE thrum-studio on a standalone game command, pass straight to engine `thrum` untouched!
    if ws.as_ref().map(|w| !w.cwd_in_studio).unwrap_or(true) {
        if let Some(first) = raw.first().map(String::as_str) {
            if GAME_SDK_COMMANDS.contains(&first) {
                let ui = Ui::detect(false, false, false);
                let code = match bridges::exec_engine_thrum(ws.as_ref(), first, &raw[1..]) {
                    Ok(c) => c,
                    Err(r) => r.emit(&ui),
                };
                return ExitCode::from(code);
            }
        }
    }

    let (global, args) = split_global_flags(&raw);
    let ui = Ui::detect(global.json, global.plain, global.no_input);

    if global.version {
        if ui.json {
            ui.print_json(&json!({
                "name": "thrum-studio",
                "version": env!("CARGO_PKG_VERSION"),
                "studio_root": ws.as_ref().map(|w| &w.root),
            }));
        } else {
            println!("thrum-studio {}", env!("CARGO_PKG_VERSION"));
        }
        return ExitCode::from(EXIT_OK);
    }

    // Zero arguments: inline scrollback-preserving Studio Overview in TTY, or root help when piped!
    let Some(cmd) = args.first().map(String::as_str) else {
        if global.help {
            help::print_root_help(&ui);
            return ExitCode::from(EXIT_OK);
        }
        if let Some(studio_ws) = &ws {
            if ui.json {
                let code = status::run_status(studio_ws, &ui).unwrap_or_else(|r| r.emit(&ui));
                return ExitCode::from(code);
            }
            if ui.stdout_color {
                return ExitCode::from(status::run_inline_overview(studio_ws, &ui));
            }
        }
        help::print_root_help(&ui);
        return ExitCode::from(EXIT_OK);
    };

    let rest = &args[1..];

    // `thrum help [<subcmd>]` or `thrum <subcmd> --help`
    if cmd == "help" {
        if let Some(topic) = rest.first().map(String::as_str) {
            if help::print_subcommand_help(&ui, topic) {
                return ExitCode::from(EXIT_OK);
            }
            if GAME_SDK_COMMANDS.contains(&topic) {
                let code = bridges::exec_engine_thrum(ws.as_ref(), "help", &[topic.to_owned()])
                    .unwrap_or_else(|r| r.emit(&ui));
                return ExitCode::from(code);
            }
        }
        help::print_root_help(&ui);
        return ExitCode::from(EXIT_OK);
    }

    // Forward Game SDK commands BEFORE intercepting `--help` or `--message-format` so `thrum run --help` uses engine's authoritative help!
    if GAME_SDK_COMMANDS.contains(&cmd) {
        // Special case: `thrum describe studio` returns studio CLI schema for agents; all other `thrum describe ...` goes to engine `thrum`!
        if cmd == "describe" && rest.first().map(String::as_str) == Some("studio") {
            return ExitCode::from(emit_studio_describe(&ui, ws.as_ref()));
        }
        // Re-pass original args after `cmd` so flags like `--help` or `--message-format` reach engine `thrum` intact
        let orig_after_cmd: Vec<String> = raw
            .iter()
            .skip_while(|a| a.as_str() != cmd)
            .skip(1)
            .cloned()
            .collect();
        let code = bridges::exec_engine_thrum(ws.as_ref(), cmd, &orig_after_cmd)
            .unwrap_or_else(|r| r.emit(&ui));
        return ExitCode::from(code);
    }

    // For bridged sub-CLIs (`world`, `craft`, `engine`, `ws`), if `--help` is passed with sub-arguments, let the upstream tool answer;
    // if top-level studio subcommand `--help` is requested, render our rich typographic help!
    if global.help && help::print_subcommand_help(&ui, cmd) {
        return ExitCode::from(EXIT_OK);
    }

    let result = match cmd {
        "studio" | "playground" => {
            require_studio(&ws).and_then(|w| studio::execute(w, &ui, rest.to_vec()))
        }
        "status" => require_studio(&ws).and_then(|w| status::run_status(w, &ui)),
        "doctor" => require_studio(&ws).and_then(|w| doctor::execute(w, &ui, rest)),
        "setup" => require_studio(&ws).and_then(|w| setup::execute(w, &ui, rest)),
        "audio" => require_studio(&ws).and_then(|w| audio::execute(w, &ui, rest)),
        "assets" | "asset" => require_studio(&ws).and_then(|w| assets::execute(w, &ui, rest)),
        "init" => require_studio(&ws).and_then(|w| complete::run_init(w, &ui, rest)),
        "completions" | "completion" => {
            require_studio(&ws).and_then(|w| complete::run_completions(w, &ui, rest))
        }
        "ws" => {
            let mut forwarded = rest.to_vec();
            if global.help {
                forwarded.push("--help".into());
            }
            require_studio(&ws).and_then(|w| bridges::exec_ws(w, &forwarded))
        }
        "engine" | "dev" => {
            let mut forwarded = rest.to_vec();
            if global.help && forwarded.is_empty() {
                forwarded.push("--help".into());
            }
            require_studio(&ws).and_then(|w| bridges::exec_engine_dev(w, &forwarded))
        }
        "world" | "grove" | "landscapes" => {
            let mut forwarded = rest.to_vec();
            if global.help {
                forwarded.push("--help".into());
            }
            require_studio(&ws).and_then(|w| bridges::exec_world(w, &forwarded))
        }
        "craft" | "character" | "building" => {
            let mut forwarded = Vec::new();
            if cmd == "building" && rest.is_empty() && !global.help {
                forwarded.push("building".into());
                forwarded.push("--help".into());
            } else if cmd == "character" && (rest.is_empty() || rest.first().map(String::as_str) == Some("studio")) {
                return ExitCode::from(
                    require_studio(&ws)
                        .and_then(|w| {
                            let tail = if rest.first().map(String::as_str) == Some("studio") {
                                rest[1..].to_vec()
                            } else {
                                rest.to_vec()
                            };
                            let mut s_args = vec!["character".to_owned()];
                            s_args.extend(tail);
                            studio::execute(w, &ui, s_args)
                        })
                        .unwrap_or_else(|r| r.emit(&ui)),
                );
            } else {
                forwarded.extend_from_slice(rest);
                if global.help {
                    forwarded.push("--help".into());
                }
            }
            require_studio(&ws).and_then(|w| bridges::exec_craft(w, &forwarded))
        }
        unknown => Err(unknown_command_refusal(unknown)),
    };

    let code = match result {
        Ok(c) => c,
        Err(refusal) => refusal.emit(&ui),
    };
    ExitCode::from(code)
}

#[derive(Default)]
struct GlobalFlags {
    help: bool,
    version: bool,
    json: bool,
    plain: bool,
    no_input: bool,
}

fn split_global_flags(raw: &[String]) -> (GlobalFlags, Vec<String>) {
    let mut g = GlobalFlags::default();
    let mut rest = Vec::with_capacity(raw.len());
    let mut it = raw.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => g.help = true,
            "-V" | "--version" => g.version = true,
            "--json" => g.json = true,
            "--message-format=json" => g.json = true,
            "--message-format=text" => g.json = false,
            "--message-format" => {
                if let Some(fmt) = it.next() {
                    g.json = fmt == "json";
                }
            }
            "--plain" | "--no-color" => g.plain = true,
            "--no-input" | "--non-interactive" => g.no_input = true,
            _ => rest.push(arg.clone()),
        }
    }
    (g, rest)
}

fn require_studio(ws: &Option<StudioWorkspace>) -> Result<&StudioWorkspace, Refusal> {
    ws.as_ref().ok_or_else(|| {
        Refusal::usage(
            "outside-thrum-studio",
            "this command requires a `thrum-studio` checkout",
        )
        .with_expected("run inside `thrum-studio` or set THRUM_STUDIO_ROOT")
    })
}

fn unknown_command_refusal(unknown: &str) -> Refusal {
    let all_names: Vec<&str> = TOP_LEVEL_COMMANDS.iter().map(|(k, _)| *k).collect();
    let near = nearest_matches(unknown, &all_names, 3);
    let mut r = Refusal::usage(
        "unknown-command",
        format!("unknown Thrum command `{unknown}`"),
    )
    .with_received(unknown);
    if !near.is_empty() {
        r = r.with_expected(format!("did you mean `{}`?", near.join("`, `")));
        for cand in near {
            r = r.with_try_next(format!("thrum {cand} --help"));
        }
    } else {
        r = r.with_try_next("thrum --help");
    }
    r
}

fn emit_studio_describe(ui: &Ui, ws: Option<&StudioWorkspace>) -> u8 {
    let commands: Vec<_> = TOP_LEVEL_COMMANDS
        .iter()
        .map(|(name, summary)| json!({ "name": name, "summary": summary }))
        .collect();
    let doc = json!({
        "schema_version": 1,
        "tool": "thrum-studio",
        "version": env!("CARGO_PKG_VERSION"),
        "studio_root": ws.map(|w| &w.root),
        "exit_codes": {
            "0": "success",
            "1": "runtime failure",
            "2": "invalid usage or arguments",
            "3": "policy refusal (sealed holdout or offline guard)",
        },
        "commands": commands,
    });
    ui.print_json(&doc);
    EXIT_OK
}
