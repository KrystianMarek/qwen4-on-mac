# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-06_

## In progress

- **`q4m-baseline-engines` & `q4m-baseline-speed` (Phase 1 MLX done):** Completed full 1.7k–130k + reuse + thinking-on + concurrency + prose speed sweep on `oQ6e-mtp` comparing **`oMLX 0.8.5`** vs **`mlx-serve 26.12.2`** ([2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md](benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md)). `oMLX` led single-user decode (171.2 → 100.1 tok/s code, 124.2 tok/s 32k thinking-on); `mlx-serve` led cold prefill (+10–18.5%), 130k cached TTFT (**0.11 s vs 1.84 s**), c=2 concurrency (**110 vs 69 tok/s**), and thermals (90.3 vs 96.9 °C). Next: download `unsloth/Qwen4-35B-A3B-GGUF` `UD-Q6_K_XL` (52.2 GB) to benchmark `Splash 1.7.7 + DFlash2`, `llama.cpp`, and `mlx-serve --mlx-gguf`.

## Done recently

- **2026-12-06:** Cross-checked `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` ([2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md)), cloned all 6 relevant engine repos into gitignored `external/`, indexed them with `codegraph`, and documented code-verified findings in [qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md) (oMLX grammar-only auto-thinking-budget, TensorFold HTTP 400 on `presence_penalty`, Splash root `tokenizer.json` requirement, `mlx-serve --mlx-gguf` 3-way GGUF reuse, Harness Leaderboard `temperature=0.2` reasoning-loop trap, Looped Qwen4 exclusion).

- **2026-12-06:** Refreshed macOS runner shortlist from primary sources ([2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)): dropped Ollama, shortlisted **`TensorFold v1.3.10+`** (native Metal `TFQ-Ultra-4.50bpw` shipped Dec 5) and **`mlx-serve v26.12.2+`** (M5 NAX kernels), bumped **`Splash`** to `1.7.7+`, and incorporated the `gitmlxbench` coding-agent reliability finding (`oMLX` vs `llama.cpp`) into our protocol and `bd` tickets.
- **2026-12-05:** Initialized `qwen4-on-mac` from `ai-assisted-development`, imported `spocks-research-desk` baseline research and [`bench/openai-bench.py`](../bench/openai-bench.py), and opened epic `q4m-baseline`.

## Blocked / waiting

- `q4m-baseline-speed` and `q4m-baseline-quality` are blocked on `q4m-baseline-engines`.
- `q4m-baseline-pareto` is blocked on `q4m-baseline-speed` and `q4m-baseline-quality`.

## Next up

1. Finish `q4m-baseline-engines`: download `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (first anchor for `oMLX` + `mlx-serve`), `unsloth/Qwen4-35B-A3B-GGUF` `UD-Q6_K_XL` (for `Splash 1.7.7 + DFlash2`, `llama.cpp`, and `mlx-serve --mlx-gguf`), and `TensorFold/Qwen4-35B-A3B-TFQ-4.60`, then run [`bench/smoke-test.py`](../bench/smoke-test.py) against each engine.
2. Execute `q4m-baseline-speed` using [`bench/openai-bench.py`](../bench/openai-bench.py) per [qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md).
3. Execute `q4m-baseline-quality` to measure real coding, tool-calling, and coding-agent termination quality across the finalists.

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
