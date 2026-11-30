#![cfg(test)]

use cluster_plugins::Package;
use cluster_plugins::acquisition::{ImportRequest, import_claude};
use serde_json::json;
use std::path::Path;
use std::process::Command;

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
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn write(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn commit(root: &Path) -> String {
    git(root, &["add", "."]);
    commit_staged(root)
}

fn commit_staged(root: &Path) -> String {
    git(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.test",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    git(root, &["rev-parse", "HEAD"])
}

fn lawve(root: &Path) {
    git(root, &["init", "-q"]);
    write(
        root,
        ".claude-plugin/marketplace.json",
        &json!({
            "name":"legal", "owner":{"name":"Example"}, "plugins":[{
                "name":"review", "source":"./", "strict":false,
                "description":"Review supplied documents", "version":"2026.01.30",
                "author":{"name":"Example", "url":"https://example.com"}, "license":"MIT",
                "skills":["./skills/review"]
            }]
        })
        .to_string(),
    );
    write(
        root,
        "skills/review/SKILL.md",
        "---\nname: review\ndescription: Review documents.\n---\nRead references/checklist.md.\n",
    );
    write(
        root,
        "skills/review/references/checklist.md",
        "original checklist\n",
    );
    write(root, "skills/other/SKILL.md", "unselected\n");
    write(root, "LICENSE", "Synthetic license fixture\n");
}

#[test]
fn imports_only_selected_lawve_bundle_from_exact_commit_with_provenance() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let pinned = commit(source.path());
    write(
        source.path(),
        "skills/review/references/checklist.md",
        "newer content\n",
    );
    commit(source.path());
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: pinned.clone(),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let imported = import_claude(&request, store.path()).unwrap();
    let package = Package::open(&imported.root).unwrap();
    assert_eq!(package.manifest.id.as_str(), "lawve/review");
    assert_eq!(package.manifest.author.as_deref(), Some("Example"));
    assert_eq!(package.manifest.license.as_deref(), Some("MIT"));
    assert_eq!(
        std::fs::read_to_string(imported.root.join("skills/review/references/checklist.md"))
            .unwrap(),
        "original checklist\n"
    );
    assert!(!imported.root.join("skills/other").exists());
    assert!(imported.root.join("LICENSE").exists());
    let provenance: serde_json::Value = serde_json::from_slice(
        &std::fs::read(imported.root.join(".cluster-plugin/provenance.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(provenance["source"]["commit"], pinned);
    assert_eq!(provenance["sha256"], imported.digest);
    assert_eq!(provenance["author"]["url"], "https://example.com");
    assert_eq!(
        import_claude(&request, store.path()).unwrap().root,
        imported.root
    );
}

#[test]
fn imports_per_plugin_manifest_and_remote_mcp_without_running_scripts() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    git(source.path(), &["init", "-q"]);
    write(
        source.path(),
        ".claude-plugin/marketplace.json",
        &json!({"name":"community","plugins":[{"name":"docs","source":"./plugins/docs"}]})
            .to_string(),
    );
    write(
        source.path(),
        "plugins/docs/.claude-plugin/plugin.json",
        &json!({"name":"docs","version":"1.0.0","description":"Docs","author":{"name":"Example"}})
            .to_string(),
    );
    write(
        source.path(),
        "plugins/docs/.mcp.json",
        &json!({"mcpServers":{"docs":{"type":"http","url":"https://mcp.example.com/mcp"}}})
            .to_string(),
    );
    write(
        source.path(),
        "plugins/docs/skills/research/SKILL.md",
        "---\nname: research\ndescription: Search docs.\n---\nUse the docs connector.\n",
    );
    write(
        source.path(),
        "plugins/docs/skills/research/scripts/helper.sh",
        "#!/bin/sh\nexit 99\n",
    );
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "docs".into(),
        publisher: "example".into(),
    };
    let imported = import_claude(&request, store.path()).unwrap();
    let package = Package::open(&imported.root).unwrap();
    assert_eq!(package.manifest.components.len(), 2);
    assert!(
        imported
            .root
            .join("skills/research/scripts/helper.sh")
            .exists()
    );
}

#[test]
fn invalid_pins_and_failed_updates_leave_existing_revision_unchanged() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let mut request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let original = import_claude(&request, store.path()).unwrap();
    for pin in [
        "HEAD",
        "main",
        "123abc",
        "0000000000000000000000000000000000000000",
    ] {
        request.commit = pin.into();
        assert!(import_claude(&request, store.path()).is_err());
    }
    write(source.path(), "hooks/hooks.json", "{}");
    request.commit = commit(source.path());
    assert!(import_claude(&request, store.path()).is_err());
    assert!(Package::open(&original.root).is_ok());
    let revisions: Vec<_> = std::fs::read_dir(store.path().join("lawve/review"))
        .unwrap()
        .collect();
    assert_eq!(revisions.len(), 1);
}

#[test]
fn rejects_declared_hooks_even_when_catalog_strict_is_false() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let path = source.path().join(".claude-plugin/marketplace.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    value["plugins"][0]["hooks"] = json!({"Stop":[{"command":"echo fixture"}]});
    std::fs::write(path, value.to_string()).unwrap();
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    assert!(import_claude(&request, store.path()).is_err());
    assert_eq!(std::fs::read_dir(store.path()).unwrap().count(), 0);
}

#[test]
fn rejects_escaping_paths_and_embedded_credentials_without_echoing_them() {
    for change in ["path", "credentials", "namespace"] {
        let source = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        lawve(source.path());
        if change == "path" {
            let path = source.path().join(".claude-plugin/marketplace.json");
            let mut value: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            value["plugins"][0]["skills"] = json!(["../outside"]);
            std::fs::write(path, value.to_string()).unwrap();
        } else if change == "credentials" {
            write(source.path(), ".mcp.json", &json!({"mcpServers":{"docs":{"url":"https://example.com/mcp", "headers":{"Authorization":"fixture-secret"}}}}).to_string());
        }
        let request = ImportRequest {
            source: source.path().to_str().unwrap().into(),
            commit: commit(source.path()),
            plugin: "review".into(),
            publisher: if change == "namespace" {
                "../bad"
            } else {
                "lawve"
            }
            .into(),
        };
        let error = import_claude(&request, store.path()).unwrap_err();
        assert!(!format!("{error:?} {error}").contains("fixture-secret"));
    }
}

#[cfg(unix)]
#[test]
fn rejects_symlink_blobs_without_following_targets() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    std::os::unix::fs::symlink(
        "/etc/passwd",
        source.path().join("skills/review/references/outside"),
    )
    .unwrap();
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    assert!(import_claude(&request, store.path()).is_err());
}

