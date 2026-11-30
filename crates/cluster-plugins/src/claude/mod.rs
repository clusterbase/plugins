//! Normalize a bounded subset of Claude packages into one Cluster contract.
mod metadata;
pub(crate) mod normalize;

pub use metadata::Author;
pub(crate) use normalize::{Normalized, normalize};

use serde::Deserialize;
use serde_json::Value;

use crate::git_snapshot::{Snapshot, SourcePin};
use crate::{Error, validation::relative_path};
use metadata::Metadata;

pub(crate) struct Selection {
    pub source: Snapshot,
    pub marketplace: Option<SourcePin>,
    pub root: String,
    pub metadata: Metadata,
}

#[derive(Deserialize)]
struct Marketplace {
    plugins: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoteSource {
    source: String,
    url: String,
    sha: String,
}

pub(crate) fn select(
    source: Snapshot,
    plugin: &str,
    temporary_root: &std::path::Path,
) -> Result<Selection, Error> {
    if !source.contains(".claude-plugin/marketplace.json") {
        let metadata = read_metadata(&source, ".claude-plugin/plugin.json")?;
        check_name(&metadata, plugin)?;
        return Ok(Selection {
            source,
            marketplace: None,
            root: String::new(),
            metadata,
        });
    }
    let catalog: Marketplace =
        serde_json::from_slice(&source.read(".claude-plugin/marketplace.json")?)?;
    let mut matches = catalog
        .plugins
        .into_iter()
        .filter(|entry| entry.get("name").and_then(Value::as_str) == Some(plugin));
    let mut entry = matches
        .next()
        .ok_or(Error::Import("plugin is absent from marketplace"))?;
    if matches.next().is_some() {
        return Err(Error::Import("ambiguous marketplace plugin name"));
    }
    let object = entry
        .as_object_mut()
        .ok_or(Error::Import("invalid marketplace entry"))?;
    let location = object
        .remove("source")
        .ok_or(Error::Import("marketplace entry has no source"))?;
    if let Some(strict) = object.remove("strict")
        && !strict.is_boolean()
    {
        return Err(Error::Import("strict must be boolean"));
    }
    let entry: Metadata = serde_json::from_value(entry)?;
    let marketplace = Some(source.pin.clone());
    let (source, root) = match location {
        Value::String(path) => (source, normalize_root(&path)?),
        value => {
            let remote: RemoteSource = serde_json::from_value(value)?;
            if remote.source != "url" || !remote.url.starts_with("https://") {
                return Err(Error::Import(
                    "remote catalog sources require a pinned HTTPS URL",
                ));
            }
            (
                Snapshot::fetch(&remote.url, &remote.sha, temporary_root)?,
                String::new(),
            )
        }
    };
    let manifest_path = at(&root, ".claude-plugin/plugin.json");
    let metadata = if source.contains(&manifest_path) {
        read_metadata(&source, &manifest_path)?.merge(entry)?
    } else {
        entry
    };
    check_name(&metadata, plugin)?;
    Ok(Selection {
        source,
        marketplace,
        root,
        metadata,
    })
}

fn check_name(metadata: &Metadata, plugin: &str) -> Result<(), Error> {
    if metadata.name != plugin {
        return Err(Error::Import("plugin manifest name differs from selection"));
    }
    Ok(())
}

fn read_metadata(source: &Snapshot, path: &str) -> Result<Metadata, Error> {
    Ok(serde_json::from_slice(&source.read(path)?)?)
}

pub(crate) fn normalize_root(path: &str) -> Result<String, Error> {
    if matches!(path, "." | "./") {
        return Ok(String::new());
    }
    let path = path.strip_prefix("./").unwrap_or(path);
    relative_path(path)?;
    Ok(path.into())
}

pub(crate) fn at(root: &str, path: &str) -> String {
    if root.is_empty() {
        path.into()
    } else {
        format!("{root}/{path}")
    }
}
