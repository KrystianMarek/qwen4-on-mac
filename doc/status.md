# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-06_

## In progress

- **`q4m-baseline-quality` (Planning — awaiting approval):** Cycle 1 scoped to **6-bit quants (`UD-Q6_K_XL` and `oQ6e-mtp`)** because all 4 verified engines already hit 100–246 tok/s single-stream at 6-bit; sub-6-bit TensorFold (`TFQ-4.60`) deferred to `q4m-sub6bit-tensorfold`. Saved quality evaluation plan in [2026-12-06-6bit-quality-eval.md](plans/2026-12-06-6bit-quality-eval.md) covering 5 programmatic suites across `Splash 1.7.7 + DFlash2` (default INT8 KV vs exact BF16 KV), `oMLX 0.8.5`, `mlx-serve 26.12.2`, and `llama.cpp 2ed8d09`.

## Done recently

- **2026-12-06:** Cross-checked `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` ([2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md)), cloned all 6 relevant engine repos into gitignored `external/`, indexed them with `codegraph`, and documented code-verified findings in [qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md) (oMLX grammar-only auto-thinking-budget, TensorFold HTTP 400 on `presence_penalty`, Splash root `tokenizer.json` requirement, `mlx-serve --mlx-gguf` 3-way GGUF reuse, Harness Leaderboard `temperature=0.2` reasoning-loop trap, Looped Qwen4 exclusion).

- **2026-12-06:** Refreshed macOS runner shortlist from primary sources ([2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)): dropped Ollama, shortlisted **`TensorFold v1.3.10+`** (native Metal `TFQ-Ultra-4.50bpw` shipped Dec 5) and **`mlx-serve v26.12.2+`** (M5 NAX kernels), bumped **`Splash`** to `1.7.7+`, and incorporated the `gitmlxbench` coding-agent reliability finding (`oMLX` vs `llama.cpp`) into our protocol and `bd` tickets.
- **2026-12-05:** Initialized `qwen4-on-mac` from `ai-assisted-development`, imported `spocks-research-desk` baseline research and [`bench/openai-bench.py`](../bench/openai-bench.py), and opened epic `q4m-baseline`.

## Blocked / waiting

- `q4m-baseline-quality` is awaiting plan approval on [2026-12-06-6bit-quality-eval.md](plans/2026-12-06-6bit-quality-eval.md).
- `q4m-baseline-pareto` is blocked on `q4m-baseline-quality`.
- `q4m-sub6bit-tensorfold` is parked (optional follow-up if sub-6-bit evaluation is desired later).

## Next up

1. Approve [2026-12-06-6bit-quality-eval.md](plans/2026-12-06-6bit-quality-eval.md) and implement `bench/quality-eval.py` + self-tests.
2. Run Suites 1–5 across all 5 six-bit configurations (`splash-default`, `splash-exact`, `omlx-mtp`, `mlx-serve-mtp`, `llama-mtp`).
3. Complete `q4m-baseline-pareto` with the empirical Tok/s vs quality Pareto frontier and default setup ADR.

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
