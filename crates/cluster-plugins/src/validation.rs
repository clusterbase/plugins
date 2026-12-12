use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

use crate::{Component, Error, Manifest};

fn invalid(field: &'static str, reason: &'static str) -> Error {
    Error::Invalid { field, reason }
}

pub(crate) fn validate(manifest: &Manifest) -> Result<(), Error> {
    if manifest.schema_version != 1 {
        return Err(invalid("schema_version", "only version 1 is supported"));
    }
    let Some((publisher, name)) = manifest.id.as_str().split_once('/') else {
        return Err(invalid("id", "expected publisher/name"));
    };
    slug("id", publisher)?;
    slug("id", name)?;
    text("version", &manifest.version, 64)?;
    text("display_name", &manifest.display_name, 120)?;
    text("description", &manifest.description, 4096)?;
    for (field, value) in [("author", &manifest.author), ("license", &manifest.license)] {
        if let Some(value) = value {
            text(field, value, 256)?;
        }
    }
    if let Some(icon) = &manifest.icon {
        relative_path(icon)?;
        if !icon.ends_with(".png") {
            return Err(invalid("icon", "expected a package-relative PNG path"));
        }
    }
    if !(1..=256).contains(&manifest.components.len()) {
        return Err(invalid("components", "expected 1 to 256 components"));
    }
    let mut ids = BTreeSet::new();
    if manifest.commands.len() > 256 {
        return Err(invalid("commands", "expected at most 256 commands"));
    }
    for command in &manifest.commands {
        slug("commands", command.as_str())?;
        if !ids.insert(command) {
            return Err(invalid("commands", "duplicate command identity"));
        }
    }
    let mut skill_paths = BTreeSet::new();
    for component in &manifest.components {
        slug("components.id", component.id().as_str())?;
        if !ids.insert(component.id()) {
            return Err(invalid("components.id", "duplicate component identity"));
        }
        validate_component(component, &mut skill_paths)?;
    }
    Ok(())
}

fn validate_component(
    component: &Component,
    skill_paths: &mut BTreeSet<String>,
) -> Result<(), Error> {
    match component {
        Component::Skill(skill) => {
            relative_path(&skill.path)?;
            text("components.description", &skill.description, 1024)?;
            if let Some(row) = &skill.mention {
                text("mention.display_name", &row.display_name, 64)?;
                text("mention.description", &row.description, 120)?;
                relative_path(&row.icon)?;
                if !row.icon.ends_with(".png") {
                    return Err(invalid(
                        "mention.icon",
                        "expected a skill-relative PNG path",
                    ));
                }
                if row.brand_color.len() != 7
                    || !row.brand_color.starts_with('#')
                    || !row
                        .brand_color
                        .bytes()
                        .skip(1)
                        .all(|b| b.is_ascii_hexdigit())
                {
                    return Err(invalid("mention.brand_color", "expected #RRGGBB"));
                }
                if row.aliases.len() > 16 {
                    return Err(invalid("mention.aliases", "expected at most 16 aliases"));
                }
                for alias in &row.aliases {
                    text("mention.aliases", alias, 64)?;
                }
            }
            let path = portable_key(&skill.path);
            if skill_paths.iter().any(|other| paths_overlap(&path, other)) {
                return Err(invalid(
                    "components.path",
                    "duplicate, aliased, or overlapping skill directory",
                ));
            }
            skill_paths.insert(path);
        }
        Component::ManagedConnector { service_id, .. } => {
            slug("components.service_id", service_id.as_str())?;
        }
        Component::RemoteMcp { url, .. } => validate_url(url)?,
    }
    Ok(())
}

fn paths_overlap(a: &str, b: &str) -> bool {
    a == b
        || a.strip_prefix(b)
            .is_some_and(|suffix| suffix.starts_with('/'))
        || b.strip_prefix(a)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn text(field: &'static str, value: &str, max: usize) -> Result<(), Error> {
    if value.trim().is_empty() || value.chars().count() > max || value.contains('\0') {
        return Err(invalid(field, "empty, too long, or contains NUL"));
    }
    Ok(())
}

pub(crate) fn slug(field: &'static str, value: &str) -> Result<(), Error> {
    let alphanumeric = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if value.is_empty()
        || value.len() > 64
        || value.starts_with('-')
        || value.ends_with('-')
        || !value.bytes().all(|byte| alphanumeric(byte) || byte == b'-')
    {
        return Err(invalid(
            field,
            "expected lowercase alphanumeric/hyphen slug, 1 to 64 bytes",
        ));
    }
    Ok(())
}

/// Portable lexical validation, including Windows separators on Unix hosts.
/// Validate a portable package resource path before creating or reading files.
pub fn relative_path(path: &str) -> Result<(), Error> {
    if path.is_empty()
        || path.len() > 512
        || path.chars().any(|ch| {
            ch.is_control() || matches!(ch, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
        || path.split('/').any(invalid_segment)
    {
        return Err(invalid(
            "resource_path",
            "expected a normalized relative path without traversal",
        ));
    }
    Ok(())
}

fn invalid_segment(part: &str) -> bool {
    if part.is_empty() || part.ends_with(['.', ' ']) {
        return true;
    }
    let stem = part.split('.').next().unwrap_or_default().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    stem.strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

/// Conservative collision key for case-insensitive and Unicode-normalizing filesystems.
pub(crate) fn portable_key(path: &str) -> String {
    path.nfc().flat_map(char::to_uppercase).nfc().collect()
}

fn validate_url(value: &str) -> Result<(), Error> {
    let failure = || {
        invalid(
            "components.url",
            "expected HTTPS URL without credentials, query, or fragment",
        )
    };
    if value.len() > 2048
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == '\\')
    {
        return Err(failure());
    }
    let url = url::Url::parse(value).map_err(|_| failure())?;
    if !value.starts_with("https://")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || value.contains('@')
    {
        return Err(failure());
    }
    // DNS/IP reachability and OAuth policy remain the connecting runtime's responsibility.
    Ok(())
}
