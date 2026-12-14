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


def verify(root, digest):
    run(TOOL, "verify-catalog", root / "catalog.json", digest)


def verify_previous(root):
    tags = run("git", "tag", "--points-at", "HEAD", "--list", "agents-*", cwd=root).splitlines()
    if len(tags) != 1 or not re.fullmatch("agents-[a-f0-9]{64}", tags[0]):
        raise ValueError("previous release must have one digest tag")
    verify(root, tags[0].removeprefix("agents-"))


def build(root, commit):
    packages = root / "packages"
    packages.mkdir(exist_ok=True)
    entries = {}
    for path in sorted(packages.iterdir()):
        manifest = json.loads((path / ".cluster-plugin/plugin.json").read_bytes())
        entries[path.name] = dict(id=manifest["id"], revision=path.name,
                                  listed=False, default_install=False)
    declarations = json.loads(run("git", "show", f"{commit}:catalog/agents.json"))
    if not isinstance(declarations, list):
        raise ValueError("catalog declarations must be a JSON array")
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
    data = (json.dumps(index, indent=2) + "\n").encode()
    (root / "catalog.json").write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()
    verify(root, digest)
    return digest


def publish():
    if run("git", "status", "--porcelain") or run("git", "rev-parse", "--is-shallow-repository") != "false":
        raise ValueError("publish from a clean full checkout")
    commit = run("git", "rev-parse", "HEAD")
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        remote = run("git", "remote", "get-url", "origin")
        run("git", "clone", "--single-branch", "-b", "agents-catalog", remote, root)
        verify_previous(root)
        digest = build(root, commit)
        run("git", "add", "--force", "catalog.json", "packages", cwd=root)
        if run("git", "diff", "--cached", "--name-only", cwd=root):
            run("git", "commit", "-m", f"Release Agents catalog {commit}", cwd=root)
            # Check the exact tree consumers receive after Git ignores and filters.
            with tempfile.TemporaryDirectory() as candidate:
                run("git", "clone", "--quiet", "--no-local", "--depth=1", root, candidate)
                verify(Path(candidate), digest)
            run("git", "push", "--atomic", "origin", "HEAD:refs/heads/agents-catalog",
                f"HEAD:refs/tags/agents-{digest}", cwd=root)
        print(digest)


if __name__ == "__main__":
    publish()
