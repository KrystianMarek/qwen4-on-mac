# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-06_

## In progress

- **`q4m-baseline-engines` & `q4m-baseline-speed` (4 of 5 Tier 1 engines done):** Completed Phase 2 GGUF sweep on `unsloth/Qwen4-35B-A3B-GGUF` `UD-Q6_K_XL` ([2026-12-06-phase2-gguf-splash-llama-mlx-serve.md](benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)). **`Splash 1.7.7 + DFlash2`** leads all decode & cache-reuse metrics (**246.4 → 235.6 tok/s** code decode from 1.7k to 130k context, **0.03–0.05 s** cached TTFT, **192.1 / 176.3 tok/s** thinking-on, **238–243 tok/s** even in exact BF16 KV mode); **`mlx-serve 26.12.2`** leads cold prefill past 14k (**4,906 → 3,442 tok/s**) and runs coolest (`90.3 °C`); **`oMLX 0.8.5`** leads MLX-native decode (**171.2 → 100.1 tok/s**); **`llama.cpp 2ed8d09`** (`draft-mtp`) is the low-power reliability oracle (`106.5 → 69.7 tok/s`, `0.03–0.06 s` cached TTFT). Remaining Tier 1 engine: **`TensorFold 1.3.10`** (`TensorFold/Qwen4-35B-A3B-TFQ-4.60`, 44.4 GB), then **`q4m-baseline-quality`**.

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
