use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::validation::{portable_key, relative_path};
use crate::{Component, ComponentId, Error, Manifest};

const MANIFEST_PATH: &str = ".cluster-plugin/plugin.json";
const MAX_MANIFEST_BYTES: u64 = 262_144;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BUNDLE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;

#[derive(Debug)]
pub struct SkillBundle {
    pub id: ComponentId,
    /// Sorted paths relative to the package root, including the skill entrypoint.
    pub files: Vec<PathBuf>,
}

#[derive(Debug)]
pub struct Package {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub skills: Vec<SkillBundle>,
}

impl Package {
    /// Inspect a stable, locally materialized package without executing its contents.
    ///
    /// The caller must prevent concurrent mutation of this tree during validation
    /// and use. This inventory is not a filesystem sandbox or a revision pin.
    /// All symlinks below the supplied root are rejected, including internal ones.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, Error> {
        let supplied_root = root.as_ref();
        if !fs::symlink_metadata(supplied_root)?.is_dir() {
            return Err(Error::UnsupportedFile);
        }
        let root = fs::canonicalize(supplied_root)?;
        let manifest_file = checked_path(&root, MANIFEST_PATH)?;
        if !fs::metadata(&manifest_file)?.is_file() {
            return Err(Error::UnsupportedFile);
        }
        let mut json = String::new();
        fs::File::open(manifest_file)?
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_string(&mut json)?;
        let manifest = Manifest::parse(&json)?;
        if let Some(icon) = &manifest.icon {
            validate_icon(&checked_path(&root, icon)?)?;
        }
        for command in &manifest.commands {
            let path = checked_path(&root, &format!("commands/{}.md", command.as_str()))?;
            let mut body = String::new();
            fs::File::open(path)?
                .take(32_001)
                .read_to_string(&mut body)?;
            if body.trim().is_empty() || body.len() > 32_000 {
                return Err(Error::Invalid {
                    field: "commands",
                    reason: "expected a nonempty Markdown file up to 32000 bytes",
                });
            }
        }
        let mut skills = Vec::new();
        let mut budget = ResourceBudget::default();
        for component in manifest.ordered_components() {
            if let Component::Skill(skill) = component {
                if let Some(icon) = skill.icon_path() {
                    validate_icon(&checked_path(&root, &icon)?)?;
                }
                let files = inventory(&root, &skill.path, &mut budget)?;
                skills.push(SkillBundle {
                    id: skill.id.clone(),
                    files,
                });
            }
        }
        Ok(Self {
            root,
            manifest,
            skills,
        })
    }
}

pub(crate) fn checked_path(root: &Path, relative: &str) -> Result<PathBuf, Error> {
    relative_path(relative)?;
    let mut path = root.to_owned();
    for part in relative.split('/') {
        // Resource keys retain their exact spelling even on case-insensitive volumes.
        let mut names = fs::read_dir(&path)?;
        if !names.try_fold(false, |found, entry| {
            entry.map(|entry| found || entry.file_name() == std::ffi::OsStr::new(part))
        })? {
            return Err(Error::Invalid {
                field: "resource_path",
                reason: "path must match the on-disk spelling",
            });
        }
        path.push(part);
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_symlink() || (!kind.is_file() && !kind.is_dir()) {
            return Err(Error::UnsupportedFile);
        }
    }
    Ok(path)
}

fn validate_icon(path: &Path) -> Result<(), Error> {
    let invalid = || Error::Invalid {
        field: "icon",
        reason: "expected a static square PNG up to 256 pixels and 16 KiB",
    };
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() > 16 * 1024 {
        return Err(invalid());
    }
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|_| invalid())?;
    let info = reader.info();
    if info.width != info.height || info.width > 256 || info.animation_control.is_some() {
        return Err(invalid());
    }
    let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(invalid)?];
    reader.next_frame(&mut pixels).map_err(|_| invalid())?;
    reader.finish().map_err(|_| invalid())?;
    Ok(())
}

#[derive(Default)]
struct ResourceBudget {
    entries: usize,
    bytes: u64,
}

fn inventory(
    root: &Path,
    relative: &str,
    budget: &mut ResourceBudget,
) -> Result<Vec<PathBuf>, Error> {
    let directory = checked_path(root, relative)?;
    if !fs::metadata(&directory)?.is_dir() {
        return Err(Error::UnsupportedFile);
    }
    let mut files = Vec::new();
    let mut names = BTreeSet::new();
    // One additional level allows detecting excessive depth instead of silently
    // returning an incomplete bundle. Never follow links while walking.
    for entry in walkdir::WalkDir::new(directory)
        .max_depth(33)
        .follow_links(false)
    {
        let entry = entry.map_err(|_| Error::UnsupportedFile)?;
        budget.entries += 1;
        if budget.entries > MAX_ENTRIES || entry.depth() > 32 {
            return Err(Error::ResourceLimit);
        }
        let kind = entry.file_type();
        if kind.is_symlink() || (!kind.is_file() && !kind.is_dir()) {
            return Err(Error::UnsupportedFile);
        }
        let path = entry
            .path()
            .strip_prefix(root)
            .map_err(|_| Error::UnsupportedFile)?;
        let portable = path
            .to_str()
            .ok_or(Error::UnsupportedFile)?
            .replace(std::path::MAIN_SEPARATOR, "/");
        relative_path(&portable)?;
        if !names.insert(portable_key(&portable)) {
            return Err(Error::Invalid {
                field: "resource_path",
                reason: "paths collide on a case-insensitive or Unicode-normalizing filesystem",
            });
        }
        if kind.is_file() {
            let bytes = entry.metadata().map_err(|_| Error::UnsupportedFile)?.len();
            budget.bytes += bytes;
            if bytes > MAX_FILE_BYTES || budget.bytes > MAX_BUNDLE_BYTES {
                return Err(Error::ResourceLimit);
            }
            files.push(path.to_owned());
        }
    }
    let entrypoint = Path::new(relative).join("SKILL.md");
    if !files.contains(&entrypoint) || fs::metadata(root.join(&entrypoint))?.len() == 0 {
        return Err(Error::Invalid {
            field: "skill",
            reason: "requires a nonempty SKILL.md file",
        });
    }
    files.sort();
    Ok(files)
}
