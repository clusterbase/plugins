//! Read pinned Git objects without checkout, attributes, filters, or repository hooks.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use tempfile::TempDir;
use wait_timeout::ChildExt;

use crate::{Error, validation::relative_path};

const MAX_OUTPUT: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SourcePin {
    pub repository: String,
    pub commit: String,
}

struct Blob {
    mode: String,
    oid: String,
    size: u64,
}

pub(crate) struct Snapshot {
    repo: TempDir,
    pub pin: SourcePin,
    entries: BTreeMap<String, Blob>,
}

impl Snapshot {
    pub fn fetch(source: &str, commit: &str, temporary_root: &Path) -> Result<Self, Error> {
        validate_commit(commit)?;
        let (repository, local) = source_location(source)?;
        let repo = tempfile::Builder::new()
            .prefix(".git-fetch-")
            .tempdir_in(temporary_root)?;
        run(repo.path(), &["init", "--bare", "--template=", "."], local)?;
        run(
            repo.path(),
            &[
                "fetch",
                "--depth=1",
                "--no-tags",
                "--no-recurse-submodules",
                "--",
                &repository,
                commit,
            ],
            local,
        )?;
        let head = run(
            repo.path(),
            &["rev-parse", "--verify", "FETCH_HEAD^{commit}"],
            local,
        )?;
        if head.as_slice() != format!("{commit}\n").as_bytes() {
            return Err(Error::Import("fetched object is not the requested commit"));
        }
        let tree = run(
            repo.path(),
            &["ls-tree", "-r", "-l", "-z", "--full-tree", commit],
            local,
        )?;
        let entries = parse_tree(&tree)?;
        Ok(Self {
            repo,
            pin: SourcePin {
                repository,
                commit: commit.into(),
            },
            entries,
        })
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        relative_path(path)?;
        let blob = self
            .entries
            .get(path)
            .ok_or(Error::Import("declared resource is missing"))?;
        if !matches!(blob.mode.as_str(), "100644" | "100755") {
            return Err(Error::UnsupportedFile);
        }
        if blob.size > MAX_OUTPUT {
            return Err(Error::ResourceLimit);
        }
        let data = run(self.repo.path(), &["cat-file", "blob", &blob.oid], false)?;
        if data.len() as u64 != blob.size {
            return Err(Error::Git);
        }
        Ok(data)
    }

    pub fn executable(&self, path: &str) -> bool {
        self.entries
            .get(path)
            .is_some_and(|blob| blob.mode == "100755")
    }
}

pub(crate) fn validate_commit(commit: &str) -> Result<(), Error> {
    if commit.len() != 40
        || !commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::Import(
            "a full lowercase 40-character Git commit is required",
        ));
    }
    Ok(())
}

fn source_location(source: &str) -> Result<(String, bool), Error> {
    if source.starts_with("https://") {
        let url = url::Url::parse(source).map_err(|_| Error::Import("invalid source URL"))?;
        if url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || source
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return Err(Error::Import(
                "source URL must be HTTPS without credentials, query, or fragment",
            ));
        }
        return Ok((source.to_owned(), false));
    }
    if source.contains("://") {
        return Err(Error::Import(
            "only HTTPS URLs or explicit local repositories are supported",
        ));
    }
    let path: PathBuf = fs::canonicalize(source)?;
    Ok((
        path.to_str().ok_or(Error::UnsupportedFile)?.to_owned(),
        true,
    ))
}

fn parse_tree(bytes: &[u8]) -> Result<BTreeMap<String, Blob>, Error> {
    let mut entries = BTreeMap::new();
    for line in bytes.split(|b| *b == 0).filter(|line| !line.is_empty()) {
        let line = std::str::from_utf8(line).map_err(|_| Error::UnsupportedFile)?;
        let (metadata, path) = line.split_once('\t').ok_or(Error::Git)?;
        let fields: Vec<_> = metadata.split_whitespace().collect();
        if fields.len() != 4 {
            return Err(Error::Git);
        }
        let size = if fields[1] == "blob" {
            fields[3].parse().map_err(|_| Error::Git)?
        } else {
            0
        };
        entries.insert(
            path.to_owned(),
            Blob {
                mode: fields[0].into(),
                oid: fields[2].into(),
                size,
            },
        );
        if entries.len() > 50_000 {
            return Err(Error::ResourceLimit);
        }
    }
    Ok(entries)
}

fn run(root: &Path, args: &[&str], local: bool) -> Result<Vec<u8>, Error> {
    let output = tempfile::tempfile()?;
    let mut command = Command::new("git");
    command.env_clear();
    for name in ["PATH", "SystemRoot"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", root.join("absent-global-config"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .current_dir(root)
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "credential.helper=",
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.https.allow=always",
            "-c",
            if local {
                "protocol.file.allow=always"
            } else {
                "protocol.file.allow=never"
            },
            "-c",
            "http.followRedirects=false",
            "-c",
            "http.lowSpeedLimit=1",
            "-c",
            "http.lowSpeedTime=30",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    let Some(status) = child.wait_timeout(Duration::from_secs(60))? else {
        #[cfg(unix)]
        if let Ok(pid) = i32::try_from(child.id()) {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(pid),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::GitTimeout);
    };
    if !status.success() {
        return Err(Error::Git);
    }
    read_output(output)
}

fn read_output(mut file: File) -> Result<Vec<u8>, Error> {
    use std::io::{Seek, SeekFrom};
    if file.metadata()?.len() > MAX_OUTPUT {
        return Err(Error::ResourceLimit);
    }
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.take(MAX_OUTPUT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_OUTPUT {
        return Err(Error::ResourceLimit);
    }
    Ok(bytes)
}
