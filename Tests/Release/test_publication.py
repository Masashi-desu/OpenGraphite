"""Test the two publication decisions without a remote, a release or network access."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest


SCRIPTS = Path(__file__).resolve().parents[2] / "Scripts/release/github"


class AppReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.env = dict(PATH=os.environ["PATH"], HOME=temp.name, GIT_CONFIG_NOSYSTEM="1",
                        GITHUB_OUTPUT=str(self.root / "output"))
        self.git("init", "-q")
        self.git("config", "user.name", "Release test")
        self.git("config", "user.email", "test@example.invalid")
        self.base = self.commit()

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, env=self.env, text=True).strip()

    def commit(self, version="0.1.0", build=1, note=""):
        (self.root / "project.yml").write_text(
            f"MARKETING_VERSION: {version}\nCURRENT_PROJECT_VERSION: {build}\n# {note}\n", encoding="utf-8")
        self.git("add", "project.yml")
        self.git("commit", "-qm", "Project settings")
        return self.git("rev-parse", "HEAD")

    def check(self, head, *, strict=False, expected=None, ok=True):
        output = self.root / "output"
        output.write_bytes(b"")
        options = [] if strict else ["--allow-unchanged-version"]
        cmd = [SCRIPTS / "check_release_branch_policy.sh", *options, self.base, head]
        result = subprocess.run(cmd, cwd=self.root, env=dict(self.env, REQUIRE_HEAD_REF=expected or head),
                                text=True, capture_output=True)
        self.assertEqual(result.returncode == 0, ok, result.stderr or result.stdout)
        return dict(line.split("=", 1) for line in output.read_text(encoding="utf-8").splitlines())

    def test_source_promotion_does_not_create_an_app_release(self):
        # Given a project change with identical app version and build number.
        head = self.commit(note="new website")
        # When promoting it to main or explicitly preparing a DMG.
        promotion = self.check(head)
        strict = self.check(head, strict=True, ok=False)
        # Then only the promotion succeeds and neither operation emits a tag.
        self.assertEqual(promotion, {"release_required": "false"})
        self.assertEqual(strict, {})

    def test_new_build_still_requires_tag_release_and_dmg(self):
        # Given one version transition and a follow-up website change.
        self.commit("0.1.1", 2)
        head = self.commit("0.1.1", 2, "new website")
        # When checking the exact same promotion in both modes.
        promotion = self.check(head)
        # Then the existing release checks receive the tag and the final commit.
        self.assertEqual(promotion, self.check(head, strict=True))
        self.assertEqual(promotion["release_required"], "true")
        self.assertEqual(promotion["tag"], "v0.1.1(2)")
        self.assertEqual(promotion["head_sha"], head)

    def test_invalid_history_never_skips_release_checks(self):
        # Given a dev tip, a different branch and multiple version transitions.
        dev = self.commit(note="dev")
        self.git("checkout", "-q", "--detach", self.base)
        other = self.commit(note="other")
        self.base = dev
        # When a push diverges, targets a stale tip, changes only the version,
        # skips a build, reverts the version or includes multiple transitions.
        self.git("checkout", "-q", "--detach", dev)
        stale = self.commit(note="stale")
        version = self.commit("0.2.0")
        skipped = self.commit(build=3)
        reverted = self.commit()
        multiple = self.commit(build=2)
        # Then none of them can produce release_required=false.
        self.assertEqual(self.check(stale, expected=multiple, ok=False), {})
        for head in (other, dev, version, skipped, reverted, multiple):
            with self.subTest(head=head):
                self.assertEqual(self.check(head, ok=False), {})


class PagesTests(unittest.TestCase):
    def test_only_initial_or_changed_sites_need_deployment(self):
        # Given the local manifest and a stand-in for the HTTPS response.
        with TemporaryDirectory() as temp:
            site = Path(temp)
            (site / "site.sha256").write_bytes(b"abc  index.html\n")
            curl = site / "curl"
            curl.write_text("""#!/bin/sh
set -eu
while [ "$1" != "--output" ]; do shift; done
printf '%s' "$BODY" > "$2"
printf '%s' "$STATUS"
exit "$RESULT"
""", encoding="utf-8")
            curl.chmod(0o755)
            for status, body, result, output in [
                (404, "", 0, "changed=true"),
                (200, "abc  index.html\n", 0, "changed=false"),
                (200, "def  index.html\n", 0, "changed=true"),
                (200, "abc  index.html\ndef  removed.css\n", 0, "changed=true"),
                (403, "", 0, ""), (503, "", 0, ""), (0, "", 28, ""),
            ]:
                # When checking first publication, a match, edits, deletion or an outage.
                with self.subTest(status=status, body=body):
                    env = dict(os.environ, PATH=temp + os.pathsep + os.environ["PATH"],
                               BODY=body, STATUS=str(status), RESULT=str(result))
                    proc = subprocess.run([SCRIPTS / "check_pages.sh", site, "https://example.invalid/project/"],
                                          env=env, capture_output=True, text=True)
                    # Then only a definitive answer may authorize or skip a deployment.
                    self.assertEqual(proc.returncode == 0, bool(output), proc.stderr)
                    self.assertEqual(proc.stdout.strip(), output)
