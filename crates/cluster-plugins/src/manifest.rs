use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Error;

/// Publisher-qualified logical identity; never use directly as a provider tool name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct PackageId(
    #[schemars(regex(
        pattern = "^[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?/[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?$"
    ))]
    String,
);

/// A component's local identity within its package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ComponentId(#[schemars(regex(pattern = "^[a-z0-9]([a-z0-9-]{0,62}[a-z0-9])?$"))] String);

impl PackageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn qualify(&self, component: &ComponentId) -> String {
        format!("{}:{}", self.0, component.0)
    }
}

impl ComponentId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Canonical on-disk package manifest. Use `parse` at untrusted input boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: PackageId,
    /// Upstream release label, not necessarily SemVer; acquisition pins immutable content.
    #[schemars(length(min = 1, max = 64))]
    pub version: String,
    #[schemars(length(min = 1, max = 120))]
    pub display_name: String,
    #[schemars(length(min = 1, max = 4096))]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 256))]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 256))]
    pub license: Option<String>,
    /// Package-relative path to a square PNG displayed in catalog surfaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 512))]
    pub icon: Option<String>,
    #[schemars(length(min = 1, max = 256))]
    pub components: Vec<Component>,
    /// User-invoked Markdown commands under commands/<id>.md.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 256))]
    pub commands: Vec<ComponentId>,
}

/// Supported declarations only. A declaration does not grant execution permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Component {
    Skill(Skill),
    ManagedConnector {
        id: ComponentId,
        service_id: ComponentId,
    },
    RemoteMcp {
        id: ComponentId,
        #[schemars(
            length(min = 1, max = 2048),
            regex(pattern = "^https://[^?#@\\\\\\s]+$")
        )]
        url: String,
    },
}

/// An entire directory, including instructions and their supporting files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: ComponentId,
    /// Normalized relative directory path; semantic validation rejects traversal.
    #[schemars(length(min = 1, max = 512))]
    pub path: String,
    #[schemars(length(min = 1, max = 1024))]
    pub description: String,
    #[serde(default)]
    pub requires_workspace: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention: Option<Mention>,
}

/// Picker metadata for a skill. Artwork is relative to the skill directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mention {
    #[schemars(length(min = 1, max = 64))]
    pub display_name: String,
    #[schemars(length(min = 1, max = 120))]
    pub description: String,
    #[schemars(length(max = 16))]
    pub aliases: Vec<String>,
    #[schemars(length(min = 1, max = 512))]
    pub icon: String,
    #[schemars(regex(pattern = "^#[0-9a-fA-F]{6}$"))]
    pub brand_color: String,
}

impl Skill {
    pub fn icon_path(&self) -> Option<String> {
        Some(format!("{}/{}", self.path, self.mention.as_ref()?.icon))
    }
}

impl Component {
    pub fn id(&self) -> &ComponentId {
        match self {
            Self::Skill(skill) => &skill.id,
            Self::ManagedConnector { id, .. } | Self::RemoteMcp { id, .. } => id,
        }
    }
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, Error> {
        if json.len() > 262_144 {
            return Err(Error::Invalid {
                field: "manifest",
                reason: "exceeds 256 KiB",
            });
        }
        let manifest: Self = serde_json::from_str(json)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate programmatically constructed or directly deserialized manifests.
    pub fn validate(&self) -> Result<(), Error> {
        crate::validation::validate(self)
    }

    /// Stable resolution order, independent of manifest declaration order.
    pub fn ordered_components(&self) -> Vec<&Component> {
        let mut components: Vec<_> = self.components.iter().collect();
        components.sort_by_key(|component| component.id());
        components
    }
}
