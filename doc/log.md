# Wiki Log

Append-only chronological record of wiki activity. **Newest entries at the top.**

Each entry starts with a consistent prefix so the log is greppable:

```
## [YYYY-MM-DD] <type> | <title>
```

Types: `ingest`, `decision`, `progress`, `lint`.
Timeline: `grep "^## \[" doc/log.md | head`.

---

## [2026-12-06] progress | Smoke-tested oMLX 0.8.5 & mlx-serve 26.12.2 on Qwen4-35B-A3B-oQ6e-mtp

- Finished downloading `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (48.7 GB) and ran [`bench/smoke-test.py`](../bench/smoke-test.py) + 3-run 1k throughput checks on `oMLX 0.8.5` (MTP on: 179.8 tok/s decode / 4,009 prefill; MTP off: 121.0 / 4,158) and `mlx-serve 26.12.2` M5 NAX (MTP on `--no-pld`: 165.9 tok/s decode / 4,619 prefill; plain: 113.6 / 4,612).
- Recorded results and 4 operational catches (`trust_remote_code: true` for oMLX, `"reasoning_effort": "none"` cross-engine thinking-off contract, prompt-copy drafting parity, and `mlx-serve` `qwen4_exp` DFlash2 plugin gap) in [doc/benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md](benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md); updated [`bench/smoke-test.py`](../bench/smoke-test.py) and [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md).

## [2026-12-06] ingest | Cataloged live Hugging Face Qwen4 4-bit & 6-bit Mac builds

- Queried Hugging Face Hub API (229 Qwen4 repos) and documented Mac-runnable 4-bit & 6-bit builds (stock + abliterated/uncensored across MLX, GGUF, TensorFold TFQ, and Osaurus JANG) in [doc/sources/2026-12-06-hf-qwen4-mac-builds-catalog.md](sources/2026-12-06-hf-qwen4-mac-builds-catalog.md).
- Corrected official TensorFold HF repo IDs in [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md) and [doc/status.md](status.md) (`TensorFold/Qwen4-35B-A3B-TFQ-4.60` / `TFQ-4.05`, plus community `aakaashj/Qwen4-35B-A3B-TFQ-Ultra`), and recorded `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` as the staged #1 starting checkpoint.

## [2026-12-06] ingest | Cross-checked Spock's Research Desk Dec 5-6 updates & CodeGraph-analyzed 6 engine repos

- Ingested `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` into [doc/sources/2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md) (Splash 1.7.7 vs oMLX M5 Pro, `nanoattention` v0.3.71, `Osaurus` JANG, Qwen4 Harness Leaderboard `temperature=0.2` loop trap, Looped Qwen4 `unsupported`).
- Cloned `omlx`, `mlx-serve`, `splash`, `TensorFold`, `nanoattention`, and `llama.cpp` into gitignored `external/`, indexed all 6 with `codegraph`, and captured source-verified architectural findings in [doc/architecture/qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md).
- Installed all 5 Tier 1 engines (`oMLX 0.8.5`, `mlx-serve 26.12.2`, `Splash 1.7.7`, `TensorFold 1.3.10`, `llama.cpp 2ed8d09`) + `macmon` + `hf` CLI, added [`bench/smoke-test.py`](../bench/smoke-test.py), and refined [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md) and [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md).

## [2026-12-06] ingest | Refreshed macOS Qwen4 runner shortlist (dropped Ollama, shortlisted TensorFold & mlx-serve)

- Captured 2026-12-06 web cross-check in [doc/sources/2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md): TensorFold `v1.3.10` now serves `Qwen4-35B-A3B-TFQ-Ultra-4.50bpw` natively on Metal (released Dec 5), `mlx-serve v26.12.2` added M5 NAX kernels beating `oMLX` on prefill/TTFT/cache/8-user concurrency, `Splash 1.7.7` added end-of-reply agent caching, and `gitmlxbench` uncovered a coding-agent reasoning-runaway divergence between `oMLX` and `llama.cpp`.
- Dropped `Ollama` from Cycle 1 and updated [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md), [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md), [doc/overview.md](overview.md), [doc/goals.md](goals.md), [doc/status.md](status.md), [doc/index.md](index.md), [AGENTS.md](../AGENTS.md), and `bd` tickets `q4m-baseline-{engines,speed,quality}`.

## [2026-12-05] ingest | Baseline Qwen4-on-Mac research imported from spocks-research-desk

- Copied `spocks-research-desk/topics/self-hosting-llms-on-mac/README.md` verbatim into [doc/sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) and captured related topic pointers in [doc/sources/2026-12-04-spocks-research-desk-related-notes.md](sources/2026-12-04-spocks-research-desk-related-notes.md).
- Imported `bench/openai-bench.py` into [`bench/openai-bench.py`](../bench/openai-bench.py) (ruff-clean, standard-library-only).
- Synthesized initial wiki pages: [doc/overview.md](overview.md), [doc/goals.md](goals.md), [doc/status.md](status.md), [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md), and [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md), and registered all pages in [doc/index.md](index.md).

## [2026-12-05] progress | Project initialized from ai-assisted-development template

- Ran `adopt.sh` from `ai-assisted-development` into `qwen4-on-mac` on MacBook Pro M5 Max 128 GB (macOS 27.2.1).
- Wired merged `pre-commit` + `bd` hook, pinned `.pre-commit-config.yaml` (incl. `ruff`), renamed `bd` prefix to `q4m`, and created initial epic `q4m-baseline` with tasks `q4m-baseline-engines`, `q4m-baseline-speed`, `q4m-baseline-quality`, and `q4m-baseline-pareto`.
- Completed [AGENTS.md](../AGENTS.md) identity and conventions and removed the temporal initialization checklist.
