use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Selection, at, normalize_root};
use crate::{
    Error, Manifest,
    validation::{portable_key, relative_path},
};

pub(crate) struct Resource {
    pub data: Vec<u8>,
    pub executable: bool,
}

pub(crate) struct Normalized {
    pub manifest: Manifest,
    pub files: BTreeMap<String, Resource>,
    pub selected_paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frontmatter {
    description: String,
    #[serde(rename = "name")]
    _name: Option<String>,
    #[serde(rename = "metadata")]
    _metadata: Option<Value>,
    #[serde(rename = "license")]
    _license: Option<String>,
    #[serde(rename = "compatibility")]
    _compatibility: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct McpFile {
    #[serde(rename = "mcpServers")]
    servers: BTreeMap<String, McpServer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct McpServer {
    #[serde(rename = "type")]
    transport: Option<String>,
    url: String,
}

pub(crate) fn normalize(selection: &Selection, publisher: &str) -> Result<Normalized, Error> {
    reject_unsupported(selection)?;
    let skill_paths = skill_paths(selection)?;
    let mut files = BTreeMap::new();
    let mut components = Vec::new();
    let mut selected_paths = Vec::new();
    for path in skill_paths {
        let full = at(&selection.root, &path);
        let entry = selection.source.read(&at(&full, "SKILL.md"))?;
        let frontmatter = frontmatter(&entry)?;
        let id = path
            .rsplit('/')
            .next()
            .ok_or(Error::Import("invalid skill directory"))?;
        components.push(json!({"kind":"skill", "id":id, "path":path, "description":frontmatter.description, "requires_workspace":true}));
        copy_directory(selection, &path, &mut files)?;
        selected_paths.push(full);
    }
    add_mcp(selection, &mut components, &mut selected_paths)?;
    add_supporting_files(selection, &mut files, &mut selected_paths)?;
    let metadata = &selection.metadata;
    let value = json!({
        "schema_version":1, "id":format!("{publisher}/{}", metadata.name),
        "version": metadata.version.clone().unwrap_or_else(|| format!("git-{}", selection.source.pin.commit)),
        "display_name":metadata.display_name.as_ref().unwrap_or(&metadata.name),
        "description":metadata.description.as_deref().unwrap_or("Imported Claude plugin"),
        "author": metadata.author.as_ref().map(|author| author.name.as_str()),
        "license":metadata.license, "components":components,
    });
    let manifest = Manifest::parse(&value.to_string())?;
    check_resources(&files)?;
    selected_paths.sort();
    selected_paths.dedup();
    Ok(Normalized {
        manifest,
        files,
        selected_paths,
    })
}

fn reject_unsupported(selection: &Selection) -> Result<(), Error> {
    for path in selection.source.paths() {
        let Some(path) = strip_root(&selection.root, path) else {
            continue;
        };
        let top = path.split('/').next().unwrap_or_default();
        if matches!(
            top,
            "hooks" | "hooks.json" | "agents" | "commands" | "rules" | ".lsp.json" | ".app.json"
        ) {
            return Err(Error::Import(
                "plugin contains unsupported hooks, agents, commands, rules, LSP, or apps",
            ));
        }
    }
    Ok(())
}

fn skill_paths(selection: &Selection) -> Result<Vec<String>, Error> {
    let Some(value) = &selection.metadata.skills else {
        let mut paths = BTreeSet::new();
        for path in selection.source.paths() {
            let Some(path) = strip_root(&selection.root, path) else {
                continue;
            };
            if path.starts_with("skills/")
                && path.ends_with("/SKILL.md")
                && path.split('/').count() == 3
            {
                paths.insert(path.trim_end_matches("/SKILL.md").to_owned());
            }
        }
        return Ok(paths.into_iter().collect());
    };
    let paths: Vec<String> = match value {
        Value::String(path) => vec![path.clone()],
        Value::Array(_) => serde_json::from_value(value.clone())?,
        _ => {
            return Err(Error::Import(
                "skills must be a directory path or array of paths",
            ));
        }
    };
    let mut resolved = Vec::new();
    for path in paths {
        let path = normalize_root(&path)?;
        if path.is_empty() {
            return Err(Error::Import(
                "a skill cannot use the plugin root as its directory",
            ));
        }
        let full = at(&selection.root, &path);
        if selection.source.contains(&at(&full, "SKILL.md")) {
            resolved.push(path);
            continue;
        }
        let prefix = format!("{full}/");
        let mut children = Vec::new();
        for candidate in selection.source.paths() {
            let Some(child) = candidate
                .strip_prefix(&prefix)
                .and_then(|path| path.strip_suffix("/SKILL.md"))
            else {
                continue;
            };
            if !child.contains('/') {
                children.push(at(&path, child));
            }
        }
        if children.is_empty() {
            return Err(Error::Import(
                "declared skill collection is empty or missing",
            ));
        }
        resolved.extend(children);
    }
    Ok(resolved)
}

fn frontmatter(bytes: &[u8]) -> Result<Frontmatter, Error> {
    if bytes.len() > 262_144 {
        return Err(Error::ResourceLimit);
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Import("skill must be UTF-8"))?
        .replace("\r\n", "\n");
    let text = text
        .strip_prefix("---\n")
        .ok_or(Error::Import("skill requires YAML frontmatter"))?;
    let yaml = text
        .split_once("\n---\n")
        .map(|(yaml, _)| yaml)
        .or_else(|| text.strip_suffix("\n---"))
        .ok_or(Error::Import("unterminated skill frontmatter"))?;
    yaml_serde::from_str(yaml)
        .map_err(|_| Error::Import("invalid or unsupported skill frontmatter"))
}

fn add_mcp(
    selection: &Selection,
    components: &mut Vec<Value>,
    selected: &mut Vec<String>,
) -> Result<(), Error> {
    let default = at(&selection.root, ".mcp.json");
    let config = match &selection.metadata.mcp_servers {
        Some(Value::String(path)) => {
            let path = at(&selection.root, &normalize_root(path)?);
            selected.push(path.clone());
            serde_json::from_slice(&selection.source.read(&path)?)?
        }
        Some(Value::Object(servers)) => json!({"mcpServers":servers}),
        Some(_) => {
            return Err(Error::Import(
                "MCP declarations must be a path or configuration object",
            ));
        }
        None if selection.source.contains(&default) => {
            selected.push(default.clone());
            serde_json::from_slice(&selection.source.read(&default)?)?
        }
        None => return Ok(()),
    };
    let config: McpFile = serde_json::from_value(config)?;
    for (id, server) in config.servers {
        if server
            .transport
            .as_deref()
            .is_some_and(|kind| kind != "http")
        {
            return Err(Error::Import(
                "only remote HTTP MCP declarations are supported",
            ));
        }
        components.push(json!({"kind":"remote_mcp", "id":id, "url":server.url}));
    }
    Ok(())
}

fn copy_directory(
    selection: &Selection,
    path: &str,
    files: &mut BTreeMap<String, Resource>,
) -> Result<(), Error> {
    let prefix = format!("{}/", at(&selection.root, path));
    let paths: Vec<_> = selection
        .source
        .paths()
        .filter(|name| name.starts_with(&prefix))
        .collect();
    if paths.is_empty() {
        return Err(Error::Import("declared directory is empty or absent"));
    }
    for source_path in paths {
        let path = strip_root(&selection.root, source_path)
            .ok_or(Error::Import("resource is outside plugin root"))?;
        relative_path(path)?;
        if files.contains_key(path) {
            return Err(Error::Import("overlapping resource declarations"));
        }
        files.insert(
            path.into(),
            Resource {
                data: selection.source.read(source_path)?,
                executable: selection.source.executable(source_path),
            },
        );
        check_resources(files)?;
    }
    Ok(())
}

fn add_supporting_files(
    selection: &Selection,
    files: &mut BTreeMap<String, Resource>,
    selected: &mut Vec<String>,
) -> Result<(), Error> {
    for directory in ["assets", "references", "scripts"] {
        let full = at(&selection.root, directory);
        if selection
            .source
            .paths()
            .any(|path| path.starts_with(&format!("{full}/")))
        {
            copy_directory(selection, directory, files)?;
            selected.push(full);
        }
    }
    for path in selection.source.paths() {
        let Some(relative) = strip_root(&selection.root, path) else {
            continue;
        };
        if relative.contains('/') {
            continue;
        }
        let stem = relative
            .split('.')
            .next()
            .unwrap_or_default()
            .to_uppercase();
        if matches!(stem.as_str(), "LICENSE" | "LICENCE" | "NOTICE" | "COPYING") {
            relative_path(relative)?;
            files.insert(
                relative.into(),
                Resource {
                    data: selection.source.read(path)?,
                    executable: false,
                },
            );
            check_resources(files)?;
            selected.push(path.into());
        }
    }
    Ok(())
}

pub(crate) fn check_resources(files: &BTreeMap<String, Resource>) -> Result<(), Error> {
    if files.len() > 4096
        || files.values().map(|file| file.data.len()).sum::<usize>() > 64 * 1024 * 1024
    {
        return Err(Error::ResourceLimit);
    }
    let mut names = BTreeMap::new();
    for path in files.keys() {
        let mut prefix = String::new();
        for segment in path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            let key = portable_key(&prefix);
            if matches!(key.as_str(), ".CLUSTER-PLUGIN" | ".GIT") {
                return Err(Error::Import(
                    "imported resource occupies reserved metadata directory",
                ));
            }
            if let Some(previous) = names.insert(key, prefix.clone())
                && previous != prefix
            {
                return Err(Error::Import("portable resource paths collide"));
            }
        }
    }
    Ok(())
}

fn strip_root<'a>(root: &str, path: &'a str) -> Option<&'a str> {
    if root.is_empty() {
        Some(path)
    } else {
        path.strip_prefix(root)?.strip_prefix('/')
    }
}
