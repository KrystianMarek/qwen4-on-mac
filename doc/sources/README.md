# Sources — Immutable Raw Layer

The **source-of-truth** layer of the wiki. Requirements, transcripts, external
references, research notes, spec dumps, and anything the wiki synthesizes *from*.

> **Immutable.** Agents **read** from these files but **never rewrite** them. If a
> source is updated upstream, add a new dated file rather than editing the old
> one. The synthesized understanding lives in the wiki pages, not here.

## Workflow (ingest)

1. Drop the raw material here (or link it, for large/binary sources).
2. Integrate it into the wiki: update [overview](../overview.md) if the big
   picture shifted, update the relevant topical page(s), and register new pages
   in [index.md](../index.md).
3. Append an `ingest` entry to [log.md](../log.md).

See [AGENTS.md → Project as an LLM Wiki](../../AGENTS.md#project-as-an-llm-wiki).

## Naming Convention

- `YYYY-MM-DD-<source>-<topic>.md` for dated captures (articles, transcripts,
  meeting notes) — e.g., `2026-07-10-user-interview-onboarding.md`.
- `<ref>.md` for stable references — e.g., `external-api-contract.md`.

## Index

| Document | Source | Date | Ingested? |
|----------|--------|------|-----------|
| [2026-12-10-model-screening-cli-tooling.md](2026-12-10-model-screening-cli-tooling.md) | Gate 1 CLI scanner versions (`gguf-radar 0.1.9`, `modelaudit 0.2.61`), stock baseline scans, and Cycle 2 remote pre-scan table (`q4m-frontier-screen`) | 2026-12-10 | Yes |
| [2026-12-07-abliterated-weight-threat-screening-research.md](2026-12-07-abliterated-weight-threat-screening-research.md) | Weight threat-screening research for abliterated Qwen4 quants (ProjectDiscovery PoC, Microsoft AIRT scanner, 4-layer pipeline) — `q4m-frontier-screen` prerequisite | 2026-12-07 | Yes |
| [2026-12-06-hf-qwen4-mac-builds-catalog.md](2026-12-06-hf-qwen4-mac-builds-catalog.md) | Live Hugging Face Hub API catalog of Mac-runnable 4-bit & 6-bit Qwen4-35B-A3B builds (stock & abliterated/uncensored) | 2026-12-06 | Yes |
| [2026-12-06-spocks-research-desk-qwen4-update.md](2026-12-06-spocks-research-desk-qwen4-update.md) | `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` (Splash vs oMLX, nanoattention, Osaurus JANG, Harness Leaderboard, Looped Qwen4) | 2026-12-06 | Yes |
| [2026-12-06-web-macos-runners-landscape.md](2026-12-06-web-macos-runners-landscape.md) | Primary-source web cross-check (GitHub releases/PRs, HF cards, M5 Max benchmarks) | 2026-12-06 | Yes |
| [2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) | `spocks-research-desk/topics/self-hosting-llms-on-mac/README.md` | 2026-12-04 | Yes |
| [2026-12-04-spocks-research-desk-related-notes.md](2026-12-04-spocks-research-desk-related-notes.md) | `spocks-research-desk/topics/` (related local-inference topics) | 2026-12-04 | Yes |

## Related

- [Guidance](../guidance/README.md) — external expert consultations (also raw source)
- [Inbox](../inbox/README.md) — untriaged incoming requests
- [Wiki Index](../index.md)
- [Overview](../overview.md)
