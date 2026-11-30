use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Author {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Informational metadata is accepted; unmodeled executable surfaces fail closed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metadata {
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub author: Option<Author>,
    pub license: Option<String>,
    pub skills: Option<Value>,
    #[serde(rename = "mcpServers")]
    pub mcp_servers: Option<Value>,
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
    #[serde(rename = "homepage")]
    pub _homepage: Option<String>,
    #[serde(rename = "repository")]
    pub _repository: Option<String>,
    #[serde(rename = "keywords")]
    pub _keywords: Option<Vec<String>>,
    #[serde(rename = "category")]
    pub _category: Option<String>,
    #[serde(rename = "tags")]
    pub _tags: Option<Vec<String>>,
}

impl Metadata {
    pub fn merge(mut self, entry: Self) -> Result<Self, Error> {
        if self.name != entry.name {
            return Err(Error::Import("catalog and plugin names differ"));
        }
        merge_components(&mut self.skills, entry.skills)?;
        merge_components(&mut self.mcp_servers, entry.mcp_servers)?;
        self.version = self.version.or(entry.version);
        self.description = self.description.or(entry.description);
        self.author = self.author.or(entry.author);
        self.license = self.license.or(entry.license);
        self.display_name = self.display_name.or(entry.display_name);
        Ok(self)
    }
}

fn merge_components(target: &mut Option<Value>, entry: Option<Value>) -> Result<(), Error> {
    if let (Some(a), Some(b)) = (target.as_ref(), entry.as_ref())
        && a != b
    {
        return Err(Error::Import(
            "conflicting catalog and manifest component declarations",
        ));
    }
    if target.is_none() {
        *target = entry;
    }
    Ok(())
}
