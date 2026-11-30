"""Check the installable archive from the perspective of both marketplace clients."""
import json
import tarfile
from pathlib import Path

with tarfile.open("target/clusterbase-marketplace.tar.gz") as archive:
    def read(path):
        return archive.extractfile(f"./{path}").read()

    packages = json.loads(Path("marketplace.json").read_text())
    codex = json.loads(read(".agents/plugins/marketplace.json"))["plugins"]
    claude = json.loads(read(".claude-plugin/marketplace.json"))["plugins"]
    assert [p["name"] for p in codex] == [p["name"] for p in claude] == list(packages)
    for entry, other in zip(codex, claude):
        name = entry["name"]
        root = Path("plugins") / name
        canonical = json.loads((root / ".cluster-plugin/plugin.json").read_text())
        assert entry["source"]["path"] == other["source"] == f"./{root}"
        assert entry["category"] == packages[name]
        for client in ("codex", "claude"):
            plugin = json.loads(read(root / f".{client}-plugin/plugin.json"))
            assert (plugin["name"], plugin["version"]) == (name, canonical["version"])
        for component in canonical["components"]:
            if component["kind"] == "skill":
                skill = root / component["path"] / "SKILL.md"
                assert read(skill) == skill.read_bytes(), skill
        for name in canonical.get("commands", []):
            command = root / "commands" / f"{name}.md"
            assert read(command) == command.read_bytes(), command
