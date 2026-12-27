//! Tauri build, with an app ACL: every command of `generate_handler!` in `src/lib.rs` gets
//! `allow-<command>` permissions, and each window may call only what its capability lists
//! (`capabilities/*.json`). The overlay's capability takes the `overlay-commands` set of
//! `permissions/overlay.toml`; the build fails when a command is missing from it, so a new
//! command can never be forgotten there (the launcher and the mini HUD list theirs).

use std::collections::BTreeSet;

fn handler_commands(lib: &str) -> Vec<String> {
    let start = lib
        .find("generate_handler![")
        .expect("src/lib.rs has no generate_handler!");
    let body = &lib[start + "generate_handler![".len()..];
    let end = body.find(']').expect("generate_handler! is not closed");
    let code: String = body[..end]
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    code.split(',')
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .map(|c| c.rsplit("::").next().unwrap_or(c).to_string())
        .collect()
}

/// What the log says about this build besides the version: the CI run and commit
/// (`run 412 abc1234`) or, on a developer machine, `git describe`. Every test build has the
/// same version, so this is what tells two of them apart in a log.
fn build_id() -> String {
    let short = |sha: &str| sha.chars().take(7).collect::<String>();
    if let (Ok(run), Ok(sha)) = (
        std::env::var("GITHUB_RUN_NUMBER"),
        std::env::var("GITHUB_SHA"),
    ) {
        return format!("run {run} {}", short(&sha));
    }
    std::process::Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_RUN_NUMBER");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    println!("cargo:rustc-env=EXILED_BUILD={}", build_id());
    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-changed=permissions/overlay.toml");
    let lib = std::fs::read_to_string("src/lib.rs").expect("read src/lib.rs");
    let commands = handler_commands(&lib);
    let overlay =
        std::fs::read_to_string("permissions/overlay.toml").expect("read permissions/overlay.toml");
    let listed: BTreeSet<&str> = overlay
        .split('"')
        .filter(|s| s.starts_with("allow-"))
        .collect();
    let missing: Vec<String> = commands
        .iter()
        .map(|c| format!("allow-{}", c.replace('_', "-")))
        .filter(|p| !listed.contains(p.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "permissions/overlay.toml lacks {missing:?}: add each new command to the overlay set"
    );
    let commands: &'static [&'static str] = Box::leak(
        commands
            .into_iter()
            .map(|c| &*Box::leak(c.into_boxed_str()))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri build");
}
