# Yash Kumar Singh's portfolio

A static Zola portfolio with a continuous homepage, a four-project preview, and published Projects and Research collections. Content is authored in Markdown under `content/`, templates share layouts and macros under `templates/`, Sass compiles to one stylesheet under `sass/`, and search is built locally from the same content.

Use **Zola 0.22.0** and **Python 3.11 or newer**. The configured production origin is `https://celestial-0.github.io/`.

```powershell
zola --version
zola build
python scripts/check-site.py
python -m unittest discover -s tests -p 'test_*.py'
```

- `zola build` outputs the static site to ignored `public/`.
- `scripts/check-site.py` validates authoring contracts (`--content-only`), links, fragments, metadata, routes, sitemap, styles, and search integrity (`--site PATH` to check an alternate output directory).
- `tests/` verifies body anchor scoping, search and XSS JSON escaping, canonical contact propagation, and verifier failure detection.
- For local previewing, run `zola serve`. The GitHub Pages workflow in `.github/workflows/deploy.yml` builds and validates on pushes to `main` and manual dispatch.
