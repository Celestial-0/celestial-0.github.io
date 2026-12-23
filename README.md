# Yash Kumar Singh's portfolio

A static portfolio built with Zola: `https://celestial-0.github.io/`.

## Development

Requires Zola 0.22.0 and stable Rust. Tests also need Node.js 24+ for clipboard checks.

```powershell
zola --config Config.toml build
cargo run --manifest-path tools/Cargo.toml --locked --bin site-check
cargo test --manifest-path tools/Cargo.toml --locked --workspace
```

Edit Markdown in `content/`, templates in `templates/`, and styles in `sass/`. `zola --config Config.toml build` writes to `public/`; use `zola --config Config.toml serve` for a local preview.

`site-check` runs offline against sources and build output. Append `-- --content-only` to `cargo run` to check sources only. `--root PATH` and `--site PATH` select other source and output directories; defaults use the portfolio root.

Check formatting with `cargo fmt --manifest-path tools/Cargo.toml --all -- --check` and lint with `cargo clippy --manifest-path tools/Cargo.toml --locked --workspace --all-targets -- -D warnings`.

The workflow in `.github/workflows/deploy.yml` checks and deploys to GitHub Pages on pushes to `main` or manual runs.

## Agent mode

`/agent/` has the complete portfolio as Markdown, with copy and `.md` download controls. Raw exports are at `/llms.txt` (discovery index) and `/llms-full.txt` (full text). The reader and exports work without JavaScript.