#[test]
fn refuses_to_reuse_a_tampered_revision() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let imported = import_claude(&request, store.path()).unwrap();
    std::fs::write(imported.root.join("skills/review/SKILL.md"), "tampered").unwrap();
    assert!(import_claude(&request, store.path()).is_err());
    assert_eq!(
        std::fs::read_to_string(imported.root.join("skills/review/SKILL.md")).unwrap(),
        "tampered"
    );
}

#[test]
fn rejects_case_colliding_support_directories_and_reserved_metadata() {
    for kind in ["case", "reserved"] {
        let source = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        lawve(source.path());
        if kind == "case" {
            commit(source.path());
            let blob = git(source.path(), &["rev-parse", "HEAD:LICENSE"]);
            // Populate the Git index directly so this fixture also represents
            // both spellings on a case-insensitive host filesystem.
            for path in ["assets/Figures/a.txt", "assets/figures/b.txt"] {
                git(
                    source.path(),
                    &[
                        "update-index",
                        "--add",
                        "--cacheinfo",
                        &format!("100644,{blob},{path}"),
                    ],
                );
            }
        } else {
            write(
                source.path(),
                ".cluster-plugin/SKILL.md",
                "---\ndescription: example\n---\nbody",
            );
            let path = source.path().join(".claude-plugin/marketplace.json");
            let mut value: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            value["plugins"][0]["skills"] = json!([".cluster-plugin"]);
            std::fs::write(path, value.to_string()).unwrap();
        }
        let request = ImportRequest {
            source: source.path().to_str().unwrap().into(),
            commit: if kind == "case" {
                commit_staged(source.path())
            } else {
                commit(source.path())
            },
            plugin: "review".into(),
            publisher: "lawve".into(),
        };
        assert!(
            import_claude(&request, store.path()).is_err(),
            "accepted {kind}"
        );
    }
}

#[test]
fn imports_inline_mcp_server_map_and_explicit_skill_collection() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let path = source.path().join(".claude-plugin/marketplace.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    value["plugins"][0]["mcpServers"] =
        json!({"docs":{"type":"http","url":"https://mcp.example.com/mcp"}});
    value["plugins"][0]["skills"] = json!("./skills");
    std::fs::write(path, value.to_string()).unwrap();
    write(
        source.path(),
        "skills/other/SKILL.md",
        "---\ndescription: Other skill.\n---\nOther\n",
    );
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let imported = import_claude(&request, store.path()).unwrap();
    let package = Package::open(imported.root).unwrap();
    assert_eq!(package.skills.len(), 2);
    assert_eq!(package.manifest.components.len(), 3);
}

