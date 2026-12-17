#!/usr/bin/env python3
"""Validate authored Zola portfolio sources and built output."""

import argparse
from collections import Counter
from functools import cache
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from urllib.parse import unquote, urljoin, urlsplit
import xml.etree.ElementTree as ET


ROOT = Path(__file__).resolve().parents[1]
ZOLA_VERSION = "0.22.0"
EXTERNAL_PROJECT_ROOTS = {"t3-shades", "OpenTier", "Nyx", "CodeNotify", "CStacked"}
HOME_SECTIONS = [
    "top", "about", "products", "experience", "projects",
    "skills", "orchestration", "research", "blogs", "background", "contact",
]
HEADING_TAGS = {"h1", "h2", "h3", "h4", "h5", "h6"}
VOID_TAGS = {
    "area", "base", "br", "col", "embed", "hr", "img",
    "input", "link", "meta", "param", "source", "track", "wbr",
}
SEARCH_BODY_TAGS = {"p", "li", "h2", "h3", "h4", "h5", "h6", "pre", "blockquote", "td", "th"}
STRING_FIELDS = frozenset(
    "title slug description id legacy_id number card_number subtitle period status "
    "group category image image_alt primary_link stack kind label url body name icon "
    "headline employer role location address handle social_label social_image "
    "social_image_alt portrait portrait_alt heading heading_emphasis greeting quote "
    "connect_label work_label contact_label eyebrow signature tagline links_heading "
    "art_label link_label cstacked_title cstacked_body".split()
)
INT_FIELDS = frozenset({"weight", "order", "width", "height"})
STRING_LIST_FIELDS = frozenset({"core", "familiar", "menu_social_ids", "social_ids", "entries", "art_lines"})
RECORD_LIST_FIELDS = frozenset({"groups", "contacts", "rules", "tools", "links", "navigation"})


def normalize(value):
    return " ".join(value.split())


class Element:
    def __init__(self, tag="document", attrs=()):
        self.tag = tag
        self.attrs = dict(attrs)
        self._classes = frozenset((self.attrs.get("class") or "").split())
        self.children = []

    def walk(self):
        yield self
        for child in self.children:
            if isinstance(child, Element):
                yield from child.walk()

    def text(self):
        if self.tag in {"script", "style", "svg"}:
            return ""
        return normalize("".join(c.text() if isinstance(c, Element) else c for c in self.children))

    def has_class(self, name):
        return name in self._classes

    def heading(self):
        return next((node.text() for node in self.walk() if node.tag in HEADING_TAGS), "")


class Document(HTMLParser):
    def __init__(self, path, text=None):
        super().__init__(convert_charrefs=True)
        self.root = Element()
        self.stack = [self.root]
        self.feed(path.read_text(encoding="utf-8") if text is None else text)
        self.close()

    def handle_starttag(self, tag, attrs):
        node = Element(tag, attrs)
        self.stack[-1].children.append(node)
        if tag not in VOID_TAGS:
            self.stack.append(node)

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in VOID_TAGS:
            self.handle_endtag(tag)

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, 0, -1):
            if self.stack[index].tag == tag:
                del self.stack[index:]
                break

    def handle_data(self, data):
        self.stack[-1].children.append(data)


def read_text(path, inputs, errors):
    cache_map = inputs.setdefault("text", {})
    if path not in cache_map:
        cache_map[path] = None
        try:
            cache_map[path] = path.read_bytes().decode("utf-8")
        except (OSError, UnicodeError) as error:
            errors.append(f"{path.as_posix()}: cannot read UTF-8 input: {error}")
    return cache_map[path]


def document_nodes(path, inputs, errors):
    cache_map = inputs.setdefault("documents", {})
    if path not in cache_map:
        text = read_text(path, inputs, errors)
        cache_map[path] = list(Document(path, text).root.walk()) if text is not None else None
        for node in cache_map[path] or ():
            for attr in ("href", "src"):
                if attr not in node.attrs:
                    continue
                value = node.attrs[attr]
                if value is None:
                    errors.append(f"{path.as_posix()}: missing {attr} value on {node.tag}")
                else:
                    try:
                        urlsplit(value)
                    except ValueError as error:
                        errors.append(f"{path.as_posix()}: invalid URL in {attr}: {value!r}: {error}")
                        node.attrs[attr] = None
    return cache_map[path]


