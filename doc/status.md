# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-06_

## In progress

- _No active Cycle 1 blockers._ Core 6-bit baseline (`q4m-baseline-engines`, `q4m-baseline-speed`, `q4m-baseline-quality`, `q4m-baseline-pareto`) is **complete** with [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) accepted.

## Done recently

- **2026-12-06:** Validated the ADR-0001 daily driver under sustained 6-phase Droid BYOK multi-turn coding & playtest-remediation load (`q4m-byok-spike-quake`, `q4m-byok-spike-quake-playability`): supervised `Qwen4-35B-A3B (Splash)` (`t6`) building and overhauling a **7,410-LOC Rust + Metal Quake FPS** in [`spikes/quake-metal/`](../spikes/quake-metal/) using `mise` + `cargo` + `uv`/`pytest` (**747** Splash requests, **0** failures, **99.91%** prefix-cache reuse across 207.56M prompt tokens, **249.2 tok/s** decode, **113.2 ms** p50 TTFT, **83.16 GB** peak / **65.95 GB** end RAM / `0 B` spill at 54% context, **114/114** tests passing, two live `--idle-release 10m` wakes including a **409k-token SSD prefix-cache restore** — [2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md)).
- **2026-12-06:** Documented designated daily driver in [daily-driver-splash-qwen4.md](runbooks/daily-driver-splash-qwen4.md) + `README.md` + updated [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) to `--max-context 1024K`, and validated `Splash 1.7.7 + DFlash2` up to **1,006,108 real tokens** (**4/4** retrieval at 262k, 524k, and 1,006k, **0.11–0.18 s** cached TTFT, **140.1 tok/s** decode, **100.8 GB** peak RAM, **0 B** SSD spill — [2026-12-06-splash-1m-max-context.md](benchmarks/2026-12-06-splash-1m-max-context.md), `q4m-daily-driver-maxctx`).
- **2026-12-06:** Completed `q4m-baseline-quality` & `q4m-baseline-pareto`: implemented [`bench/quality-eval.py`](../bench/quality-eval.py) + self-tests, ran all 5 suites across all five 6-bit configurations + `--thinking-token-budget 2048` control ([2026-12-06-6bit-quality-eval.md](benchmarks/2026-12-06-6bit-quality-eval.md)), and recorded the default setup in [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`).

- **2026-12-06:** Cross-checked `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` ([2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md)), cloned all 6 relevant engine repos into gitignored `external/`, indexed them with `codegraph`, and documented code-verified findings in [qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md) (oMLX grammar-only auto-thinking-budget, TensorFold HTTP 400 on `presence_penalty`, Splash root `tokenizer.json` requirement, `mlx-serve --mlx-gguf` 3-way GGUF reuse, Harness Leaderboard `temperature=0.2` reasoning-loop trap, Looped Qwen4 exclusion).

- **2026-12-06:** Refreshed macOS runner shortlist from primary sources ([2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)): dropped Ollama, shortlisted **`TensorFold v1.3.10+`** (native Metal `TFQ-Ultra-4.50bpw` shipped Dec 5) and **`mlx-serve v26.12.2+`** (M5 NAX kernels), bumped **`Splash`** to `1.7.7+`, and incorporated the `gitmlxbench` coding-agent reliability finding (`oMLX` vs `llama.cpp`) into our protocol and `bd` tickets.
- **2026-12-05:** Initialized `qwen4-on-mac` from `ai-assisted-development`, imported `spocks-research-desk` baseline research and [`bench/openai-bench.py`](../bench/openai-bench.py), and opened epic `q4m-baseline`.

## Blocked / waiting

- `q4m-sub6bit-tensorfold` is parked (P3 optional follow-up if sub-6-bit evaluation or future >=6-bit TensorFold Metal builds are desired).

## Next up

1. Use the accepted [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) setup (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`) in real daily coding-agent workflows (e.g., Claude Code / OpenCode / Codex).
2. Optional follow-ups: test `oQ8e-mtp` (8-bit, 62 GB) vs 6-bit `UD-Q6_K_XL`, re-test `mlx-serve` / `oMLX` once DFlash2 support lands for `qwen4_exp`, or unpark `q4m-sub6bit-tensorfold`.

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
