# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-05_

## In progress

- _none yet — ready to start `q4m-baseline-engines`_

## Done recently

- Initialized `qwen4-on-mac` using `ai-assisted-development` (`adopt.sh`), pinned `.pre-commit-config.yaml` (incl. `ruff`, `markdownlint`, `shellcheck`), configured `bd` with prefix `q4m` and remote `git+ssh://git@git.gocy.org/internal/qwen4-on-mac.git`.
- Imported baseline Qwen4-on-Mac research from `spocks-research-desk` into [doc/sources/](sources/README.md) and [`bench/openai-bench.py`](../bench/openai-bench.py).
- Synthesized initial [Tok/s vs quality trade-offs](considerations/tok-s-vs-quality-tradeoffs.md) and [M5 Max benchmark protocol](benchmarks/qwen4-m5-max-protocol.md).
- Opened initial epic `q4m-baseline` with four dependency-linked tasks (`q4m-baseline-engines` -> `q4m-baseline-speed` & `q4m-baseline-quality` -> `q4m-baseline-pareto`).

## Blocked / waiting

- `q4m-baseline-speed` and `q4m-baseline-quality` are blocked on `q4m-baseline-engines`.
- `q4m-baseline-pareto` is blocked on `q4m-baseline-speed` and `q4m-baseline-quality`.

## Next up

1. Claim `q4m-baseline-engines`: install `oMLX`, `llama.cpp`, `Ollama`, and `Splash` on this M5 Max 128 GB and verify OpenAI-compatible serving + tool calling + `reasoning_effort` pass-through.
2. Execute `q4m-baseline-speed` using [`bench/openai-bench.py`](../bench/openai-bench.py) per [qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md).
3. Execute `q4m-baseline-quality` to measure real coding/tool/reasoning quality across the finalist quants and settings.

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