def validate_source_types(record, label, errors):
    """Return a sanitized shallow copy without mutating cached raw TOML."""
    clean = {}
    for field, value in record.items():
        field_label = f"{label}.{field}"
        expected = str if field in STRING_FIELDS else int if field in INT_FIELDS else bool if field == "render" else None
        if expected is not None:
            if type(value) is not expected:
                errors.append(f"{field_label}: expected {expected.__name__}")
            else:
                clean[field] = value
        elif field == "extra":
            if not isinstance(value, dict):
                errors.append(f"{field_label}: expected a TOML table")
            else:
                clean[field] = validate_source_types(value, field_label, errors)
        elif field in STRING_LIST_FIELDS or field in RECORD_LIST_FIELDS:
            item_type = str if field in STRING_LIST_FIELDS else dict
            if not isinstance(value, list):
                errors.append(f"{field_label}: expected a list of {item_type.__name__} values")
                continue
            usable = []
            for index, item in enumerate(value):
                if not isinstance(item, item_type):
                    errors.append(f"{field_label}[{index}]: expected {item_type.__name__}")
                    continue
                usable.append(validate_source_types(item, f"{field_label}[{index}]", errors) if item_type is dict else item)
            clean[field] = usable
        else:
            clean[field] = value
    return clean


def front_matter(root, relative, inputs, errors):
    path = root / relative
    cache_map = inputs.setdefault("front_matter", {})
    if path not in cache_map:
        text = read_text(path, inputs, errors)
        cache_map[path] = None
        if text is not None:
            parts = re.split(r"(?m)^\+\+\+\s*$", text, maxsplit=2)
            if len(parts) != 3 or parts[0].strip():
                errors.append(f"{relative}: required +++ TOML front matter is missing or unclosed")
            else:
                try:
                    raw = tomllib.loads(parts[1])
                except tomllib.TOMLDecodeError as error:
                    errors.append(f"{relative}: invalid TOML front matter: {error}")
                else:
                    cache_map[path] = validate_source_types(raw, relative, errors)
    return cache_map[path]


def collection_sources(root, folder, inputs, errors):
    cache_map = inputs.setdefault("collections", {})
    if folder not in cache_map:
        paths = sorted(p for p in (root / "content" / folder).glob("*.md") if p.name != "_index.md")
        cache_map[folder] = {
            path: record for path in paths
            if (record := front_matter(root, path.relative_to(root).as_posix(), inputs, errors)) is not None
        }
    return cache_map[folder]


def check_unique(value, seen, label, errors):
    if value is None:
        return
    if value in seen:
        errors.append(f"{label}: {value}")
    seen.add(value)


def check_static_asset(root, asset, label, errors):
    if not asset:
        return
    static_root = (root / "static").resolve()
    target = (static_root / asset.lstrip("/")).resolve()
    if asset.startswith("/") or not target.is_relative_to(static_root) or not target.is_file():
        errors.append(f"{label}: {asset}")


def check_build_version(root, inputs):
    errors = []
    try:
        result = subprocess.run(["zola", "--version"], capture_output=True, text=True, encoding="utf-8", timeout=10)
    except (OSError, subprocess.TimeoutExpired, UnicodeError) as error:
        errors.append(f"Cannot establish local Zola {ZOLA_VERSION} build version: {error}")
    else:
        if result.returncode:
            errors.append(f"Zola version command failed ({result.returncode}): {result.stderr.strip()}")
        elif result.stdout.strip() != f"zola {ZOLA_VERSION}":
            errors.append(f"Local build requires Zola {ZOLA_VERSION}; found {result.stdout.strip()}")
    if (config_text := read_text(root / "config.toml", inputs, errors)) is not None:
        try:
            config = tomllib.loads(config_text)
        except tomllib.TOMLDecodeError as error:
            errors.append(f"config.toml: invalid TOML: {error}")
        else:
            base_url = config.get("base_url")
            if not isinstance(base_url, str):
                errors.append("config.toml: required base_url must be a URL string")
            else:
                try:
                    url = urlsplit(base_url)
                    valid = url.scheme in {"https", "http"} and bool(url.netloc) and not url.query and not url.fragment
                except ValueError:
                    valid = False
                if not valid:
                    errors.append("config.toml: base_url must be a valid absolute HTTP(S) URL")
                else:
                    inputs["origin"] = base_url.rstrip("/") + "/"
    return errors


