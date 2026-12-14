use std::{env, fs, path::Path, process::ExitCode};

use cluster_plugins::acquisition::{ImportRequest, import_claude, import_native};
use cluster_plugins::{Manifest, Package};

#[derive(Debug, thiserror::Error)]
enum CommandError {
    #[error(
        "usage: cluster-plugin verify-catalog INDEX SHA256 | import-first-party COMMIT ROOT STORE | validate ROOT | schema (--write|--check) FILE | import-claude SOURCE COMMIT PLUGIN PUBLISHER STORE | import-native SOURCE COMMIT ROOT STORE"
    )]
    Usage,
    #[error(transparent)]
    Package(#[from] cluster_plugins::Error),
    #[error("schema file operation failed")]
    Io(#[from] std::io::Error),
    #[error("schema serialization failed")]
    Schema(#[from] serde_json::Error),
    #[error("generated schema is stale; run make schema")]
    StaleSchema,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), CommandError> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, path, digest] if command == "verify-catalog" => {
            cluster_plugins::catalog::verify(
                Path::new(path),
                digest.to_str().ok_or(CommandError::Usage)?,
            )?;
            Ok(())
        }
        [command, commit, root, store] if command == "import-first-party" => {
            let imported = cluster_plugins::acquisition::import_first_party(
                commit.to_str().ok_or(CommandError::Usage)?,
                root.to_str().ok_or(CommandError::Usage)?,
                Path::new(store),
            )?;
            println!("{}", imported.root.display());
            Ok(())
        }
        [command, source, commit, root, store] if command == "import-native" => {
            let imported = import_native(
                source.to_str().ok_or(CommandError::Usage)?,
                commit.to_str().ok_or(CommandError::Usage)?,
                root.to_str().ok_or(CommandError::Usage)?,
                Path::new(store),
            )?;
            println!(
                "{}",
                serde_json::json!({"root":imported.root, "sha256":imported.digest})
            );
            Ok(())
        }
        [command, source, commit, plugin, publisher, store] if command == "import-claude" => {
            let request = ImportRequest {
                source: source.to_str().ok_or(CommandError::Usage)?.into(),
                commit: commit.to_str().ok_or(CommandError::Usage)?.into(),
                plugin: plugin.to_str().ok_or(CommandError::Usage)?.into(),
                publisher: publisher.to_str().ok_or(CommandError::Usage)?.into(),
            };
            let imported = import_claude(&request, Path::new(store))?;
            println!(
                "{}",
                serde_json::json!({"root":imported.root, "sha256":imported.digest})
            );
            Ok(())
        }
        [command, root] if command == "validate" => {
            let package = Package::open(Path::new(root))?;
            println!(
                "{}: valid ({} components, {} skill bundles)",
                package.manifest.id.as_str(),
                package.manifest.components.len(),
                package.skills.len()
            );
            Ok(())
        }
        [command, mode, file]
            if command == "schema" && (mode == "--write" || mode == "--check") =>
        {
            let schema = schemars::schema_for!(Manifest);
            let generated = format!("{}\n", serde_json::to_string_pretty(&schema)?);
            if mode == "--write" {
                fs::write(file, generated)?;
            } else if fs::read_to_string(file)? != generated {
                return Err(CommandError::StaleSchema);
            }
            Ok(())
        }
        _ => Err(CommandError::Usage),
    }
}