#[test]
fn unrelated_upstream_commits_create_distinct_receipts_for_identical_content() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let mut request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let first = import_claude(&request, store.path()).unwrap();
    write(source.path(), "README.md", "unrelated change");
    request.commit = commit(source.path());
    let second = import_claude(&request, store.path()).unwrap();
    assert_eq!(first.digest, second.digest);
    assert_ne!(first.root, second.root);
}

#[cfg(unix)]
#[test]
fn detects_executable_bit_tampering_and_pins_mode_only_updates() {
    use std::os::unix::fs::PermissionsExt;
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let script = "skills/review/helper.sh";
    write(source.path(), script, "#!/bin/sh\nexit 0\n");
    std::fs::set_permissions(
        source.path().join(script),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let mut request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let first = import_claude(&request, store.path()).unwrap();
    std::fs::set_permissions(
        first.root.join(script),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    assert!(import_claude(&request, store.path()).is_err());
    std::fs::set_permissions(
        source.path().join(script),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    request.commit = commit(source.path());
    let second = import_claude(&request, store.path()).unwrap();
    assert_ne!(first.digest, second.digest);
}

#[test]
fn rejects_overdeep_supporting_resources_before_publication() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    write(
        source.path(),
        &format!("assets/{}file.txt", "a/".repeat(40)),
        "deep",
    );
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    assert!(import_claude(&request, store.path()).is_err());
    let parent = store.path().join("lawve/review");
    if parent.exists() {
        assert_eq!(std::fs::read_dir(parent).unwrap().count(), 0);
    }
}

#[test]
fn cli_imports_a_pinned_marketplace_package() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    let pin = commit(source.path());
    let output = Command::new(env!("CARGO_BIN_EXE_cluster-plugin"))
        .arg("import-claude")
        .arg(source.path())
        .arg(pin)
        .args(["review", "lawve"])
        .arg(store.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(Package::open(receipt["root"].as_str().unwrap()).is_ok());
    assert_eq!(receipt["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn rejects_malformed_frontmatter_delimiters() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    write(
        source.path(),
        "skills/review/SKILL.md",
        "---\ndescription: Review documents.\n---not-a-delimiter\nbody\n",
    );
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    assert!(import_claude(&request, store.path()).is_err());
}

#[test]
fn license_collection_stops_at_the_aggregate_resource_limit() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    commit(source.path());
    let payload = source.path().join("payload");
    std::fs::write(&payload, vec![b'x'; 16 * 1024 * 1024]).unwrap();
    let blob = git(source.path(), &["hash-object", "-w", "payload"]);
    for path in ["LICENSE.a", "LICENSE.b", "LICENSE.c", "LICENSE.d"] {
        git(
            source.path(),
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{blob},{path}"),
            ],
        );
    }
    // A later unsupported entry distinguishes early budget enforcement from
    // collecting the entire directory and only then checking its size.
    git(
        source.path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("120000,{blob},NOTICE"),
        ],
    );
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit_staged(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    assert!(matches!(
        import_claude(&request, store.path()),
        Err(cluster_plugins::Error::ResourceLimit)
    ));
}

#[test]
fn verified_revision_pins_complete_resources_without_later_filesystem_reads() {
    let source = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    lawve(source.path());
    write(source.path(), "references/root.md", "root reference");
    let request = ImportRequest {
        source: source.path().to_str().unwrap().into(),
        commit: commit(source.path()),
        plugin: "review".into(),
        publisher: "lawve".into(),
    };
    let imported = import_claude(&request, store.path()).unwrap();
    let revision = imported.root.file_name().unwrap().to_str().unwrap();
    let snapshot = cluster_plugins::Revision::open(&imported.root, revision).unwrap();
    assert_eq!(snapshot.id(), revision);
    assert!(cluster_plugins::Revision::open(&imported.root, &"0".repeat(64)).is_err());
    assert_eq!(snapshot.manifest().id.as_str(), "lawve/review");
    assert_eq!(snapshot.provenance().sha256, imported.digest);
    assert_eq!(
        snapshot.resource("references/root.md"),
        Some(b"root reference".as_slice())
    );
    assert!(snapshot.resource("../LICENSE").is_none());
    assert!(
        snapshot
            .resource(".cluster-plugin/provenance.json")
            .is_none()
    );
    std::fs::write(imported.root.join("references/root.md"), "tampered").unwrap();
    assert_eq!(
        snapshot.resource("references/root.md"),
        Some(b"root reference".as_slice())
    );
    assert!(cluster_plugins::Revision::open(&imported.root, revision).is_err());
}