def check_home_sources(root, inputs):
    errors = []
    contracts = {
        "content/_index.md": ("name", "greeting", "role", "quote", "connect_label", "work_label", "social_image", "social_image_alt", "menu_social_ids", "navigation"),
        "content/about.md": ("heading", "heading_emphasis", "role", "location", "portrait", "portrait_alt", "contact_label", "social_ids"),
        "content/products.md": ("heading", "heading_emphasis", "art_label", "art_lines", "link_label", "url", "status", "stack"),
        "content/contact.md": ("eyebrow", "signature", "tagline", "links_heading", "groups", "contacts"),
    }
    records = {}
    for relative, fields in contracts.items():
        if (record := front_matter(root, relative, inputs, errors)) is None:
            continue
        records[relative] = record
        extra = record.get("extra", {})
        for field in fields:
            if not extra.get(field):
                errors.append(f"{relative}: required extra.{field} is missing")
    if (home := records.get("content/_index.md")) is not None:
        for field in ("title", "description"):
            if not home.get(field):
                errors.append(f"content/_index.md: required {field} is missing")
    contact = records.get("content/contact.md", {}).get("extra", {})
    groups = {g.get("id") for g in contact.get("groups", [])}
    identities, orders = set(), set()
    for item in contact.get("contacts", []):
        cid = item.get("id", "(unknown)")
        for field in ("id", "order", "label", "address", "handle", "group", "kind", "icon"):
            if not item.get(field):
                errors.append(f"content/contact.md: contact {cid}: required {field} is missing")
        check_unique(item.get("id"), identities, "content/contact.md: duplicate contact identity", errors)
        check_unique(item.get("order"), orders, "content/contact.md: duplicate contact order", errors)
        if item.get("group") not in groups:
            errors.append(f"content/contact.md: contact {cid}: unknown group {item.get('group')}")
        if item.get("kind") not in {"email", "profile"}:
            errors.append(f"content/contact.md: contact {cid}: kind must be email or profile")
        check_static_asset(root, item.get("icon"), f"content/contact.md: contact {cid}: icon does not exist", errors)
    for relative, field in (("content/_index.md", "menu_social_ids"), ("content/about.md", "social_ids")):
        if "content/contact.md" not in records:
            continue
        for identity in records.get(relative, {}).get("extra", {}).get(field, []):
            if identity not in identities:
                errors.append(f"{relative}: {field} references missing contact {identity}")
            elif field == "social_ids" and not next(c for c in contact["contacts"] if c.get("id") == identity).get("social_label"):
                errors.append(f"content/contact.md: social contact {identity}: required social_label is missing")
    for relative, field in (("content/_index.md", "social_image"), ("content/about.md", "portrait")):
        check_static_asset(root, records.get(relative, {}).get("extra", {}).get(field), f"{relative}: {field} asset does not exist", errors)
    return errors


def check_project_sources(root, inputs):
    errors = []
    identities, slugs, weights = set(), set(), set()
    if (section := front_matter(root, "content/projects/_index.md", inputs, errors)) is not None:
        for field in ("title", "description"):
            if not section.get(field):
                errors.append(f"content/projects/_index.md: required {field} is missing")
    optional = {"number", "card_number", "status", "primary_link", "links"}
    required_extra = ("id", "legacy_id", "number", "card_number", "subtitle", "period", "status", "group", "category", "image", "image_alt", "primary_link", "stack", "links")
    for path, entry in collection_sources(root, "projects", inputs, errors).items():
        label = path.relative_to(root).as_posix()
        for field in ("title", "slug", "weight", "description"):
            if field not in entry or entry[field] == "":
                errors.append(f"{label}: required {field} is missing")
        extra = entry.get("extra", {})
        for field in required_extra:
            if field not in extra or (not extra[field] and field not in optional):
                errors.append(f"{label}: required extra.{field} is missing")
        check_unique(extra.get("id"), identities, f"{label}: duplicate project identity", errors)
        check_unique(entry.get("slug"), slugs, f"{label}: duplicate project slug", errors)
        check_unique(entry.get("weight"), weights, f"{label}: duplicate project weight", errors)
        if extra.get("group") not in {"selected", "deprecated"}:
            errors.append(f"{label}: extra.group must be selected or deprecated")
        kinds = []
        for link in extra.get("links", []):
            if not all(link.get(f) for f in ("kind", "label", "url")):
                errors.append(f"{label}: each link requires kind, label, and url")
            kinds.append(link.get("kind"))
        primary = extra.get("primary_link")
        if len(kinds) != len(set(kinds)) or (primary not in kinds if kinds else bool(primary)):
            errors.append(f"{label}: primary_link must identify one unique link kind, or be empty when links is empty")
        check_static_asset(root, extra.get("image"), f"{label}: artwork does not exist", errors)
    return errors


