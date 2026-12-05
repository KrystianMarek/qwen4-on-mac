# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-06_

## In progress

- _none yet — ready to start `q4m-baseline-engines` with refreshed Tier 1 shortlist_

## Done recently

- **2026-12-06:** Refreshed macOS runner shortlist from primary sources ([2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)): dropped Ollama, shortlisted **`TensorFold v1.3.10+`** (native Metal `TFQ-Ultra-4.50bpw` shipped Dec 5) and **`mlx-serve v26.12.2+`** (M5 NAX kernels), bumped **`Splash`** to `1.7.7+`, and incorporated the `gitmlxbench` coding-agent reliability finding (`oMLX` vs `llama.cpp`) into our protocol and `bd` tickets.
- **2026-12-05:** Initialized `qwen4-on-mac` from `ai-assisted-development`, imported `spocks-research-desk` baseline research and [`bench/openai-bench.py`](../bench/openai-bench.py), and opened epic `q4m-baseline`.

## Blocked / waiting

- `q4m-baseline-speed` and `q4m-baseline-quality` are blocked on `q4m-baseline-engines`.
- `q4m-baseline-pareto` is blocked on `q4m-baseline-speed` and `q4m-baseline-quality`.

## Next up

1. Claim `q4m-baseline-engines`: install `oMLX 0.8.5+`, `mlx-serve v26.12.2+`, `Splash 1.7.7+`, `TensorFold v1.3.10+` (`TFQ-Ultra-4.50bpw`), and `llama.cpp b12969+` on this M5 Max 128 GB and verify OpenAI-compatible serving, tool calling, and `reasoning_effort` pass-through.
2. Execute `q4m-baseline-speed` using [`bench/openai-bench.py`](../bench/openai-bench.py) per [qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md).
3. Execute `q4m-baseline-quality` to measure real coding, tool-calling, and coding-agent termination quality across the finalists.

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
