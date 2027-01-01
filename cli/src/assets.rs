//! Verified Asset Catalogue explorer (`thrum assets [list|search|info]`).

use serde_json::json;

use crate::{
    ui::{nearest_matches, Refusal, Ui, EXIT_OK},
    workspace::{AssetEntry, StudioWorkspace},
};

pub fn execute(ws: &StudioWorkspace, ui: &Ui, args: &[String]) -> Result<u8, Refusal> {
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" | "ls" => run_list(ws, ui, &args[args.len().min(1)..], None),
        "search" | "find" => {
            let query = args.get(1..).unwrap_or(&[]).join(" ");
            if query.trim().is_empty() {
                return Err(Refusal::usage(
                    "missing-query",
                    "`thrum assets search` requires search terms",
                )
                .with_try_next("thrum assets search cedar")
                .with_try_next("thrum assets list"));
            }
            run_list(ws, ui, &[], Some(&query))
        }
        "info" | "show" | "inspect" => {
            let Some(id) = args.get(1) else {
                return Err(Refusal::usage(
                    "missing-asset-id",
                    format!("`thrum assets {sub}` requires a kit ID"),
                )
                .with_try_next("thrum assets info rock")
                .with_try_next("thrum assets list"));
            };
            run_info(ws, ui, id)
        }
        other if !other.starts_with('-') => {
            // Allow `thrum assets <id>` as a convenient shorthand if `<id>` matches a kit!
            let all = ws.list_assets();
            if all.iter().any(|a| a.id == other) {
                return run_info(ws, ui, other);
            }
            Err(Refusal::usage(
                "unknown-assets-subcommand",
                format!("unknown `thrum assets` subcommand or kit `{other}`"),
            )
            .with_received(other)
            .with_expected("list, search <query>, info <kit-id>")
            .with_try_next("thrum assets list"))
        }
        _ => run_list(ws, ui, args, None),
    }
}

fn run_list(
    ws: &StudioWorkspace,
    ui: &Ui,
    flags: &[String],
    query: Option<&str>,
) -> Result<u8, Refusal> {
    let mut kind_filter: Option<String> = None;
    let mut biome_filter: Option<String> = None;
    let mut it = flags.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--kind" | "-k" => {
                kind_filter = it.next().cloned();
            }
            "--biome" | "-b" => {
                biome_filter = it.next().cloned();
            }
            other => {
                return Err(Refusal::usage(
                    "unknown-flag",
                    format!("unknown option `{other}` for `thrum assets list`"),
                )
                .with_expected("--kind <kind>, --biome <biome>")
                .with_try_next("thrum assets list --kind prop"));
            }
        }
    }

    let q_lower = query.map(|q| q.to_ascii_lowercase());
    let items: Vec<AssetEntry> = ws
        .list_assets()
        .into_iter()
        .filter(|a| {
            if let Some(k) = &kind_filter {
                if !a.kind.eq_ignore_ascii_case(k) {
                    return false;
                }
            }
            if let Some(b) = &biome_filter {
                if !a.biome.eq_ignore_ascii_case(b) {
                    return false;
                }
            }
            if let Some(q) = &q_lower {
                let hay = format!("{} {} {} {}", a.id, a.label, a.kind, a.biome).to_ascii_lowercase();
                if !q.split_whitespace().all(|term| hay.contains(term)) {
                    return false;
                }
            }
            true
        })
        .collect();

    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "count": items.len(),
            "assets": items,
        }));
        return Ok(EXIT_OK);
    }

    println!(
        "\n  {}  {}",
        ui.bold("THRUM VERIFIED ASSET CATALOGUE"),
        ui.dim(&format!("({} matching kits)", items.len()))
    );
    if items.is_empty() {
        println!("    {}\n", ui.dim("No kits matched your filter."));
        return Ok(EXIT_OK);
    }

    println!(
        "\n    {:<20} {:<10} {:<15} {:<26} {}",
        ui.dim("ID"),
        ui.dim("KIND"),
        ui.dim("BIOME"),
        ui.dim("LABEL"),
        ui.dim("PREVIEW")
    );
    for a in &items {
        let preview_cell = if a.preview.is_empty() {
            ui.dim("—")
        } else {
            let abs = ws.root.join("assets").join(&a.preview);
            ui.file_link(false, &abs.display().to_string(), "preview.png")
        };
        println!(
            "    {:<20} {:<10} {:<15} {:<26} {}",
            ui.cyan(&a.id),
            a.kind,
            ui.dim(&a.biome),
            a.label,
            preview_cell
        );
    }
    println!(
        "\n  {}\n",
        ui.dim("Inspect a kit with `thrum assets info <id>` or open its 3D model with `thrum view assets/<entry>`.")
    );
    Ok(EXIT_OK)
}

fn run_info(ws: &StudioWorkspace, ui: &Ui, id: &str) -> Result<u8, Refusal> {
    let all = ws.list_assets();
    let Some(item) = all.iter().find(|a| a.id == id) else {
        let ids: Vec<&str> = all.iter().map(|a| a.id.as_str()).collect();
        let near = nearest_matches(id, &ids, 4);
        let mut err = Refusal::usage(
            "unknown-asset",
            format!("no verified kit named `{id}` in assets/index.json"),
        )
        .with_received(id);
        if !near.is_empty() {
            err = err
                .with_expected(format!("did you mean: {}?", near.join(", ")))
                .with_try_next(format!("thrum assets info {}", near[0]));
        }
        return Err(err.with_try_next("thrum assets list"));
    };

    let entry_abs = ws.root.join("assets").join(&item.entry);
    let preview_abs = ws.root.join("assets").join(&item.preview);

    if ui.json {
        ui.print_json(&json!({
            "ok": true,
            "asset": item,
            "entry_abs": entry_abs,
            "preview_abs": preview_abs,
        }));
        return Ok(EXIT_OK);
    }

    println!(
        "\n  {} {}  {}",
        ui.accent("◆"),
        ui.bold(&item.id),
        ui.dim(&format!("({})", item.label))
    );
    println!("    {:<14} {}", ui.dim("Kind:"), item.kind);
    println!("    {:<14} {}", ui.dim("Biome:"), item.biome);
    println!("    {:<14} {} ({})", ui.dim("Version:"), item.version, item.license);
    println!("    {:<14} {}", ui.dim("Fingerprint:"), ui.dim(&item.fingerprint));
    if !item.entry.is_empty() {
        println!(
            "    {:<14} {}",
            ui.dim("3D Entry:"),
            ui.file_link(false, &entry_abs.display().to_string(), &format!("assets/{}", item.entry))
        );
    }
    if !item.preview.is_empty() {
        println!(
            "    {:<14} {}",
            ui.dim("6-View Sheet:"),
            ui.file_link(false, &preview_abs.display().to_string(), &format!("assets/{}", item.preview))
        );
    }
    if !item.entry.is_empty() {
        println!(
            "\n    {}  {} {}",
            ui.dim("View in 3D:"),
            ui.dim("$"),
            ui.accent(&format!("thrum view assets/{} --window", item.entry))
        );
    }
    println!();
    Ok(EXIT_OK)
}