def check_narrative_sources(root, inputs):
    errors = []
    for folder, is_collection in (("research", True), ("experience", False), ("writing", False)):
        section = front_matter(root, f"content/{folder}/_index.md", inputs, errors)
        files = collection_sources(root, folder, inputs, errors)
        if is_collection and section is not None:
            for field in ("title", "description"):
                if not section.get(field):
                    errors.append(f"content/{folder}/_index.md: required {field} is missing")
        elif not is_collection and section is not None:
            refs = section.get("extra", {}).get("entries", [])
            actual = {p.relative_to(root / "content").as_posix() for p in files}
            if len(refs) != len(set(refs)) or set(refs) != actual:
                errors.append(f"content/{folder}/_index.md: entries must reference every record once; found {refs}")
        identities, weights = set(), set()
        for path, entry in files.items():
            label = path.relative_to(root).as_posix()
            extra = entry.get("extra", {})
            for field in (("title", "weight", "slug", "description") if is_collection else ("title", "render")):
                if field not in entry or entry[field] == "":
                    errors.append(f"{label}: required {field} is missing")
            fields = ("id", "legacy_id", "subtitle", "period", "status") if is_collection else ("id", "legacy_id", "period")
            if folder == "experience":
                fields += ("employer", "role", "location")
            for field in fields:
                if not extra.get(field):
                    errors.append(f"{label}: required extra.{field} is missing")
            check_unique(extra.get("id"), identities, f"{label}: duplicate {folder} identity", errors)
            if is_collection:
                check_unique(entry.get("weight"), weights, f"{label}: duplicate research weight", errors)
            elif entry.get("render") is not False:
                errors.append(f"{label}: homepage-only entry requires render = false")
    return errors


def check_compact_sources(root, inputs):
    errors = []
    contracts = {
        "content/skills.md": {"groups": ("id", "name", "icon", "headline", "core", "familiar")},
        "content/orchestration.md": {"rules": ("id", "title", "body"), "tools": ("id", "title", "url", "description", "icon", "width", "height")},
        "content/background.md": {"groups": ("id", "title", "kind", "body")},
    }
    for relative, lists in contracts.items():
        if (source := front_matter(root, relative, inputs, errors)) is None:
            continue
        extra = source.get("extra", {})
        for group, fields in lists.items():
            identities = set()
            if not extra.get(group):
                errors.append(f"{relative}: required {group} is missing")
            for record in extra.get(group, []):
                identity = record.get("id")
                for field in fields:
                    if field not in record or record[field] == "":
                        errors.append(f"{relative}: {identity}: required {field} is missing")
                check_unique(identity, identities, f"{relative}: duplicate {group} identity", errors)
                if group == "tools":
                    check_static_asset(root, record.get("icon"), f"{relative}: {identity}: missing icon asset", errors)
                if relative == "content/skills.md":
                    all_tech = record.get("core", []) + record.get("familiar", [])
                    if len(all_tech) != len(set(all_tech)):
                        errors.append(f"{relative}: {identity}: duplicate technology or conflicting qualification")
    if (orchestration := front_matter(root, "content/orchestration.md", inputs, errors)) is not None:
        extra = orchestration.get("extra", {})
        for field in ("status", "cstacked_title", "cstacked_body"):
            if not extra.get(field, "").strip():
                errors.append(f"content/orchestration.md: required extra.{field}")
    return errors


def check_links_and_assets(site, html_files, inputs):
    @cache
    def local_target(url_path):
        target = (site / unquote(url_path).lstrip("/")).resolve()
        if not target.is_relative_to(site):
            return None
        return target / "index.html" if target.is_dir() else target

    errors = []
    documents = {path.resolve(): nodes for path in html_files
        if (nodes := document_nodes(path, inputs, errors)) is not None}
    origin_host = urlsplit(inputs["origin"]).netloc if inputs.get("origin") else None
    ids_by_path = {path: Counter(n.attrs["id"] for n in nodes if n.attrs.get("id")) for path, nodes in documents.items()}
    svg_ids = {}
    for path, nodes in documents.items():
        label = path.relative_to(site).as_posix()
        relative_url = "/" + label
        for identity, count in ids_by_path[path].items():
            if count > 1:
                errors.append(f"{label}: duplicate ID #{identity}")
        for node in nodes:
            for attr in ("href", "src"):
                if attr not in node.attrs:
                    continue
                href = node.attrs[attr]
                if href is None:
                    continue
                if href == "":
                    errors.append(f"{label}: empty {attr} on {node.tag}")
                    continue
                url = urlsplit(href)
                if url.scheme not in {"", "http", "https"} or (url.netloc and url.netloc != origin_host):
                    continue
                if url.netloc == origin_host and url.path.strip("/").split("/")[0] in EXTERNAL_PROJECT_ROOTS:
                    continue
                target_url = urlsplit(urljoin(relative_url, href))
                target = local_target(target_url.path)
                if target is None:
                    errors.append(f"{label}: local URL leaves output directory: {href}")
                elif not target.is_file():
                    errors.append(f"{label}: missing local target: {href}")
                elif target_url.fragment and target in ids_by_path:
                    if unquote(target_url.fragment) not in ids_by_path[target]:
                        errors.append(f"{label}: missing fragment: {href}")
                elif target_url.fragment and target.suffix == ".svg":
                    if target not in svg_ids:
                        svg = read_text(target, inputs, errors)
                        svg_ids[target] = None
                        if svg is not None:
                            try:
                                svg_ids[target] = {el.attrib["id"] for el in ET.fromstring(svg).iter() if "id" in el.attrib}
                            except ET.ParseError as error:
                                errors.append(f"{target.as_posix()}: invalid SVG XML: {error}")
                    if svg_ids[target] is not None and unquote(target_url.fragment) not in svg_ids[target]:
                        errors.append(f"{label}: missing SVG symbol: {href}")
    return errors


