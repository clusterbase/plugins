#![cfg(test)]

mod fixtures;

use cluster_plugins::Manifest;
use serde_json::{Value, json};

use fixtures::LEGAL;

fn rejects(value: &Value) {
    assert!(
        Manifest::parse(&value.to_string()).is_err(),
        "accepted {value}"
    );
}

#[test]
fn accepts_skill_only_managed_connector_and_remote_mcp_packages() {
    for json in fixtures::MANIFESTS {
        assert!(Manifest::parse(json).is_ok());
    }
}

#[test]
fn rejects_invalid_identity_version_and_empty_packages() {
    for (field, value) in [
        ("schema_version", json!(2)),
        ("id", json!("legal-review")),
        ("id", json!("Cluster/legal-review")),
        ("id", json!("cluster/a/b")),
        ("id", json!(format!("cluster/{}", "a".repeat(65)))),
        ("version", json!(" ")),
        ("display_name", json!("")),
        ("description", json!("x".repeat(4097))),
        ("components", json!([])),
    ] {
        let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
        manifest[field] = value;
        rejects(&manifest);
    }
}

#[test]
fn rejects_ambiguous_components_and_unsafe_resource_paths() {
    let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
    let mut duplicate = manifest["components"][0].clone();
    duplicate["path"] = json!("skills/other");
    manifest["components"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    rejects(&manifest);
    for path in [
        "../secret",
        "/etc",
        "skills/../other",
        "C:\\temp",
        "skills\\review",
        "skills//review",
        "skills/./review",
        "skills/review/",
    ] {
        let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
        manifest["components"][0]["path"] = json!(path);
        rejects(&manifest);
    }
}

#[test]
fn rejects_unsupported_capabilities_and_credential_fields() {
    for component in [
        json!({"kind":"hook", "id":"start", "command":"echo hi"}),
        json!({"kind":"remote_mcp", "id":"docs", "url":"https://mcp.example.com", "headers":{"Authorization":"fixture-secret"}}),
        json!({"kind":"managed_connector", "id":"docs", "service_id":"docs", "token":"fixture-secret"}),
        json!({"kind":"remote_mcp", "id":"docs", "url":"http://mcp.example.com"}),
        json!({"kind":"remote_mcp", "id":"docs", "url":"https://user:fixture-secret@mcp.example.com"}),
        json!({"kind":"remote_mcp", "id":"docs", "url":"https://mcp.example.com?token=fixture-secret"}),
        json!({"kind":"remote_mcp", "id":"docs", "url":"https://mcp.example.com#fixture-secret"}),
    ] {
        let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
        manifest["components"] = json!([component]);
        rejects(&manifest);
    }
}

#[test]
fn identities_are_qualified_and_roundtrip_is_lossless() {
    let manifest = Manifest::parse(LEGAL).unwrap();
    assert_eq!(
        manifest.id.qualify(manifest.components[0].id()),
        "cluster/legal-review:review"
    );
    assert_eq!(
        Manifest::parse(&serde_json::to_string(&manifest).unwrap()).unwrap(),
        manifest
    );
}

#[test]
fn errors_do_not_echo_submitted_credentials() {
    for json in [
        LEGAL.replace(
            "\"schema_version\": 1",
            "\"schema_version\": \"fixture-secret\"",
        ),
        LEGAL.replace("\"schema_version\": 1", "\"fixture-secret\": 1"),
    ] {
        let error = Manifest::parse(&json).unwrap_err();
        assert!(!format!("{error:?} {error}").contains("fixture-secret"));
    }
}

#[test]
fn rejects_nonportable_directory_names() {
    for path in [
        "skills/con",
        "skills/LPT1.txt",
        "skills/review.",
        "skills/review ",
        "skills/review?",
        "skills/a|b",
        "skills/COM¹",
        "skills/CONOUT$",
    ] {
        let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
        manifest["components"][0]["path"] = json!(path);
        rejects(&manifest);
    }
}

#[test]
fn rejects_overlapping_or_case_aliased_skill_directories() {
    for path in ["skills/review/references", "skills/REVIEW", "skills"] {
        let mut manifest: Value = serde_json::from_str(LEGAL).unwrap();
        let mut skill = manifest["components"][0].clone();
        skill["id"] = json!("second");
        skill["path"] = json!(path);
        manifest["components"].as_array_mut().unwrap().push(skill);
        rejects(&manifest);
    }
}

#[test]
fn component_resolution_is_independent_of_declaration_order() {
    let manifest = Manifest::parse(fixtures::NOTION).unwrap();
    let mut reordered = manifest.clone();
    reordered.components.reverse();
    assert_eq!(
        manifest.ordered_components(),
        reordered.ordered_components()
    );
}
