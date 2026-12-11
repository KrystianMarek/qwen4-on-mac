# Wiki Index

Master catalog of every page in this development-focused LLM Wiki. Read this
first when answering a query, then drill into the relevant pages. Update it on
every ingest (see [AGENTS.md → Project as an LLM Wiki](../AGENTS.md#project-as-an-llm-wiki)).

Status: ✅ live · 🚧 stub / planned

## Core wiki pages

| Page | Summary | Status |
|---|---|---|
| [overview.md](overview.md) | High-level idea: Qwen4 on M5 Max 128 GB, refreshed runner shortlist, repo goals | ✅ |
| [goals.md](goals.md) | Long-horizon (Tok/s vs quality Pareto frontier) and current cycle goals (`q4m-baseline`) | ✅ |
| [status.md](status.md) | Current progress snapshot, cross-linked to `bd` (`q4m`) | ✅ |
| [log.md](log.md) | Append-only chronological log of ingests / decisions / progress / lint | ✅ |
| [index.md](index.md) | This catalog | ✅ |

## Raw sources (immutable)

| Page / Area | Summary |
|---|---|
| [sources/](sources/README.md) | Requirements, transcripts, external references, research notes |
| [sources/2026-12-10-model-screening-cli-tooling.md](sources/2026-12-10-model-screening-cli-tooling.md) | 2026-12-10 Gate 1 CLI scanners (`gguf-radar 0.1.9`, `modelaudit 0.2.61`), stock baseline scans & remote pre-scans (`q4m-frontier-screen`) |
| [sources/2026-12-06-hf-qwen4-mac-builds-catalog.md](sources/2026-12-06-hf-qwen4-mac-builds-catalog.md) | 2026-12-06 live Hugging Face catalog of Mac-runnable 4-bit & 6-bit Qwen4 builds (stock + abliterated/uncensored, MLX/GGUF/TFQ/JANG) |
| [sources/2026-12-07-abliterated-weight-threat-screening-research.md](sources/2026-12-07-abliterated-weight-threat-screening-research.md) | 2026-12-07 weight threat-screening research for abliterated Qwen4 quants (ProjectDiscovery PoC, Microsoft AIRT scanner, 4-layer screening pipeline) — prerequisite for `q4m-frontier-abliterated` |
| [sources/2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md) | 2026-12-05/06 Spock's Research Desk update: Splash vs oMLX M5 Pro, nanoattention, Osaurus JANG, Qwen4 Harness Leaderboard, Looped Qwen4 (`unsupported`) |
| [sources/2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md) | 2026-12-06 web cross-check: TensorFold v1.3.10 Metal, mlx-serve v26.12.2 M5 NAX, Splash 1.7.7, gitmlxbench oMLX vs llama.cpp |
| [sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) | Day-0 Qwen4-35B-A3B on M5 Max 128 GB survey, engine table, quant quality, hardware math, recipes |
| [sources/2026-12-04-spocks-research-desk-related-notes.md](sources/2026-12-04-spocks-research-desk-related-notes.md) | Summary of related `spocks-research-desk` topics (local inference, exo, kernels, Spark DFlash2) |
| [guidance/](guidance/README.md) | External expert consultations (requests + responses) |
| [inbox/](inbox/README.md) | Untriaged incoming feature requests |

## Knowledge & decisions

| Page / Area | Summary |
|---|---|
| [architecture/](architecture/README.md) | System design, component / concept pages |
| [architecture/qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md) | CodeGraph & source analysis of 6 cloned Apple Silicon Qwen4 engines (`omlx`, `mlx-serve`, `splash`, `TensorFold`, `nanoattention`, `llama.cpp`) |
| [decisions/](decisions/README.md) | Architecture Decision Records (ADRs) |
| [decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) | Accepted default 6-bit `Qwen4-35B-A3B` setup on M5 Max 128 GB (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`) |
| [considerations/](considerations/README.md) | Open trade-offs, risks, unresolved questions |
| [considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md) | Open trade-offs across oMLX, mlx-serve, Splash, TensorFold, llama.cpp, quants, MTP/DFlash2, and reasoning effort |
| [vision/](vision/README.md) | Exploratory product ideas and future concepts |

## Execution & operations

| Page / Area | Summary |
|---|---|
| [plans/](plans/README.md) | Implementation plans and task tracking |
| [plans/2026-12-10-8bit-cloudroom-gguf-eval.md](plans/2026-12-10-8bit-cloudroom-gguf-eval.md) | Implementation plan for 8-bit `Cloudroom-8bit` GGUF evaluation on Splash & TensorFold compatibility (`q4m-eval-8bit`) |
| [plans/2026-12-06-6bit-quality-eval.md](plans/2026-12-06-6bit-quality-eval.md) | Implementation plan for 6-bit quality & coding-agent evaluation (`q4m-baseline-quality`) |
| [runbooks/](runbooks/README.md) | Operational procedures (incl. [wiki-lint](runbooks/wiki-lint.md)) |
| [runbooks/daily-driver-splash-qwen4.md](runbooks/daily-driver-splash-qwen4.md) | Designated daily-driver runbook (`Splash 1.7.7 + DFlash2`, `UD-Q6_K_XL`, full 1M context) |
| [runbooks/model-screening.md](runbooks/model-screening.md) | Gate 1 third-party checkpoint screening (`gguf-radar` + `modelaudit`) & runtime containment runbook |
| [development/](development/README.md) | Developer guides, setup, post-mortems |
| [benchmarks/](benchmarks/README.md) | E2E verification scenarios and benchmark runs |
| [benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md](benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md) | Complete 8-bit evaluation (`Cloudroom-8bit` GGUF on `Splash 1.8.0` & `llama.cpp`, forensic rank-4 Heretic weight diff vs stock `UD-Q6_K_XL`, `hletrd` 8-bit MLX on `mlx-serve 26.12.2 --mtp`, `TensorFold 1.4.2` checks; `q4m-eval-8bit`) |
| [benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md) | Sustained 973-request 7-phase Droid BYOK coding spike, playtest iterations & CodeGraph architectural audit (`spikes/quake-metal/`: 9,132-LOC Rust + Metal Quake FPS, 141/141 tests, 249.0 tok/s, audit + Qwen4 guidance lessons) |
| [benchmarks/2026-12-06-splash-1m-max-context.md](benchmarks/2026-12-06-splash-1m-max-context.md) | Designated daily driver (`Splash 1.7.7 + DFlash2`) max-context scaling test up to `1,006,108` real tokens (4/4 retrieval, `140 tok/s`, 0 B spill) |
| [benchmarks/2026-12-06-6bit-quality-eval.md](benchmarks/2026-12-06-6bit-quality-eval.md) | 5-suite 6-bit quality evaluation (greedy parity, tools, agent patches, coding `pass@1`, 36k/140k retrieval) across all 5 configs |
| [benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md](benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md) | Phase 2 GGUF sweep (`Splash 1.7.7 + DFlash2`, `llama.cpp`, `mlx-serve --mlx-gguf`) & 4-engine M5 Max 6-bit leaderboard |
| [benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md](benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md) | Phase 1 M5 Max speed sweep (1.7k–130k, reuse, thinking-on, c=1..8, prose, `macmon`): `oMLX 0.8.5` vs `mlx-serve 26.12.2` on `oQ6e-mtp` |
| [benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md](benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md) | First live M5 Max 128 GB smoke tests & 1k throughput readings on `oMLX 0.8.5` and `mlx-serve 26.12.2` (`oQ6e-mtp`) |
| [benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md) | Standardized Tok/s sweep and quality evaluation protocol for M5 Max 128 GB (Tier 1 shortlist) |

## Related

- [AGENTS.md](../AGENTS.md) — the wiki schema (conventions + ingest/query/lint workflows)
- Discrete work items live in `bd`; run `bd ready` / `bd status`.