def check_route_inventory(root, site, html_files, inputs):
    errors = []
    origin = inputs.get("origin")
    expected_routes = {"index.html", "404.html"}
    expected_sitemap = {origin} if origin else set()
    for collection in ("projects", "research"):
        expected_routes.add(f"{collection}/index.html")
        if origin:
            expected_sitemap.add(origin + collection + "/")
        for entry in collection_sources(root, collection, inputs, errors).values():
            if slug := entry.get("slug"):
                expected_routes.add(f"{collection}/{slug}/index.html")
                if origin:
                    expected_sitemap.add(origin + collection + "/" + slug + "/")
    actual = {path.relative_to(site).as_posix() for path in html_files}
    errors.extend(f"Unexpected route: {r}" for r in sorted(actual - expected_routes))
    errors.extend(f"Missing route: {r}" for r in sorted(expected_routes - actual))

    sitemap_path = site / "sitemap.xml"
    if (text := read_text(sitemap_path, inputs, errors)) is not None:
        try:
            xml_root = ET.fromstring(text)
        except ET.ParseError as error:
            errors.append(f"{sitemap_path}: invalid sitemap XML: {error}")
        else:
            ns = "{http://www.sitemaps.org/schemas/sitemap/0.9}"
            locs = [n.text for n in xml_root.iter(ns + "loc")]
            if xml_root.tag != ns + "urlset" or any(not u or not u.strip() for u in locs):
                errors.append(f"{sitemap_path}: invalid sitemap urlset/locations")
            elif origin and set(locs) != expected_sitemap:
                errors.append(f"Sitemap route mismatch: {sorted(set(locs) ^ expected_sitemap)}")
    return errors


def check_retired_artifacts(site, inputs):
    errors = []
    home = document_nodes(site / "index.html", inputs, errors) or []
    if any((n.tag == "section" and n.attrs.get("id") == "github") or n.has_class("github") for n in home):
        errors.append("Retired GitHub section has returned")
    if any(n.tag == "a" and urlsplit(n.attrs.get("href") or "").fragment == "github" for n in home):
        errors.append("Navigation still points to the retired GitHub section")
    if (site / "github-loader.js").exists() or any(p.is_file() for p in (site / "github-wasm").glob("*")):
        errors.append("Retired GitHub runtime assets remain in the build")
    return errors


def check_metadata(nodes, route, record, home, origin):
    errors = []
    label = route if route != "/" else "Homepage (/)"
    title = record.get("title") if record else None
    if route != "/":
        title = title + " · " + home["title"] if title and home and home.get("title") else None
    actual_title = next((n.text() for n in nodes if n.tag == "title"), None)
    if actual_title is None:
        errors.append(f"{label}: missing page title")
    elif title is not None and actual_title != title:
        errors.append(f"{label}: incorrect page title")
    metas = {n.attrs.get("property", n.attrs.get("name")): n.attrs.get("content") for n in nodes if n.tag == "meta"}
    url = origin.rstrip("/") + route if origin else None
    if url is not None and not any(n.tag == "link" and n.attrs.get("rel") == "canonical" and n.attrs.get("href") == url for n in nodes):
        errors.append(f"{label}: incorrect canonical URL")
    extra = home.get("extra", {}) if home else {}
    image = extra.get("social_image")
    description = record.get("description") if record else None
    expected = {
        "description": description, "og:title": title, "og:description": description, "og:url": url,
        "twitter:title": title, "twitter:description": description,
        "og:image": origin.rstrip("/") + "/" + image if image and origin else None,
        "twitter:image": origin.rstrip("/") + "/" + image if image and origin else None,
        "og:image:alt": extra.get("social_image_alt"), "twitter:image:alt": extra.get("social_image_alt"),
    }
    for key, value in expected.items():
        if value is not None and metas.get(key) != value:
            errors.append(f"{label}: incorrect {key} metadata")
    return errors


