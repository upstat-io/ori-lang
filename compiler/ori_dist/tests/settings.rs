//! What Cargo makes of the settings in the workspace's manifest.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Every test of the compiler waits for the front end. What a profile says about crates from elsewhere does not hold for
/// members of the workspace, and Cargo says nothing about that.
#[test]
fn the_front_end_is_built_optimized() {
    let units = build_plan("ori_driver");
    let of_the_front_end = |unit: &&Value| unit["pkg_id"].as_str().unwrap().contains("/frontend/");
    let front_end: Vec<&Value> = units.iter().filter(of_the_front_end).collect();
    assert!(front_end.len() > 40, "the front end has more crates than these {}", front_end.len());
    for unit in front_end {
        let (name, profile) = (&unit["target"]["name"], &unit["profile"]);
        assert_eq!(profile["opt_level"], "2", "{name} is not optimized");
        assert_eq!(profile["debuginfo"], 0, "{name} has debug information that nobody reads");
    }
}

/// Everything that Cargo would build for a package and its tests, and how.
fn build_plan(package: &str) -> Vec<Value> {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args([
        "build",
        "--locked",
        "--offline",
        "--tests",
        "--package",
        package,
        "--unit-graph",
        "-Zunstable-options",
    ]);
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let plan = cargo.current_dir(workspace).env("RUSTC_BOOTSTRAP", "1").output().unwrap();
    assert!(plan.status.success(), "{}", String::from_utf8_lossy(&plan.stderr));
    let mut plan: Value = serde_json::from_slice(&plan.stdout).unwrap();
    std::mem::take(plan["units"].as_array_mut().unwrap())
}
