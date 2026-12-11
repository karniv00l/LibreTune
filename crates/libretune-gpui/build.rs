//! Stamps the build id the status bar and About show: the commit's date and
//! short hash (`2026.12.11+g0042ec2`), as the Tauri app does, but from the
//! commit rather than the clock, so a commit always gets the same id.
//! Outside a git checkout it is "unknown".

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn main() {
    // Rebuild the id when HEAD moves (worktrees keep HEAD apart from refs).
    for path in ["HEAD", "refs/heads"] {
        if let Some(p) = git(&["rev-parse", "--git-path", path]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    let build_id = match (
        git(&["log", "-1", "--format=%cd", "--date=format:%Y.%m.%d"]),
        git(&["rev-parse", "--short", "HEAD"]),
    ) {
        (Some(date), Some(sha)) => format!("{date}+g{sha}"),
        _ => "unknown".to_string(),
    };
    println!("cargo:rustc-env=LIBRETUNE_BUILD_ID={build_id}");
}