def check_project_facts(body, record, route, errors):
    elements = [c for c in body.children if isinstance(c, Element)]
    facts = elements[-1] if elements else None
    items = [c for c in facts.children if isinstance(c, Element)] if facts is not None else []
    labels = [next((c.text() for c in item.children if isinstance(c, Element) and c.tag == "strong"), None) for item in items]
    extra = record.get("extra", {})
    expected_labels = ["Stack:"] + (["Links:"] if extra.get("links") else [])
    if facts is None or facts.tag != "ul" or not facts.has_class("project-facts") or labels != expected_labels or any(i.tag != "li" for i in items):
        errors.append(f"{route}: missing terminal generated project facts")
        return
    if items[0].text() != normalize("Stack: " + extra.get("stack", "")):
        errors.append(f"{route}: incorrect generated project stack")
    if extra.get("links"):
        actual = [(n.text(), n.attrs.get("href")) for n in items[1].walk() if n.tag == "a"]
        expected = [(link.get("label"), link.get("url")) for link in extra["links"]]
        expected_text = "Links: " + " ".join(link.get("label", "") for link in extra["links"])
        if actual != expected or items[1].text() != normalize(expected_text):
            errors.append(f"{route}: incorrect generated project link associations")


def check_page_chrome(site, html_files, origin_host, inputs, errors):
    if not (site / "portfolio.css").is_file():
        errors.append("Missing compiled portfolio.css")
    for path in html_files:
        if path.name == "404.html":
            continue
        nodes = document_nodes(path, inputs, errors)
        if nodes is None:
            continue
        route_label = path.relative_to(site).as_posix()
        styles = [urlsplit(n.attrs["href"]) for n in nodes
            if n.tag == "link" and n.attrs.get("rel") == "stylesheet" and isinstance(n.attrs.get("href"), str)
            and urlsplit(n.attrs["href"]).path.endswith(".css")]
        local_styles = [u for u in styles if not u.netloc or (origin_host and u.netloc == origin_host)]
        if len(local_styles) != 1 or local_styles[0].path != "/portfolio.css" or not local_styles[0].query:
            errors.append(f"{route_label}: expected one cache-busted portfolio stylesheet")
        menu = next((n for n in nodes if n.attrs.get("id") == "site-menu"), None)
        if menu is None:
            errors.append(f"{route_label}: missing site-menu")
        elif route_label != "index.html":
            errors.extend(f"{route_label}: menu must address homepage sections: {n.attrs['href']}"
                for n in menu.walk() if n.tag == "a" and (n.attrs.get("href") or "").startswith("#"))


