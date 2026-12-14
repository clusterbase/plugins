"""Publish a verified Agents release on a fast-forward-only artifact branch."""
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

TOOL = Path("target/debug/cluster-plugin").resolve()


def run(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def verify(root):
    index = root / "catalog.json"
    digest = hashlib.sha256(index.read_bytes()).hexdigest()
    run(TOOL, "verify-catalog", index, digest)
    return digest


def build(root, commit):
    packages = root / "packages"
    packages.mkdir(exist_ok=True)
    entries = {}
    for path in sorted(packages.iterdir()):
        manifest = json.loads((path / ".cluster-plugin/plugin.json").read_bytes())
        entries[path.name] = dict(id=manifest["id"], revision=path.name,
                                  listed=False, default_install=False)
    declarations = json.loads(run("git", "show", f"{commit}:catalog/agents.json"))
    seen = set()
    for spec in declarations:
        name = spec["package"]
        if (set(spec) != {"package", "default_install"} or name in seen
                or not re.fullmatch("[a-z0-9-]+", name)
                or not isinstance(spec["default_install"], bool)):
            raise ValueError("invalid or duplicate package declaration")
        seen.add(name)
        path = f"plugins/{name}"
        # Pin to the last change of this package, independent of other releases.
        source = run("git", "log", "-1", "--format=%H", commit, "--", path)
        with tempfile.TemporaryDirectory() as store:
            imported = Path(run(TOOL, "import-first-party", source, path, store))
            revision = imported.name
            if revision not in entries:
                shutil.move(imported, packages / revision)
            entries[revision] = dict(id=f"cluster/{name}", revision=revision,
                                     listed=True, default_install=spec["default_install"])
    index = dict(schema_version=1, source_commit=commit,
                 packages=[entries[key] for key in sorted(entries)])
    (root / "catalog.json").write_text(json.dumps(index, indent=2) + "\n")
    return verify(root)


def publish():
    if run("git", "status", "--porcelain") or run("git", "rev-parse", "--is-shallow-repository") != "false":
        raise ValueError("publish from a clean full checkout")
    commit = run("git", "rev-parse", "HEAD")
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        remote = run("git", "remote", "get-url", "origin")
        run("git", "clone", "--single-branch", "-b", "agents-catalog", remote, root)
        verify(root)
        digest = build(root, commit)
        run("git", "add", "catalog.json", "packages", cwd=root)
        if run("git", "diff", "--cached", "--name-only", cwd=root):
            run("git", "commit", "-m", f"Release Agents catalog {commit}", cwd=root)
            run("git", "push", "--atomic", "origin", "HEAD:refs/heads/agents-catalog",
                f"HEAD:refs/tags/agents-{digest}", cwd=root)
        print(digest)


if __name__ == "__main__":
    publish()
