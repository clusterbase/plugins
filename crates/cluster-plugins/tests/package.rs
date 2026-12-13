#![cfg(test)]

use cluster_plugins::Package;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn resolves_complete_skill_bundles_in_deterministic_order() {
    let root = fixture("legal-review");
    let package = Package::open(&root).unwrap();
    assert_eq!(package.skills.len(), 1);
    assert_eq!(
        package.skills[0].files,
        [
            "skills/review/SKILL.md",
            "skills/review/references/checklist.md",
            "skills/review/templates/review.md",
        ]
        .map(PathBuf::from)
    );
    let reference =
        std::fs::read_to_string(package.root.join(&package.skills[0].files[1])).unwrap();
    assert!(reference.contains("supplied document"));
    assert_eq!(package.manifest.id.as_str(), "cluster/legal-review");
    assert!(Package::open(fixture("notion")).is_ok());
    assert!(Package::open(fixture("direct-mcp")).is_ok());
}

#[test]
fn missing_or_empty_skill_entrypoint_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    copy_tree(&fixture("legal-review"), temp.path());
    let entrypoint = temp.path().join("skills/review/SKILL.md");
    std::fs::write(&entrypoint, "").unwrap();
    assert!(Package::open(temp.path()).is_err());
    std::fs::remove_file(entrypoint).unwrap();
    assert!(Package::open(temp.path()).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_in_manifest_skill_ancestors_and_supporting_files() {
    use std::os::unix::fs::symlink;
    for path in [
        ".cluster-plugin/plugin.json",
        "skills/review/references/checklist.md",
        "skills",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        copy_tree(&fixture("legal-review"), temp.path());
        let target = temp.path().join(path);
        let original = outside.path().join("original");
        std::fs::rename(&target, &original).unwrap();
        symlink(&original, target).unwrap();
        assert!(
            Package::open(temp.path()).is_err(),
            "accepted symlink: {path}"
        );
    }
}

#[test]
fn resource_size_is_bounded_without_loading_whole_files() {
    let temp = tempfile::tempdir().unwrap();
    copy_tree(&fixture("legal-review"), temp.path());
    let file = std::fs::File::create(temp.path().join("skills/review/large.bin")).unwrap();
    file.set_len(17 * 1024 * 1024).unwrap();
    assert!(Package::open(temp.path()).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_nonportable_files_and_case_collisions() {
    for file in [
        "references/a?.md",
        "references/con.txt",
        "references/CHECKLIST.md",
    ] {
        let temp = tempfile::tempdir().unwrap();
        copy_tree(&fixture("legal-review"), temp.path());
        let target = temp.path().join("skills/review").join(file);
        // A case-insensitive volume cannot represent both directory entries.
        if target.try_exists().unwrap() {
            assert_eq!(file, "references/CHECKLIST.md");
            continue;
        }
        std::fs::write(target, "fixture").unwrap();
        assert!(Package::open(temp.path()).is_err(), "accepted {file}");
    }
}

#[test]
fn catalog_icons_must_be_valid_bounded_local_pngs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/deep-research");
    let temp = tempfile::tempdir().unwrap();
    copy_tree(&root, temp.path());
    let package = Package::open(temp.path()).unwrap();
    let icon = temp.path().join(package.manifest.icon.unwrap());
    std::fs::write(&icon, b"not an image").unwrap();
    assert!(Package::open(temp.path()).is_err());
    std::fs::remove_file(&icon).unwrap();
    assert!(Package::open(temp.path()).is_err());
}

#[test]
fn icon_resource_keys_match_each_path_component_exactly() {
    let temp = tempfile::tempdir().unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/deep-research"),
        temp.path(),
    );
    let manifest = temp.path().join(".cluster-plugin/plugin.json");
    let json = std::fs::read_to_string(&manifest).unwrap();
    for incorrect in ["Assets/telescope.png", "assets/TELESCOPE.png"] {
        std::fs::write(&manifest, json.replace("assets/telescope.png", incorrect)).unwrap();
        assert!(Package::open(temp.path()).is_err(), "accepted {incorrect}");
    }
}

#[test]
fn declared_command_requires_a_real_nonempty_instruction_file() {
    let temp = tempfile::tempdir().unwrap();
    copy_tree(&fixture("legal-review"), temp.path());
    let manifest = temp.path().join(".cluster-plugin/plugin.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    json["commands"] = serde_json::json!(["deploy"]);
    std::fs::write(manifest, serde_json::to_vec(&json).unwrap()).unwrap();
    let commands = temp.path().join("commands");
    std::fs::create_dir(&commands).unwrap();
    assert!(Package::open(temp.path()).is_err());
    std::fs::write(commands.join("deploy.md"), "  ").unwrap();
    assert!(Package::open(temp.path()).is_err());
    std::fs::write(commands.join("deploy.md"), "Deploy a preview.").unwrap();
    Package::open(temp.path()).unwrap();
}

#[test]
fn skill_artwork_is_validated_relative_to_its_own_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/documents"),
        root,
    );
    let manifest = root.join(".cluster-plugin/plugin.json");
    let original = std::fs::read_to_string(&manifest).unwrap();
    Package::open(root).unwrap();
    for (from, to) in [
        ("assets/icon.png", "../assets/logo.png"),
        ("#DE383F", "url(x)"),
    ] {
        std::fs::write(&manifest, original.replace(from, to)).unwrap();
        assert!(Package::open(root).is_err());
    }
    std::fs::write(&manifest, original).unwrap();
    std::fs::write(root.join("skills/pdf/assets/icon.png"), b"wrong").unwrap();
    assert!(Package::open(root).is_err());
}
