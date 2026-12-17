"""CLI contract and critical failure-detection tests for scripts/check-site.py."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from site_test_support import (
    ROOT,
    check_site,
    replace_text,
    stage_workspace,
    zola_build,
)


class SiteVerification(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.built_root = stage_workspace(cls.enterClassContext, include_verifier=True)
        zola_build(cls.built_root)

    def clone_built(self):
        copy = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="portfolio-verify-")))
        for item in ("content", "public", "static"):
            shutil.copytree(self.built_root / item, copy / item, copy_function=shutil.copyfile)
        shutil.copyfile(self.built_root / "config.toml", copy / "config.toml")
        return copy

    def test_cli_content_only_and_external_site_flags(self):
        source_only = stage_workspace(self.enterContext, include_verifier=True)
        script = str(source_only / "scripts/check-site.py")
        cmd = [sys.executable, "-S", "-B", "-X", "utf8", script]

        ok = subprocess.run([*cmd, "--content-only"], cwd=source_only, capture_output=True, text=True, encoding="utf-8", timeout=30)
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)

        no_zola = subprocess.run([*cmd, "--content-only"], cwd=source_only, env={"PATH": ""}, capture_output=True, text=True, encoding="utf-8", timeout=30)
        self.assertEqual(no_zola.returncode, 1)
        self.assertIn("Cannot establish local Zola", no_zola.stderr)

        replace_text(source_only, "content/about.md", 'social_ids = ["email",', 'social_ids = ["missing",')
        bad_ref = subprocess.run([*cmd, "--content-only"], cwd=source_only, capture_output=True, text=True, encoding="utf-8", timeout=30)
        self.assertEqual(bad_ref.returncode, 1)
        self.assertIn("references missing contact missing", bad_ref.stderr)

        unrelated_cwd = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="portfolio-cwd-")))
        external = subprocess.run(
            [sys.executable, "-S", "-B", "-X", "utf8", str(ROOT / "scripts/check-site.py"), "--site", str(self.built_root / "public")],
            cwd=unrelated_cwd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=30,
        )
        self.assertEqual(external.returncode, 0, external.stdout + external.stderr)

    def test_rejects_unexpected_routes_and_retired_github_artifacts(self):
        copy = self.clone_built()
        (copy / "public/stray").mkdir()
        (copy / "public/stray/index.html").write_text("<html></html>", encoding="utf-8", newline="\n")
        replace_text(copy, "public/index.html", '<main class="main" id="main">', '<main class="main" id="main"><section id="github"></section>')
        joined = "\n".join(check_site.verify(copy, copy / "public"))
        self.assertIn("Unexpected route: stray/index.html", joined)
        self.assertIn("Retired GitHub section", joined)

    def test_rejects_broken_links_duplicate_ids_and_missing_css(self):
        copy = self.clone_built()
        replace_text(
            copy,
            "public/index.html",
            '<a class="hand-link seam-note" href="#experience">',
            '<a href="/missing-page.html">x</a><a href="">y</a><span id="contact"></span><a class="hand-link seam-note" href="#nonexistent">',
        )
        (copy / "public/portfolio.css").unlink()
        errors = check_site.verify(copy, copy / "public")
        joined = "\n".join(errors)
        self.assertIn("missing local target: /missing-page.html", joined)
        self.assertIn("empty href on a", joined)
        self.assertIn("missing fragment: #nonexistent", joined)
        self.assertIn("duplicate ID #contact", joined)
        self.assertIn("Missing compiled portfolio.css", joined)
        self.assertFalse(any("search coverage differs" in err for err in errors), errors)

    def test_rejects_invalid_sources_bad_metadata_and_missing_search_text(self):
        copy = self.clone_built()
        replace_text(copy, "content/about.md", "+++", "")
        replace_text(copy, "content/projects/bown.md", "weight = 1", 'weight = "bad"')
        replace_text(copy, "public/projects/bown/index.html", '<meta property="og:url"', '<meta property="og:broken"')
        replace_text(copy, "public/research/claimledger/index.html", "Claim-level memory decomposition", "Altered bullet missing from search")
        errors = check_site.verify(copy, copy / "public")
        joined = "\n".join(errors)
        self.assertIn("content/about.md: required +++ TOML front matter is missing or unclosed", joined)
        self.assertIn("content/projects/bown.md.weight: expected int", joined)
        self.assertIn("/projects/bown/: incorrect og:url metadata", joined)
        self.assertIn("Search omits published text from /research/claimledger/", joined)


if __name__ == "__main__":
    unittest.main()
