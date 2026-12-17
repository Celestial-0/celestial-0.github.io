"""Authored body links resolve within their entry without hiding shared targets."""

import unittest

from site_test_support import (
    ORIGIN,
    append_text,
    id_counts,
    link_pairs,
    parse_nodes,
    replace_text,
    stage_workspace,
    zola_build,
)


HOMEPAGE_ONLY_TARGETS = (
    ("about", "about-body"),
    ("products", "texforge-body"),
    ("orchestration", "orchestration-body"),
    ("contact", "contact-body"),
    ("experience/iit-delhi", "iit-delhi-body"),
    ("writing/websockets", "websockets-body"),
)


class BodyAnchors(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = stage_workspace(cls.enterClassContext)

        fragment = (
            "## Main\n\n"
            "[Local notes](#main) · [Contact me](#contact) · [External notes](https://example.invalid/#main)\n\n"
            "### Nested notes\n\n[More notes](#nested-notes)\n\n"
            "## Main\n\n[Repeated notes](#main-1)\n\n"
        )
        replace_text(cls.root, "content/background.md", "**B.Tech, Computer Science & Engineering**", fragment + "**B.Tech, Computer Science & Engineering**")
        replace_text(cls.root, "content/orchestration.md", 'body = "Start with the goal', 'body = "' + fragment.replace("\n", "\\n") + "Start with the goal")
        replace_text(cls.root, "content/orchestration.md", 'cstacked_body = """\n', 'cstacked_body = """\n' + fragment)

        cross_links = []
        for path, prefix in HOMEPAGE_ONLY_TARGETS:
            append_text(cls.root, f"content/{path}.md", "\n\n## Evidence\n\nHomepage evidence.\n")
            cross_links.append(f"[{prefix}](@/{path}.md#evidence)")

        replace_text(
            cls.root,
            "content/background.md",
            "**B.Tech, Computer Science & Engineering**",
            f"{cross_links[0]} · [Compact Contact](@/contact.md#evidence)\n\n**B.Tech, Computer Science & Engineering**",
        )

        append_text(
            cls.root,
            "content/research/claimledger.md",
            "\n\n## Main\n\nExtra research paragraph. [Jump](#main)\n\n<!-- more -->\n\n"
            "## Evidence\n\nResearch evidence.\n\n[Project evidence](@/projects/bown.md#evidence)\n",
        )
        append_text(cls.root, "content/projects/codenotify.md", "\n\n## Evidence\n\nProject evidence.\n")

        replace_text(cls.root, "content/projects/bown.md", 'id = "bown"', 'id = "bown-identity"')
        append_text(
            cls.root,
            "content/projects/bown.md",
            "\n\n## Evidence\n\n"
            "[Research evidence](@/research/claimledger.md#evidence) · "
            "[Research page](@/research/claimledger.md) · "
            "[External evidence](https://example.invalid/research/claimledger/#evidence) · "
            + " · ".join(cross_links)
            + "\n\n## Contact\n\n"
            "[Local contact](#contact) · [Homepage contact](/#contact) · "
            "[Later notes](#later-notes) · [CodeNotify evidence](@/projects/codenotify.md#evidence)\n\n"
            "<!-- more -->\n\n### Later notes\n\nDetail-only section.\n",
        )

        zola_build(cls.root)
        cls.routes = {r: parse_nodes(cls.root, r) for r in ("", "projects", "projects/bown", "projects/codenotify", "research", "research/claimledger")}

    def test_compact_bodies_scope_repeated_headings_and_links(self):
        nodes = self.routes[""]
        ids = id_counts(nodes)
        self.assertTrue(all(count == 1 for count in ids.values()))
        for identity, prefix in (
            ("education-entry", "education-body"),
            ("agent-rule-frame", "agent-rule-frame-body"),
            ("cstacked", "cstacked-body"),
        ):
            with self.subTest(identity=identity):
                entry = next(n for n in nodes if n.attrs.get("id") == identity)
                links = link_pairs(entry.walk())
                for label, heading in (("Local notes", "main"), ("More notes", "nested-notes"), ("Repeated notes", "main-1")):
                    self.assertIn((label, f"#{prefix}-{heading}"), links)
                    self.assertEqual(ids[f"{prefix}-{heading}"], 1)
                self.assertIn(("Contact me", "#contact"), links)
                self.assertIn(("External notes", "https://example.invalid/#main"), links)

    def test_cross_entry_heading_links_and_research_main_resolve_across_presentations(self):
        for route in ("", "projects", "projects/bown"):
            links = link_pairs(self.routes[route])
            self.assertIn(("Research evidence", f"{ORIGIN}research/claimledger/#claimledger-body-evidence"), links)
            self.assertIn(("Research page", f"{ORIGIN}research/claimledger/"), links)
            self.assertIn(("External evidence", "https://example.invalid/research/claimledger/#evidence"), links)

        for route in ("", "research", "research/claimledger"):
            ids = id_counts(self.routes[route])
            self.assertEqual(ids["claimledger-body-main"], 1)
            self.assertTrue(all(count == 1 for count in ids.values()))

        self.assertIn("claimledger-body-evidence", id_counts(self.routes["research/claimledger"]))
        self.assertIn(("Project evidence", f"{ORIGIN}projects/bown/#bown-identity-body-evidence"), link_pairs(self.routes["research/claimledger"]))
        self.assertIn("bown-identity-body-evidence", id_counts(self.routes["projects/bown"]))

    def test_cross_entry_links_to_homepage_only_bodies_target_homepage(self):
        home_ids = id_counts(self.routes[""])
        for route in ("", "projects", "projects/bown"):
            links = link_pairs(self.routes[route])
            for _, prefix in HOMEPAGE_ONLY_TARGETS:
                self.assertIn((prefix, f"{ORIGIN}#{prefix}-evidence"), links)
                self.assertIn(f"{prefix}-evidence", home_ids)
        self.assertIn(("Compact Contact", f"{ORIGIN}#contact-body-evidence"), link_pairs(self.routes[""]))

    def test_reused_bodies_preserve_local_heading_precedence_and_detail_rewrites(self):
        for route in ("", "projects", "projects/bown"):
            with self.subTest(route=route):
                nodes = self.routes[route]
                links = link_pairs(nodes)
                self.assertIn(("Local contact", "#bown-identity-body-contact"), links)
                self.assertIn(("Homepage contact", "/#contact"), links)
                later = "#bown-identity-body-later-notes"
                self.assertIn(("Later notes", later if route == "projects/bown" else f"{ORIGIN}projects/bown/{later}"), links)
                self.assertIn(("CodeNotify evidence", f"{ORIGIN}projects/codenotify/#codenotify-body-evidence"), links)
                ids = id_counts(nodes)
                self.assertEqual(ids["bown-identity-body-contact"], 1)
                self.assertTrue(all(count == 1 for count in ids.values()))
        self.assertIn("codenotify-body-evidence", id_counts(self.routes["projects/codenotify"]))
        self.assertIn("bown-identity-body-later-notes", id_counts(self.routes["projects/bown"]))


if __name__ == "__main__":
    unittest.main()
