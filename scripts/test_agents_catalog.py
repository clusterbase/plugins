import json
import contextlib
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from agents_catalog import build, run, verify


class Catalog(unittest.TestCase):
    def test_upgrade_and_tampering(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source"
            source.mkdir()
            release = root / "release"
            release.mkdir()
            for name in ["deep-research", "cluster-apps"]:
                shutil.copytree(Path("plugins") / name, source / "plugins" / name)
            (source / "catalog").mkdir()
            with contextlib.chdir(source):
                run("git", "init", "-q")
                self.upgrade(release)

    def upgrade(self, release):
        def publish(names):
            declarations = [dict(package=name, default_install=True) for name in names]
            Path("catalog/agents.json").write_text(json.dumps(declarations))
            run("git", "add", "catalog", "plugins")
            run("git", "-c", "user.name=Test", "-c", "user.email=test@example.org",
                "commit", "-qm", "fixture")
            return build(release, run("git", "rev-parse", "HEAD"))

        first = publish(["deep-research"])
        skill = Path("plugins/deep-research/skills/deep-research/SKILL.md")
        skill.write_text(skill.read_text() + "\nUpdated instructions\n")
        second = publish(["deep-research", "cluster-apps"])
        self.assertNotEqual(first, second)
        self.assertEqual(second, build(release, run("git", "rev-parse", "HEAD")))
        path = release / "catalog.json"
        index = json.loads(path.read_bytes())
        entries = index["packages"]
        self.assertEqual(sum(p["listed"] for p in entries), 2)
        old, = [p for p in entries if not p["listed"]]
        self.assertFalse(old["default_install"])
        self.assertEqual(old["id"], "cluster/deep-research")
        for invalid in [entries + [old], [dict(old, default_install=True)],
                        [dict(old, id="cluster/wrong")], [dict(old, revision="../")],
                        [dict(p, listed=True) for p in entries]]:
            path.write_text(json.dumps(dict(index, packages=invalid)))
            with self.assertRaises(subprocess.CalledProcessError):
                verify(release)
        path.write_text(json.dumps(index))
        resource = release / "packages" / old["revision"] / skill.relative_to("plugins/deep-research")
        resource.write_text("altered")
        with self.assertRaises(subprocess.CalledProcessError):
            verify(release)
        resource.unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            verify(release)


if __name__ == "__main__":
    unittest.main()
