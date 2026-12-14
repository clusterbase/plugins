//! The index digest commits to policy and every provenance-bound revision.
use crate::{Error, Revision, git_snapshot::validate_commit};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema_version: u32,
    source_commit: String,
    packages: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    revision: String,
    listed: bool,
    default_install: bool,
}

pub struct Package {
    pub revision: Revision,
    pub listed: bool,
    pub default_install: bool,
}

pub fn verify(path: &Path, digest: &str) -> Result<Vec<Package>, Error> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(Error::UnsupportedFile);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(65537).read_to_end(&mut bytes)?;
    if bytes.len() > 65536 || format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err(Error::RevisionConflict);
    }
    let index: Index = serde_json::from_slice(&bytes)?;
    validate_commit(&index.source_commit)?;
    if index.schema_version != 1 || index.packages.is_empty() || index.packages.len() > 128 {
        return Err(Error::Import("invalid release version or package count"));
    }
    let root = path.with_file_name("packages");
    if !fs::symlink_metadata(&root)?.is_dir() {
        return Err(Error::UnsupportedFile);
    }
    let mut seen = BTreeSet::new();
    let mut listed = BTreeSet::new();
    let mut result = Vec::new();
    let mut size = 0;
    for entry in index.packages {
        validate_entry(&entry, &mut seen, &mut listed)?;
        let revision = Revision::open(&root.join(&entry.revision), &entry.revision)?;
        if revision.manifest().id.as_str() != entry.id {
            return Err(Error::RevisionConflict);
        }
        size += revision
            .resources()
            .map(|(_, bytes, _)| bytes.len())
            .sum::<usize>();
        size += serde_json::to_vec(revision.provenance())?.len();
        if size > 256 * 1024 * 1024 {
            return Err(Error::ResourceLimit);
        }
        result.push(Package {
            revision,
            listed: entry.listed,
            default_install: entry.default_install,
        });
    }
    if fs::read_dir(root)?.count() != seen.len() {
        return Err(Error::Import("unexpected package directory"));
    }
    Ok(result)
}

fn validate_entry(
    entry: &Entry,
    seen: &mut BTreeSet<String>,
    listed: &mut BTreeSet<String>,
) -> Result<(), Error> {
    if entry.revision.len() != 64 || !entry.revision.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Import("invalid revision"));
    }
    if !seen.insert(entry.revision.clone()) || (entry.listed && !listed.insert(entry.id.clone())) {
        return Err(Error::Import("duplicate catalog entry"));
    }
    if entry.default_install && !entry.listed {
        return Err(Error::Import("unlisted default"));
    }
    Ok(())
}