def check_published_pages(root, site, html_files, inputs):
    errors = []
    origin = inputs.get("origin")
    origin_base = origin.rstrip("/") if origin else None
    origin_host = urlsplit(origin).netloc if origin else None
    home_source = front_matter(root, "content/_index.md", inputs, errors)

    check_page_chrome(site, html_files, origin_host, inputs, errors)

    projects = sorted(collection_sources(root, "projects", inputs, errors).values(), key=lambda r: r.get("weight", 0))
    selected = [p for p in projects if p.get("extra", {}).get("group") == "selected"]
    deprecated = [p for p in projects if p.get("extra", {}).get("group") == "deprecated"]
    research_entries = sorted(collection_sources(root, "research", inputs, errors).values(), key=lambda r: r.get("weight", 0))

    home = document_nodes(site / "index.html", inputs, errors)
    if home is not None:
        errors.extend(check_metadata(home, "/", home_source, home_source, origin))
        section_ids = [n.attrs["id"] for n in home if n.tag in {"section", "footer"} and n.attrs.get("id")]
        if section_ids != HOME_SECTIONS:
            errors.append(f"Homepage sections changed: {section_ids}")
        home_cards = [n for n in home if n.has_class("project-card")]
        if any(n.has_class("deprecated-entry") for n in home):
            errors.append("Homepage must not render deprecated projects")
        if len(home_cards) != min(4, len(selected)):
            errors.append(f"Homepage: expected {min(4, len(selected))} project cards, found {len(home_cards)}")

    proj_listing = document_nodes(site / "projects/index.html", inputs, errors)
    if proj_listing is not None:
        errors.extend(check_metadata(proj_listing, "/projects/", front_matter(root, "content/projects/_index.md", inputs, errors), home_source, origin))
        for group, entries, css in (("selected", selected, "project-card"), ("deprecated", deprecated, "deprecated-entry")):
            actual_ids = [n.attrs.get("data-project-id") for n in proj_listing if n.has_class(css)]
            expected_ids = [e.get("extra", {}).get("id") for e in entries]
            if actual_ids != expected_ids:
                errors.append(f"Projects listing {group}: expected {expected_ids}, found {actual_ids}")
        listing_numbers = [n.text() for n in proj_listing if n.has_class("project-card__number")]
        if listing_numbers != [e.get("extra", {}).get("card_number") for e in selected]:
            errors.append(f"Projects listing card numbers mismatch: {listing_numbers}")

    res_listing = document_nodes(site / "research/index.html", inputs, errors)
    if res_listing is not None:
        errors.extend(check_metadata(res_listing, "/research/", front_matter(root, "content/research/_index.md", inputs, errors), home_source, origin))
        actual_research_ids = [n.attrs.get("data-research-id") for n in res_listing if n.has_class("research-entry")]
        expected_research_ids = [e.get("extra", {}).get("id") for e in research_entries]
        if actual_research_ids != expected_research_ids:
            errors.append(f"Research listing entries: expected {expected_research_ids}, found {actual_research_ids}")

    overview_pool = (home or []) + (proj_listing or [])
    for collection, entries in (("projects", projects), ("research", research_entries)):
        for entry in entries:
            if not (slug := entry.get("slug")):
                continue
            route = f"/{collection}/{slug}/"
            nodes = document_nodes(site / route.strip("/") / "index.html", inputs, errors)
            if nodes is None:
                continue
            errors.extend(check_metadata(nodes, route, entry, home_source, origin))
            main = next((n for n in nodes if n.tag == "main"), None)
            if main is None:
                errors.append(f"{route}: missing main element")
                continue
            extra = entry.get("extra", {})
            overview_id = (extra.get("legacy_id") or "") + ("-entry" if collection == "research" or extra.get("group") == "deprecated" else "")
            overview = next((n for n in overview_pool if n.tag == "article" and n.attrs.get("id") == overview_id), None)
            if overview is None and home is not None and proj_listing is not None:
                errors.append(f"{route}: missing overview #{overview_id}")
            elif overview is not None:
                main_text = main.text()
                seen_blocks = set()
                for block in (n.text() for n in overview.walk() if n.tag in {"p", "li"} and n.text()):
                    if block not in seen_blocks and block not in main_text:
                        seen_blocks.add(block)
                        errors.append(f"{route}: missing overview narrative: {block[:120]}")
            hrefs = {n.attrs.get("href") for n in nodes if n.tag == "a"}
            for target in (f"{origin_base}/{collection}/", f"{origin_base}/#{overview_id}") if origin_base else ():
                if target not in hrefs:
                    errors.append(f"{route}: missing return navigation: {target}")
            if collection == "projects":
                body = next((n for n in nodes if n.has_class("entry-page__body")), None)
                if body is None:
                    errors.append(f"{route}: missing published entry body")
                else:
                    check_project_facts(body, entry, route, errors)
                images = [n for n in main.walk() if n.tag == "img"]
                if extra.get("image") and (not images or urlsplit(images[0].attrs.get("src") or "").path != "/" + extra["image"]):
                    errors.append(f"{route}: missing project artwork")
    return errors


