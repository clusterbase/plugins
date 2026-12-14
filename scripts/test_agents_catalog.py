import contextlib
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from agents_catalog import build, publish, run, verify, verify_previous


class Catalog(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        source = self.root / "source"
        for name in ["deep-research", "cluster-apps"]:
            shutil.copytree(Path("plugins") / name, source / "plugins" / name)
        (source / "catalog").mkdir()
        self.enterContext(contextlib.chdir(source))
        self.enterContext(patch.dict(os.environ, GIT_AUTHOR_NAME="Test",
            GIT_AUTHOR_EMAIL="test@example.org", GIT_COMMITTER_NAME="Test",
            GIT_COMMITTER_EMAIL="test@example.org"))
        run("git", "init", "-q")
        self.release = self.root / "release"
        self.release.mkdir()

    def commit(self, declarations):
        Path("catalog/agents.json").write_text(json.dumps(declarations))
        run("git", "add", "catalog", "plugins")
        run("git", "commit", "-qm", "fixture")
        return run("git", "rev-parse", "HEAD")

    def test_publication_roundtrip_keeps_ignored_receipts(self):
        release = self.release
        declarations = [dict(package="deep-research", default_install=True)]
        first = build(release, self.commit(declarations))
        run("git", "init", "-q", "-b", "agents-catalog", cwd=release)
        run("git", "add", "catalog.json", "packages", cwd=release)
        run("git", "commit", "-qm", "first", cwd=release)
        run("git", "tag", f"agents-{first}", cwd=release)
        remote = self.root / "remote.git"
        run("git", "clone", "--bare", release, remote)
        run("git", "remote", "add", "origin", remote)
        Path("plugins/cluster-apps/.gitignore").write_text("provenance.json\n")
        self.commit(declarations + [dict(package="cluster-apps", default_install=False)])
        publish()
        checkout = self.root / "checkout"
        run("git", "clone", "--single-branch", "-b", "agents-catalog", remote, checkout)
        verify_previous(checkout)
        self.assertEqual(len(json.loads((checkout / "catalog.json").read_bytes())["packages"]), 2)
        (checkout / "catalog.json").write_text("{}")
        with self.assertRaises(subprocess.CalledProcessError):
            verify_previous(checkout)

    def test_invalid_empty_declarations_do_not_withdraw_packages(self):
        build(self.release, self.commit([dict(package="deep-research", default_install=True)]))
        for invalid in ({}, ""):
            with self.assertRaisesRegex(ValueError, "JSON array"):
                build(self.release, self.commit(invalid))
        build(self.release, self.commit([]))

    def test_upgrade_and_tampering(self):
        release = self.release

        def publish_fixture(names):
            declarations = [dict(package=name, default_install=True) for name in names]
            return build(release, self.commit(declarations))

        first = publish_fixture(["deep-research"])
        skill = Path("plugins/deep-research/skills/deep-research/SKILL.md")
        skill.write_text(skill.read_text() + "\nUpdated instructions\n")
        second = publish_fixture(["deep-research", "cluster-apps"])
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
                verify(release, hashlib.sha256(path.read_bytes()).hexdigest())
        path.write_text(json.dumps(index))
        resource = release / "packages" / old["revision"] / skill.relative_to("plugins/deep-research")
        resource.write_text("altered")
        with self.assertRaises(subprocess.CalledProcessError):
            verify(release, hashlib.sha256(path.read_bytes()).hexdigest())
        resource.unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            verify(release, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    unittest.main()
