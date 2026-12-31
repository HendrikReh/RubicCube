"""What stops a release. No Apple account and no build required."""
from pathlib import Path
import plistlib
import tempfile
import unittest
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.app = self.root / "RubicCube.app"
        for folder in ("MacOS", "Resources"):
            (self.app / "Contents" / folder).mkdir(parents=True)
        for name in ("LICENSE", "THIRD_PARTY_NOTICES.txt"):
            (self.root / name).write_text(name)
            (self.app / "Contents/Resources" / name).write_text(name)
        self.binary = self.app / "Contents/MacOS/RubicCube"
        self.binary.write_bytes(b"1.2.3 (abc1234) ")
        (self.app / "Contents/Info.plist").write_bytes(plistlib.dumps(
            {"CFBundleShortVersionString": "1.2.3", "LSMinimumSystemVersion": "13.0"}))
        (self.root / "CHANGELOG.md").write_text("# Changelog\n\n## 1.2.3 · 2026-12-31\n")
        self.git = {"status": "", "tag": "v1.2.3"}
        self.built_for = "13.0"
        for p in (patch.object(release, "ROOT", self.root),
                  patch.object(release, "git", lambda command, *_: self.git[command]),
                  patch.object(release, "output", lambda *_: f"    minos {self.built_for}\n      sdk 27.3")):
            p.start()
            self.addCleanup(p.stop)

    def refused(self, reason, check, *args):
        with self.assertRaisesRegex(SystemExit, reason):
            check(*args)

    def test_a_complete_release_passes(self):
        release.check_checkout("1.2.3")
        release.check_app(self.app, "1.2.3", "abc1234")

    def test_the_checkout_must_be_the_tagged_commit(self):
        self.git["status"] = " M README.md"
        self.refused("changes in this checkout", release.check_checkout, "1.2.3")
        self.git = {"status": "", "tag": "v1.2.30"}
        self.refused("needs the tag v1.2.3", release.check_checkout, "1.2.3")

    def test_the_changelog_must_have_the_version(self):
        (self.root / "CHANGELOG.md").write_text("## Unreleased\n\n## 1.2.30 · 2026-12-31\n")
        self.refused("no dated section", release.check_checkout, "1.2.3")

    def test_the_app_must_be_the_right_one(self):
        self.refused("another version", release.check_app, self.app, "1.2.4", "abc1234")
        self.refused("not built from this commit", release.check_app, self.app, "1.2.3", "fff1234")
        self.binary.write_bytes(b"1.2.3 (abc1234 with changes)")
        self.refused("not built from this commit", release.check_app, self.app, "1.2.3", "abc1234")
        self.built_for = "27.0"
        self.refused("not built for macOS 13.0", release.check_app, self.app, "1.2.3", "abc1234")

    def test_no_development_tools(self):
        for name in release.DEVELOPMENT:
            self.binary.write_bytes(b"1.2.3 (abc1234) " + name)
            self.refused("development tools", release.check_app, self.app, "1.2.3", "abc1234")

    def test_no_folders_of_this_mac(self):
        self.binary.write_bytes(b"1.2.3 (abc1234) " + bytes(Path.home() / ".cargo/registry/src/lib.rs"))
        self.refused("folders of this Mac", release.check_app, self.app, "1.2.3", "abc1234")

    def test_the_licences_must_be_inside(self):
        (self.root / "LICENSE").write_text("newer")
        self.refused("another LICENSE", release.check_app, self.app, "1.2.3", "abc1234")


if __name__ == "__main__":
    unittest.main()
