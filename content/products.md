+++
title = "TexForge"
render = false

[extra]
heading = "now"
heading_emphasis = "building"
art_label = "LaTeX → PDF"
art_lines = ["write. review.", "compile."]
link_label = "explore texforge"
url = "https://www.texforge.tech/"
status = "in active development"
stack = "Next.js · TypeScript · Rust / Axum · Tectonic · PostgreSQL · Redis · Kafka"
+++

I'm building an AI-native LaTeX workspace for technical writing, with a Next.js editor backed by a Rust/Axum API and asynchronous workers. ForgeAgent helps draft content and diagnose compile errors, with proposed changes held for review before they're applied.

- Multi-file editing, background Tectonic compilation, and PDF/source exports.
- Shared projects with live presence, line comments, and file locking.
- Restorable file versions and reusable document templates.
