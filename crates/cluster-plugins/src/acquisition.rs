use crate::Error;
use crate::{claude, git_snapshot::Snapshot, revision};
use std::path::{Path, PathBuf};

pub use crate::git_snapshot::SourcePin;
pub use crate::revision::Provenance;

/// Publish a canonical package from an exact Git pin. No runtime installation.
pub fn import_native(
    source: &str,
    commit: &str,
    root: &str,
    store: &Path,
) -> Result<ImportedPackage, Error> {
    crate::validation::relative_path(root)?;
    std::fs::create_dir_all(store)?;
    let snapshot = Snapshot::fetch(source, commit, store)?;
    publish_native(snapshot, root, store)
}

/// Package a first-party plugin from this dependency's local Git objects.
/// The verified commit identifies the same source on every build machine.
pub fn import_first_party(
    commit: &str,
    root: &str,
    store: &Path,
) -> Result<ImportedPackage, Error> {
    crate::validation::relative_path(root)?;
    std::fs::create_dir_all(store)?;
    let checkout = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut snapshot = Snapshot::fetch(checkout, commit, store)?;
    snapshot.pin.repository = "https://github.com/clusterbase/plugins.git".into();
    publish_native(snapshot, root, store)
}

fn publish_native(snapshot: Snapshot, root: &str, store: &Path) -> Result<ImportedPackage, Error> {
    let prefix = format!("{root}/");
    let manifest_bytes = snapshot.read(&format!("{prefix}.cluster-plugin/plugin.json"))?;
    let manifest = crate::Manifest::parse(
        std::str::from_utf8(&manifest_bytes)
            .map_err(|_| Error::Import("native manifest must be UTF-8"))?,
    )?;
    let mut files = std::collections::BTreeMap::new();
    let mut total = 0;
    for path in snapshot.paths().filter(|path| path.starts_with(&prefix)) {
        let relative = &path[prefix.len()..];
        if relative == ".cluster-plugin/plugin.json" {
            continue;
        }
        if relative.starts_with(".cluster-plugin/") {
            return Err(Error::Import(
                "native source contains reserved package metadata",
            ));
        }
        let data = snapshot.read(path)?;
        total += data.len();
        if total > 64 * 1024 * 1024 || files.len() >= 4096 {
            return Err(Error::ResourceLimit);
        }
        files.insert(
            relative.into(),
            crate::claude::normalize::Resource {
                data,
                executable: snapshot.executable(path),
            },
        );
    }
    crate::claude::normalize::check_resources(&files)?;
    let selected_paths = files.keys().cloned().collect::<Vec<_>>();
    let provenance = Provenance {
        schema_version: 1,
        source: snapshot.pin,
        marketplace: None,
        plugin: manifest
            .id
            .as_str()
            .split('/')
            .nth(1)
            .ok_or(Error::Import("invalid package identity"))?
            .into(),
        plugin_path: root.into(),
        selected_paths: selected_paths.clone(),
        sha256: String::new(),
        author: manifest.author.as_ref().map(|name| crate::claude::Author {
            name: name.clone(),
            email: None,
            url: None,
        }),
        license: manifest.license.clone(),
        executable_paths: Vec::new(),
    };
    revision::publish_package(
        store,
        provenance,
        crate::claude::Normalized {
            manifest,
            files,
            selected_paths,
        },
    )
}

/// Explicit source pin and marketplace selection. Publisher is a local namespace,
/// not a claim that the upstream author has been verified.
pub struct ImportRequest {
    pub source: String,
    pub commit: String,
    pub plugin: String,
    pub publisher: String,
}

#[derive(Debug)]
pub struct ImportedPackage {
    pub root: PathBuf,
    pub digest: String,
}

/// Import one pinned Claude plugin into an immutable revision directory.
pub fn import_claude(request: &ImportRequest, store: &Path) -> Result<ImportedPackage, Error> {
    // Validate the namespace before using it as an output path or fetching anything.
    crate::validation::slug("publisher", &request.publisher)?;
    crate::validation::slug("plugin", &request.plugin)?;
    std::fs::create_dir_all(store)?;
    let source = Snapshot::fetch(&request.source, &request.commit, store)?;
    let selection = claude::select(source, &request.plugin, store)?;
    let normalized = claude::normalize(&selection, &request.publisher)?;
    revision::publish(store, selection, normalized)
}
