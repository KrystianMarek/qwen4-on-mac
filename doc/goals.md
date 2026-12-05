# Goals

Long-horizon (north star) and short-horizon (current cycle) goals. When a goal
is met, move it to "Achieved"; when direction changes, revise it and note the
change in [log.md](log.md).

## North star (long horizon)

- Discover and maintain the empirical **Tok/s vs model quality Pareto frontier** for running the latest **Qwen4** models locally on this MacBook Pro M5 Max 128 GB across interactive chat, coding agents, and long-context workloads.
- Keep our daily-driver local inference configuration reproducible, evidence-backed (measured on this machine, not vendor claims), and updated as new Qwen4 checkpoints and Apple Silicon engines land.

## Current cycle (short horizon)

Epic: `q4m-baseline` — *Find Qwen4-35B-A3B Tok/s vs quality sweet spot on M5 Max 128 GB*

- [ ] `q4m-baseline-engines` — Install and smoke-test candidate engines (`oMLX`, `llama.cpp`, `Ollama`, `Splash`) with Qwen4-35B-A3B checkpoints.
- [ ] `q4m-baseline-speed` — Run standardized Tok/s benchmark sweep (`bench/openai-bench.py`) across engines, quants, prompt types (code/prose), context lengths (1k–131k), cache reuse, and concurrency.
- [ ] `q4m-baseline-quality` — Design and run a repeatable quality evaluation suite (greedy spec-decoding equivalence, tool calling, coding tasks, reasoning effort trade-offs, quant fidelity) on the top candidates.
- [ ] `q4m-baseline-pareto` — Synthesize speed + quality results into a Pareto frontier and record the default daily-driver setup as an ADR in [decisions/](decisions/README.md).

## Achieved

- **2026-12-05:** Bootstrapped `qwen4-on-mac` from `ai-assisted-development`, wired `pre-commit` + `bd` (`q4m`), imported baseline Qwen4-on-Mac research and `bench/openai-bench.py` from `spocks-research-desk`.

## Related

- [overview.md](overview.md) · [status.md](status.md) · [index.md](index.md)
- [benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md)
- [considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md)
- [vision/](vision/README.md) · [plans/](plans/README.md)
