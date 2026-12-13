//! Atomic, immutable revision publication. No mutable installation pointer yet.
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::acquisition::ImportedPackage;
use crate::claude::normalize::Resource;
use crate::claude::{Author, Normalized, Selection};
use crate::git_snapshot::SourcePin;
use crate::{Error, Package, validation::relative_path};

const PROVENANCE: &str = ".cluster-plugin/provenance.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub schema_version: u32,
    pub source: SourcePin,
    pub marketplace: Option<SourcePin>,
    pub plugin: String,
    pub plugin_path: String,
    pub selected_paths: Vec<String>,
    pub sha256: String,
    pub author: Option<Author>,
    pub license: Option<String>,
    pub executable_paths: Vec<String>,
}

pub(crate) fn publish(
    store: &Path,
    selection: Selection,
    package: Normalized,
) -> Result<ImportedPackage, Error> {
    let provenance = Provenance {
        schema_version: 1,
        source: selection.source.pin,
        marketplace: selection.marketplace,
        plugin: selection.metadata.name,
        plugin_path: selection.root,
        selected_paths: package.selected_paths.clone(),
        sha256: String::new(),
        author: selection.metadata.author,
        license: selection.metadata.license,
        executable_paths: Vec::new(),
    };
    publish_package(store, provenance, package)
}

pub(crate) fn publish_package(
    store: &Path,
    mut provenance: Provenance,
    mut package: Normalized,
) -> Result<ImportedPackage, Error> {
    let manifest_bytes =
        format!("{}\n", serde_json::to_string_pretty(&package.manifest)?).into_bytes();
    if package
        .files
        .insert(
            ".cluster-plugin/plugin.json".into(),
            Resource {
                data: manifest_bytes,
                executable: false,
            },
        )
        .is_some()
    {
        return Err(Error::Import(
            "imported resource occupies reserved package metadata path",
        ));
    }
    let digest = content_digest(&package.files);
    provenance.sha256 = digest.clone();
    provenance.executable_paths = package
        .files
        .iter()
        .filter(|(_, resource)| resource.executable)
        .map(|(path, _)| path.clone())
        .collect();
    let parent = store.join(package.manifest.id.as_str());
    fs::create_dir_all(&parent)?;
    let destination = parent.join(revision_id(&provenance)?);
    if destination.exists() {
        verify_existing(&destination, &digest, &provenance)?;
        return Ok(ImportedPackage {
            root: destination,
            digest,
        });
    }
    let stage = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(&parent)?;
    for (path, resource) in &package.files {
        write_file(stage.path(), path, resource)?;
    }
    let receipt = Resource {
        data: format!("{}\n", serde_json::to_string_pretty(&provenance)?).into_bytes(),
        executable: false,
    };
    write_file(stage.path(), PROVENANCE, &receipt)?;
    verify_existing(stage.path(), &digest, &provenance)?;
    match fs::rename(stage.path(), &destination) {
        Ok(()) => {}
        Err(_) if destination.exists() => verify_existing(&destination, &digest, &provenance)?,
        Err(error) => return Err(error.into()),
    }
    Ok(ImportedPackage {
        root: destination,
        digest,
    })
}

fn write_file(root: &Path, path: &str, resource: &Resource) -> Result<(), Error> {
    relative_path(path)?;
    let path = root.join(path);
    let parent = path.parent().ok_or(Error::UnsupportedFile)?;
    fs::create_dir_all(parent)?;
    fs::write(&path, &resource.data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            &path,
            fs::Permissions::from_mode(if resource.executable { 0o755 } else { 0o644 }),
        )?;
    }
    Ok(())
}

fn content_digest(files: &BTreeMap<String, Resource>) -> String {
    let mut digest = Sha256::new();
    digest.update(b"cluster-plugin-content-v1\0");
    for (path, resource) in files {
        digest.update((path.len() as u64).to_be_bytes());
        digest.update(path.as_bytes());
        digest.update([u8::from(resource.executable)]);
        digest.update((resource.data.len() as u64).to_be_bytes());
        digest.update(&resource.data);
    }
    format!("{:x}", digest.finalize())
}

fn verify_existing(root: &Path, expected: &str, provenance: &Provenance) -> Result<(), Error> {
    Package::open(root)?;
    read_verified(root, expected, provenance)?;
    Ok(())
}

