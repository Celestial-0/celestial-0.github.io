+++
title = "OpenTier"
slug = "opentier"
weight = 3
description = "A dual-runtime AI knowledge platform with a Rust gateway, Python intelligence engine, and tenant-isolated hybrid retrieval."

[extra]
id = "opentier"
legacy_id = "03-opentier-high-performance-ai-knowledge-infrastructure"
number = "03"
card_number = "02"
subtitle = "High-Performance AI Knowledge Infrastructure"
period = "Jan 2026 to Present"
status = ""
group = "selected"
category = "ai infrastructure"
image = "images/projects/opentier.svg"
image_alt = "OpenTier system overview: Rust gateway, Python intelligence, and hybrid retrieval"
primary_link = "live"
stack = "Rust (Axum, Tokio) · Python (gRPC, asyncio) · Next.js 16 · Qdrant · Redis 8 Streams · PostgreSQL 18 · gRPC/HTTP/2 · SSE · Docker"
links = [
  { kind = "source", label = "GitHub ↗", url = "https://github.com/Celestial-0/OpenTier" },
  { kind = "docs", label = "Docs ↗", url = "https://celestial-0.github.io/OpenTier" },
  { kind = "live", label = "Live ↗", url = "https://opentier.yashkumarsingh.me" },
]
+++

Built a dual-runtime microservices platform with a low-overhead Rust (Axum/Tokio) gateway and a decoupled Python intelligence engine connected over gRPC/HTTP/2. It enforces token-bucket rate limiting with sub-millisecond route dispatch. The multi-tenant hybrid RAG pipeline on Qdrant fuses 3072-dimensional dense embeddings with sparse BM25 indices via server-side Reciprocal Rank Fusion, delivering sub-100ms retrieval under strict tenant data isolation.

- **Metrics:** sub-100ms hybrid retrieval · sub-ms route dispatch · 3072d dense + BM25 fusion via RRF · strict tenant isolation
