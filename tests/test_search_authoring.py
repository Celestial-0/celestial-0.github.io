"""Search coverage, XSS JSON escaping, and canonical contact propagation."""

import unittest
from urllib.parse import urlsplit

from site_test_support import (
    append_text,
    parse_nodes,
    replace_text,
    search_records,
    stage_workspace,
    zola_build,
)


class SearchAndAuthoringContracts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = stage_workspace(cls.enterClassContext)
        cls.xss_title = "Literal </script><script>example</script>"
        replace_text(cls.root, "content/_index.md", 'title = "Yash Kumar Singh · Software Engineer"', f'title = "{cls.xss_title}"')
        replace_text(cls.root, "content/contact.md", 'address = "https://github.com/Celestial-0"', 'address = "https://example.invalid/profile"')

        cls.detail_sentinels = (
            ("projects/bown", "quartz telemetry checksum sentinel"),
            ("research/claimledger", "cobalt provenance evidence sentinel"),
        )
        for route, phrase in cls.detail_sentinels:
            append_text(cls.root, f"content/{route}.md", f"\n\n[Read notes](#implementation-note)\n\n<!-- more -->\n\n### Implementation note\n\n{phrase}.\n")

        zola_build(cls.root)
        cls.home = parse_nodes(cls.root)
        cls.records = search_records(cls.home)

    def test_search_covers_sections_and_detail_only_text(self):
        urls = [r["url"] for r in self.records]
        self.assertEqual(len(urls), len(set(urls)))

        fragments = {urlsplit(u).fragment for u in urls if urlsplit(u).fragment}
        for expected_section in ("about", "texforge", "experience", "skills", "orchestration", "cstacked", "blogs", "background", "contact"):
            self.assertIn(expected_section, fragments)

        home_text = self.home[0].text()
        for route, phrase in self.detail_sentinels:
            self.assertNotIn(phrase, home_text)
            matches = [r for r in self.records if phrase in r["text"]]
            self.assertEqual([urlsplit(r["url"]).path for r in matches], [f"/{route}/"])
            self.assertIn(phrase, parse_nodes(self.root, route)[0].text())

    def test_embedded_json_escapes_closing_script_tags(self):
        self.assertTrue(any(r["title"] == self.xss_title for r in self.records))
        self.assertFalse(any(n.tag == "script" and not n.attrs for n in self.home))

    def test_canonical_github_destination_propagates_across_placements(self):
        menu = next(n for n in self.home if n.attrs.get("id") == "site-menu")
        contact = next(n for n in self.home if n.attrs.get("id") == "contact")
        placements = (
            ("GitHub ↗", list(menu.walk()), lambda t: t == "GitHub ↗"),
            ("GitHub", self.home, lambda t: t == "GitHub"),
            ("all repositories", self.home, lambda t: t == "all repositories"),
            ("contact GitHub", list(contact.walk()), lambda t: t.startswith("GitHub")),
        )
        for name, scope, matcher in placements:
            links = [n for n in scope if n.tag == "a" and matcher(n.text()) and n.attrs.get("href", "").startswith("https://")]
            self.assertTrue(links, name)
            self.assertTrue(all(n.attrs["href"] == "https://example.invalid/profile" for n in links), name)


if __name__ == "__main__":
    unittest.main()