fn read_verified(
    root: &Path,
    expected: &str,
    provenance: &Provenance,
) -> Result<BTreeMap<String, Resource>, Error> {
    let mut files = read_revision(root, provenance)?;
    let receipt = files.get(PROVENANCE).ok_or(Error::RevisionConflict)?;
    let stored: Provenance = serde_json::from_slice(&receipt.data)?;
    if &stored != provenance {
        return Err(Error::RevisionConflict);
    }
    files.remove(PROVENANCE);
    if content_digest(&files) != expected {
        return Err(Error::RevisionConflict);
    }
    Ok(files)
}

fn read_revision(
    root: &Path,
    provenance: &Provenance,
) -> Result<BTreeMap<String, Resource>, Error> {
    let mut files = BTreeMap::new();
    let mut total = 0;
    let mut entries = 0;
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .max_depth(36)
    {
        let entry = entry.map_err(|_| Error::UnsupportedFile)?;
        entries += 1;
        if entries > 8192 || entry.depth() > 35 {
            return Err(Error::ResourceLimit);
        }
        if entry.file_type().is_dir() {
            continue;
        }
        if !entry.file_type().is_file() {
            return Err(Error::UnsupportedFile);
        }
        let path = entry
            .path()
            .strip_prefix(root)
            .map_err(|_| Error::UnsupportedFile)?;
        let path = path
            .to_str()
            .ok_or(Error::UnsupportedFile)?
            .replace(std::path::MAIN_SEPARATOR, "/");
        relative_path(&path)?;
        let mut data = Vec::new();
        fs::File::open(entry.path())?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut data)?;
        total += data.len();
        if data.len() > 16 * 1024 * 1024 || total > 65 * 1024 * 1024 {
            return Err(Error::ResourceLimit);
        }
        let executable = executable(entry.path(), &path, provenance)?;
        files.insert(path, Resource { data, executable });
    }
    Ok(files)
}

fn executable(path: &Path, relative: &str, provenance: &Provenance) -> Result<bool, Error> {
    let declared = provenance
        .executable_paths
        .iter()
        .any(|entry| entry == relative);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let actual = fs::metadata(path)?.permissions().mode() & 0o111 != 0;
        if actual != declared {
            return Err(Error::RevisionConflict);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(declared)
}

/// Verified, in-memory package resources. Loading never executes package content.
pub struct Revision {
    id: String,
    manifest: crate::Manifest,
    provenance: Provenance,
    files: BTreeMap<String, Resource>,
}

impl Revision {
    /// The caller supplies the expected immutable revision id, not a mutable
    /// version label. The input tree must be stable for the duration of this read.
    pub fn open(root: &Path, expected_revision: &str) -> Result<Self, Error> {
        let package = Package::open(root)?;
        let receipt = crate::package::checked_path(&package.root, PROVENANCE)?;
        let mut bytes = Vec::new();
        fs::File::open(receipt)?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(Error::ResourceLimit);
        }
        let provenance: Provenance = serde_json::from_slice(&bytes)?;
        if provenance.schema_version != 1 || revision_id(&provenance)? != expected_revision {
            return Err(Error::RevisionConflict);
        }
        let files = read_verified(&package.root, &provenance.sha256, &provenance)?;
        Ok(Self {
            id: expected_revision.to_owned(),
            manifest: package.manifest,
            provenance,
            files,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn manifest(&self) -> &crate::Manifest {
        &self.manifest
    }
    pub fn provenance(&self) -> &Provenance {
        &self.provenance
    }
    pub fn skill_icon(&self, skill: &crate::Skill) -> Option<&[u8]> {
        self.resource(&skill.icon_path()?)
    }
    pub fn resource(&self, path: &str) -> Option<&[u8]> {
        self.files
            .get(path)
            .map(|resource| resource.data.as_slice())
    }
    pub fn resources(&self) -> impl Iterator<Item = (&str, &[u8], bool)> {
        self.files
            .iter()
            .map(|(path, resource)| (path.as_str(), resource.data.as_slice(), resource.executable))
    }
}

fn revision_id(provenance: &Provenance) -> Result<String, Error> {
    let mut digest = Sha256::new();
    digest.update(b"cluster-plugin-revision-v1\0");
    digest.update(serde_json::to_vec(provenance)?);
    Ok(format!("{:x}", digest.finalize()))
}
