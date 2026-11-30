#![cfg(test)]

mod fixtures;

use std::path::Path;
use std::process::Command;

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cluster-plugin"))
}

#[test]
fn validates_local_package_through_actual_binary() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legal-review");
    let output = command().arg("validate").arg(root).output().unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("cluster/legal-review")
    );
}

#[test]
fn schema_generation_and_staleness_detection_use_the_same_contract() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("plugin.schema.json");
    assert!(
        command()
            .args(["schema", "--write"])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for json in fixtures::MANIFESTS {
        let value = serde_json::from_str(json).unwrap();
        assert!(validator.is_valid(&value));
    }
    let mut value: serde_json::Value = serde_json::from_str(fixtures::DIRECT_MCP).unwrap();
    value["components"][0]["headers"] = serde_json::json!({"Authorization":"fixture-secret"});
    assert!(!validator.is_valid(&value));
    assert!(
        command()
            .args(["schema", "--check"])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(&path, "{}\n").unwrap();
    assert!(
        !command()
            .args(["schema", "--check"])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{}\n");
}

#[test]
fn invalid_invocations_and_packages_return_failure() {
    assert!(!command().output().unwrap().status.success());
    assert!(
        !command()
            .args(["validate", "/nonexistent-cluster-plugin-fixture"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !command()
            .args(["schema", "--unknown", "unused"])
            .output()
            .unwrap()
            .status
            .success()
    );
}
