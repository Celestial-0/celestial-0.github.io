+++
title = "ClaimLedger"
slug = "claimledger"
weight = 1
description = "A provenance-aware, bitemporal claim-integrity layer for agent memory. Systems research preprint, 2026, v1.0.0."

[extra]
id = "claimledger"
legacy_id = "claimledger-a-provenance-aware-bitemporal-claim-integrity-layer-for-agent-memory"
subtitle = "A Provenance-Aware, Bitemporal Claim-Integrity Layer for Agent Memory"
period = "Systems Research (Preprint) · 2026 · v1.0.0"
status = "Preprint"

# Indian cities illustrate the dates in mini_stale_001, ClaimLedger v1.0.0 (code/tests/fixtures/mini_memory_cases.jsonl).
[extra.claim_example]
question = "Where did I live"
description = "Imagine moving from Delhi to Mumbai. Both memories stay in the ledger. Only one fits the date."

[[extra.claim_example.memories]]
city = "Delhi"
image = "images/claimledger/delhi.svg"
quote = "I live in Delhi."
source = "Session 1"
validity = "Jan–Dec 2024"

[[extra.claim_example.memories]]
city = "Mumbai"
image = "images/claimledger/mumbai.svg"
quote = "I moved to Mumbai."
source = "Session 9"
validity = "From Jan 2025"
+++

ClaimLedger is an append-only, claim-level memory integrity layer for long-term agent memory in agentic RAG. It governs retrieval eligibility at the atomic claim level instead of storing memory as text chunks or vector entries. The ledger tracks derivation provenance, bitemporal metadata (valid time vs. transaction time), trust tiers with confidence gates, and lifecycle states. Integrity constraints, not similarity, decide what reaches downstream generation. Stale, contradictory, and adversarially poisoned writes are filtered, superseded, or quarantined before they can influence a response.

- **Innovations:** Claim-level memory decomposition · Append-only provenance ledger · Bitemporal valid-time/transaction-time tracking · Trust-tier and confidence gates · Lifecycle governance (active, candidate, superseded, quarantined) · Poison-write quarantine against sleeper and agent-poisoning attacks
- **Evaluation:** REALTALK-derived benchmark of 2,387 cases from 10 authentic conversations (219 sessions, 8,944 turns, 726 evidence-linked human-annotated questions) with controlled conflict and poison overlays; identical results across three deterministic seeds. Versus naive active memory: Active-Claim Accuracy 0.392 → 1.000, Conflict Disclosure 0.000 → 1.000, Poison Activation 1.000 → 0.000
- **Stack & Focus:** Python · SQLite · uv · CLI · JSONL/Plotly reporting · REALTALK benchmarks · Bitemporal ledger · RAG · Agent Memory Systems · AI Security · Temporal Databases

- **Links:** [GitHub Code ↗](https://github.com/Celestial-0/ClaimLedger) [Paper PDF ↗](https://github.com/Celestial-0/ClaimLedger/releases/download/v1.0.0/ClaimLedger.pdf)
