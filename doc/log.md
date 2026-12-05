# Wiki Log

Append-only chronological record of wiki activity. **Newest entries at the top.**

Each entry starts with a consistent prefix so the log is greppable:

```
## [YYYY-MM-DD] <type> | <title>
```

Types: `ingest`, `decision`, `progress`, `lint`.
Timeline: `grep "^## \[" doc/log.md | head`.

---

## [2026-12-05] ingest | Baseline Qwen4-on-Mac research imported from spocks-research-desk

- Copied `spocks-research-desk/topics/self-hosting-llms-on-mac/README.md` verbatim into [doc/sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) and captured related topic pointers in [doc/sources/2026-12-04-spocks-research-desk-related-notes.md](sources/2026-12-04-spocks-research-desk-related-notes.md).
- Imported `bench/openai-bench.py` into [`bench/openai-bench.py`](../bench/openai-bench.py) (ruff-clean, standard-library-only).
- Synthesized initial wiki pages: [doc/overview.md](overview.md), [doc/goals.md](goals.md), [doc/status.md](status.md), [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md), and [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md), and registered all pages in [doc/index.md](index.md).

## [2026-12-05] progress | Project initialized from ai-assisted-development template

- Ran `adopt.sh` from `ai-assisted-development` into `qwen4-on-mac` on MacBook Pro M5 Max 128 GB (macOS 27.2.1).
- Wired merged `pre-commit` + `bd` hook, pinned `.pre-commit-config.yaml` (incl. `ruff`), renamed `bd` prefix to `q4m`, and created initial epic `q4m-baseline` with tasks `q4m-baseline-engines`, `q4m-baseline-speed`, `q4m-baseline-quality`, and `q4m-baseline-pareto`.
- Completed [AGENTS.md](../AGENTS.md) identity and conventions and removed the temporal initialization checklist.
