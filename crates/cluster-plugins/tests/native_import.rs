#![cfg(test)]

use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

#[test]
fn native_import_preserves_connector_and_pinned_skill_bytes() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    fs::create_dir_all(source.path().join("plugins/drive/.cluster-plugin")).unwrap();
    fs::create_dir_all(source.path().join("plugins/drive/skills/research")).unwrap();
    fs::write(
        source
            .path()
            .join("plugins/drive/.cluster-plugin/plugin.json"),
        r#"{
      "schema_version":1,"id":"cluster/drive","version":"1","display_name":"Drive",
      "description":"Research Drive","components":[
        {"kind":"skill","id":"research","path":"skills/research","description":"Research"},
        {"kind":"managed_connector","id":"drive","service_id":"google-drive"}]}
    "#,
    )
    .unwrap();
    let skill = source.path().join("plugins/drive/skills/research/SKILL.md");
    fs::write(&skill, "Pinned instructions").unwrap();
    git(source.path(), &["init", "-q"]);
    git(source.path(), &["add", "plugins"]);
    git(
        source.path(),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let commit = git(source.path(), &["rev-parse", "HEAD"]);
    fs::write(skill, "Uncommitted mutation").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cluster-plugin"))
        .args([
            "import-native",
            source.path().to_str().unwrap(),
            &commit,
            "plugins/drive",
            store.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let root = Path::new(result["root"].as_str().unwrap());
    let revision =
        cluster_plugins::Revision::open(root, root.file_name().unwrap().to_str().unwrap()).unwrap();
    assert_eq!(
        revision.resource("skills/research/SKILL.md").unwrap(),
        b"Pinned instructions"
    );
    assert_eq!(revision.manifest().components.len(), 2);
    assert_eq!(revision.provenance().source.commit, commit);
    assert_oversized_manifest_rejected(source.path(), store.path());
    assert_native_collision_rejected(source.path(), store.path());
}

fn assert_oversized_manifest_rejected(source: &Path, store: &Path) {
    let path = source.join("plugins/drive/.cluster-plugin/plugin.json");
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{original}{}", " ".repeat(262_144))).unwrap();
    git(source, &["add", "plugins"]);
    git(
        source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "oversized manifest",
        ],
    );
    let commit = git(source, &["rev-parse", "HEAD"]);
    assert!(
        cluster_plugins::acquisition::import_native(
            source.to_str().unwrap(),
            &commit,
            "plugins/drive",
            store
        )
        .is_err(),
        "source manifest must respect the 256 KiB bound"
    );
    fs::write(path, original).unwrap();
}

fn assert_native_collision_rejected(source: &Path, store: &Path) {
    let alias = source.join("plugins/drive/.CLUSTER-PLUGIN");
    fs::create_dir_all(&alias).unwrap();
    fs::write(alias.join("provenance.json"), "{}").unwrap();
    git(source, &["add", "plugins"]);
    git(
        source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "collision",
        ],
    );
    let commit = git(source, &["rev-parse", "HEAD"]);
    assert!(
        cluster_plugins::acquisition::import_native(
            source.to_str().unwrap(),
            &commit,
            "plugins/drive",
            store
        )
        .is_err(),
        "reserved metadata aliases must be rejected"
    );
}
