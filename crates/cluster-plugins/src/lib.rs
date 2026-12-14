//! Portable Cluster plugin packages. No credentials or execution live here.

pub mod acquisition;
pub mod catalog;
pub use cluster_plugin_resources as bundled;
mod claude;
mod error;
mod git_snapshot;
mod manifest;
mod package;
mod revision;
mod validation;

pub use error::Error;
pub use manifest::{Component, ComponentId, Manifest, Mention, PackageId, Skill};
pub use package::{Package, SkillBundle};

pub use revision::Revision;

pub use validation::relative_path as validate_resource_path;