def check_search(root, site, html_files, inputs):
    errors = []
    raw_search_json = None
    for path in html_files:
        if path.name == "404.html":
            continue
        nodes = document_nodes(path, inputs, errors)
        if nodes is None:
            continue
        ids = {n.attrs.get("id") for n in nodes}
        if not {"searchToggle", "searchInput", "searchStatus"} <= ids:
            errors.append(f"{path.relative_to(site)}: missing shared search controls")
        data = next((n for n in nodes if n.attrs.get("id") == "portfolio-search-data"), None)
        payload = "".join(data.children).replace("\r\n", "\n") if data else None
        if payload is None:
            errors.append(f"{path.relative_to(site)}: missing static search data")
        elif raw_search_json is None:
            raw_search_json = payload
        elif payload != raw_search_json:
            errors.append(f"{path.relative_to(site)}: search coverage differs between routes")

    if raw_search_json is not None:
        try:
            records = json.loads(raw_search_json)
        except (ValueError, TypeError):
            records = None
        if not isinstance(records, list) or not records or any(
            not isinstance(r, dict) or any(not isinstance(r.get(k), str) or not r[k].strip() for k in ("title", "section", "text", "url"))
            for r in records
        ):
            errors.append("Invalid static search JSON payload")
            records = []
    else:
        records = []

    urls = [r["url"] for r in records]
    if len(urls) != len(set(urls)):
        errors.append("Search contains duplicate destinations")
    origin_host = urlsplit(inputs["origin"]).netloc if inputs.get("origin") else None
    records_by_path = {}
    for record in records:
        try:
            url = urlsplit(record["url"])
        except ValueError as error:
            errors.append(f"Invalid static search URL {record['url']!r}: {error}")
            continue
        if url.fragment == "github":
            errors.append("Search still points to the retired GitHub section")
        if not url.fragment:
            records_by_path[url.path] = record
        target = site / url.path.lstrip("/") / "index.html"
        if (origin_host is not None and url.netloc != origin_host) or not target.is_file():
            errors.append(f"Search destination does not resolve: {record['url']}")
        elif url.fragment:
            nodes = document_nodes(target, inputs, errors)
            if nodes is not None and unquote(url.fragment) not in {n.attrs.get("id") for n in nodes}:
                errors.append(f"Search fragment does not resolve: {record['url']}")

    entries_by_route = {
        f"/{collection}/{entry['slug']}/": entry
        for collection in ("projects", "research")
        for entry in collection_sources(root, collection, inputs, errors).values()
        if entry.get("slug")
    }
    for collection in ("projects", "research"):
        for path in (site / collection).glob("*/index.html"):
            route = "/" + path.parent.relative_to(site).as_posix() + "/"
            if (record := records_by_path.get(route)) is None:
                errors.append(f"Missing published search entry: {route}")
                continue
            if (nodes := document_nodes(path, inputs, errors)) is None:
                continue
            if (body := next((n for n in nodes if n.has_class("entry-page__body")), None)) is None:
                errors.append(f"{route}: missing published entry body")
                continue
            facts = next((n for n in body.walk() if n.has_class("project-facts")), None)
            excluded = set(facts.walk()) if facts is not None else set()
            search_text = normalize(record["text"])
            seen_texts = set()
            for node in body.walk():
                if node not in excluded and node.tag in SEARCH_BODY_TAGS and (text := node.text()):
                    if text not in seen_texts and text not in search_text:
                        seen_texts.add(text)
                        errors.append(f"Search omits published text from {route}: {text[:80]}")
            if (source := entries_by_route.get(route)) and collection == "projects":
                extra = source.get("extra", {})
                for item in [extra.get("stack", "")] + [link.get("label", "") for link in extra.get("links", [])]:
                    if item and normalize(item) not in search_text:
                        errors.append(f"Search omits project metadata from {route}: {item[:80]}")

    if list(site.glob("search_index.*")) or (site / "elasticlunr.min.js").exists():
        errors.append("Unused Zola search output remains enabled")
    return errors


def verify(root=ROOT, site=None, *, content_only=False):
    root = Path(root).resolve()
    site = (root / "public" if site is None else Path(site)).resolve()
    inputs = {}
    errors = (
        check_build_version(root, inputs)
        + check_home_sources(root, inputs)
        + check_project_sources(root, inputs)
        + check_narrative_sources(root, inputs)
        + check_compact_sources(root, inputs)
    )
    if content_only:
        return errors
    html_files = sorted(site.rglob("*.html"))
    errors.extend(check_links_and_assets(site, html_files, inputs))
    errors.extend(check_published_pages(root, site, html_files, inputs))
    errors.extend(check_search(root, site, html_files, inputs))
    errors.extend(check_route_inventory(root, site, html_files, inputs))
    errors.extend(check_retired_artifacts(site, inputs))
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=ROOT / "public", help="Built static output directory")
    parser.add_argument("--content-only", action="store_true", help="Validate authoring contracts before a build")
    args = parser.parse_args()
    errors = verify(ROOT, args.site, content_only=args.content_only)
    for error in errors:
        print(f"FAIL: {error}", file=sys.stderr)
    if errors:
        return 1
    if args.content_only:
        print("PASS: content authoring contracts")
    else:
        print(f"PASS: Zola {ZOLA_VERSION}; routes, metadata, links, assets, styles, and search checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
