//! Generator of the guide's passive tree data (dev and release only; never run by the app).
//!
//! ```sh
//! curl -sSLo data.json https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/<commit>/data.json
//! cargo run -p guide --bin gen-passive-tree -- --input data.json --game-version 0.5.5 \
//!     --commit <commit> --out-dir data/passive-tree            # writes the file + manifest
//! cargo run -p guide --bin gen-passive-tree -- --input data.json --check \
//!     --manifest data/passive-tree/manifest.json --out-dir out  # release: regenerate + verify
//! ```
//!
//! The generated file is not committed (only `manifest.json` is); the release workflow
//! publishes it to the CDN. See `data/passive-tree/README.md`.

use std::path::PathBuf;
use std::process::ExitCode;

use guide::tree::{self, Manifest, ManifestSource, SCHEMA_VERSION};

const REPOSITORY: &str = "https://github.com/grindinggear/poe2-skilltree-export";
const USAGE: &str = "usage: gen-passive-tree --input <GGG data.json> --out-dir <dir> \
(--game-version <x.y.z> --commit <sha> | --check --manifest <manifest.json>)";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Default)]
struct Options {
    input: Option<PathBuf>,
    out_dir: Option<PathBuf>,
    game_version: Option<String>,
    commit: Option<String>,
    manifest: Option<PathBuf>,
    check: bool,
}

fn parse(args: Vec<String>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut it = args.into_iter();
    while let Some(flag) = it.next() {
        let mut value = || {
            it.next()
                .ok_or_else(|| format!("{flag} needs a value\n{USAGE}"))
        };
        match flag.as_str() {
            "--input" => options.input = Some(PathBuf::from(value()?)),
            "--out-dir" => options.out_dir = Some(PathBuf::from(value()?)),
            "--game-version" => options.game_version = Some(value()?),
            "--commit" => options.commit = Some(value()?),
            "--manifest" => options.manifest = Some(PathBuf::from(value()?)),
            "--check" => options.check = true,
            other => return Err(format!("unknown flag {other}\n{USAGE}")),
        }
    }
    Ok(options)
}

fn run(args: Vec<String>) -> Result<String, String> {
    let options = parse(args)?;
    let input = options.input.ok_or(USAGE)?;
    let out_dir = options.out_dir.ok_or(USAGE)?;
    let raw = std::fs::read(&input).map_err(|e| format!("reading {}: {e}", input.display()))?;
    let source_sha = tree::sha256_hex(&raw);

    let pinned = match (&options.manifest, options.check) {
        (Some(path), _) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("reading {}: {e}", path.display()))?;
            Some(Manifest::from_json(&text).map_err(|e| e.to_string())?)
        }
        (None, true) => return Err(format!("--check needs --manifest\n{USAGE}")),
        (None, false) => None,
    };
    let (game_version, commit) = match &pinned {
        Some(m) => (m.game_version.clone(), m.source.commit.clone()),
        None => (
            options.game_version.ok_or(USAGE)?,
            options.commit.ok_or(USAGE)?,
        ),
    };
    if let Some(m) = &pinned
        && !m.source.sha256.eq_ignore_ascii_case(&source_sha)
    {
        return Err(format!(
            "{} is not the pinned export (sha256 {source_sha}, manifest says {})",
            input.display(),
            m.source.sha256
        ));
    }

    let export: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|e| format!("{}: {e}", input.display()))?;
    let source = format!("{REPOSITORY} @ {commit}");
    let data = tree::from_ggg_export(&export, &game_version, &source).map_err(|e| e.to_string())?;
    let bytes = data.to_bytes().map_err(|e| e.to_string())?;
    let sha256 = tree::sha256_hex(&bytes);
    let manifest = Manifest {
        schema: SCHEMA_VERSION,
        game_version: game_version.clone(),
        source: ManifestSource {
            repository: REPOSITORY.to_string(),
            commit: commit.clone(),
            path: "data.json".to_string(),
            sha256: source_sha,
        },
        file: format!("passive-tree-{game_version}-{}.json", &sha256[..12]),
        sha256,
        size: bytes.len() as u64,
    };
    if let Some(m) = &pinned
        && *m != manifest
    {
        return Err(format!(
            "generated file does not match the manifest (sha256 {}, manifest says {}); \
             regenerate the manifest and commit it",
            manifest.sha256, m.sha256
        ));
    }

    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let file = out_dir.join(&manifest.file);
    std::fs::write(&file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    if !options.check {
        let path = out_dir.join("manifest.json");
        let mut text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(format!(
        "{} ({} nodes, {} bytes, sha256 {})",
        file.display(),
        data.nodes.len(),
        manifest.size,
        manifest.sha256
    ))
}
