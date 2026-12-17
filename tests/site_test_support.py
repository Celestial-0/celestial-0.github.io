"""Shared disposable-workspace helpers for portfolio verification tests."""

from collections import Counter
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
ORIGIN = "https://celestial-0.github.io/"

_spec = importlib.util.spec_from_file_location("check_site", ROOT / "scripts/check-site.py")
check_site = importlib.util.module_from_spec(_spec)
sys.modules["check_site"] = check_site
_spec.loader.exec_module(check_site)


def stage_workspace(cleanup, *, include_verifier=False):
    temp = Path(cleanup(tempfile.TemporaryDirectory(prefix="portfolio-test-")))
    for folder in ("content", "templates", "data", "sass", "static"):
        shutil.copytree(ROOT / folder, temp / folder, copy_function=shutil.copyfile)
    shutil.copyfile(ROOT / "config.toml", temp / "config.toml")
    if include_verifier:
        (temp / "scripts").mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / "scripts/check-site.py", temp / "scripts/check-site.py")
    return temp


def replace_text(root, relative, before, after):
    path = root / relative
    original = path.read_text(encoding="utf-8")
    if before not in original:
        raise AssertionError(f"Expected substring not found in {relative}: {before!r}")
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write(original.replace(before, after, 1))


def append_text(root, relative, addition):
    with (root / relative).open("a", encoding="utf-8", newline="\n") as handle:
        handle.write(addition)


def zola_build(root):
    result = subprocess.run(
        ["zola", "build"],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=60,
    )
    if result.returncode != 0:
        raise AssertionError(f"zola build failed ({result.returncode}):\n{result.stdout}{result.stderr}")


def parse_nodes(root, route=""):
    return list(check_site.Document(root / "public" / route / "index.html").root.walk())


def search_records(nodes):
    data = next(n for n in nodes if n.attrs.get("id") == "portfolio-search-data")
    return json.loads("".join(data.children))


def link_pairs(nodes):
    return [(n.text(), n.attrs.get("href")) for n in nodes if n.tag == "a"]


def id_counts(nodes):
    return Counter(n.attrs["id"] for n in nodes if n.attrs.get("id"))
