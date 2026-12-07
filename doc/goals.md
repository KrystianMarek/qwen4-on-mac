# Goals

Long-horizon (north star) and short-horizon (current cycle) goals. When a goal
is met, move it to "Achieved"; when direction changes, revise it and note the
change in [log.md](log.md).

## North star (long horizon)

- Discover and maintain the empirical **Tok/s vs model quality Pareto frontier** for running the latest **Qwen4** models locally on this MacBook Pro M5 Max 128 GB across interactive chat, coding agents, and long-context workloads.
- Keep our daily-driver local inference configuration reproducible, evidence-backed (measured on this machine, not vendor claims), and updated as new Qwen4 checkpoints and Apple Silicon engines land.

## Current cycle (short horizon)

Epic: `q4m-frontier-cycle2` — *TensorFold sub-6-bit + abliterated Qwen4 quants frontier (after weight threat-screening)*

- [ ] `q4m-frontier-screen` — Research and build weight threat-screening methodology (format/container checks, weight-diff vs. stock, Microsoft-style behavioral trigger scan, runtime guardrails) — **prerequisite gate** before any abliterated quant is served. See [research note](sources/2026-12-07-abliterated-weight-threat-screening-research.md).
- [ ] `q4m-frontier-tf` — Benchmark TensorFold `1.3.10` TFQ sub-6-bit packs (`TFQ-Ultra-4.50bpw`, `TFQ-4.60`, `TFQ-4.05`) on Qwen4-35B-A3B Metal vs. the ADR-0001 baseline.
- [ ] `q4m-frontier-abliterated` — Evaluate abliterated Qwen4-35B-A3B quants for coding-agent usability (blocked by `q4m-frontier-screen`).
- Constraint: **no model autostart** on this system (manual `Splash.app` / CLI start only).

### Achieved (previous cycle)

Epic: `q4m-baseline` — *Find Qwen4-35B-A3B Tok/s vs quality sweet spot on M5 Max 128 GB* (closed 2026-12-07; ADR-0001 accepted)

- [x] `q4m-baseline-engines`, `q4m-baseline-speed`, `q4m-baseline-quality`, `q4m-baseline-pareto` — all complete; [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) accepted (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`).
- [x] `q4m-daily-driver-maxctx` — daily-driver runbook + 1M-context validation.
- [x] `q4m-byok-spike-quake` (+ playability, phase7) — 973-request sustained Droid BYOK spike, 0 failures; quake-metal spike concluded, remediation skipped by user decision.

## Achieved

- **2026-12-06:** Cross-checked macOS Qwen4 runner landscape online, dropped Ollama, and shortlisted `oMLX 0.8.5+`, `mlx-serve v26.12.2+`, `Splash 1.7.7+`, `TensorFold v1.3.10+` (native Metal `TFQ-Ultra-4.50bpw`), and `llama.cpp b12969+`.
- **2026-12-05:** Bootstrapped `qwen4-on-mac` from `ai-assisted-development`, wired `pre-commit` + `bd` (`q4m`), imported baseline Qwen4-on-Mac research and `bench/openai-bench.py` from `spocks-research-desk`.

## Related

- [overview.md](overview.md) · [status.md](status.md) · [index.md](index.md)
- [benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md)
- [considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md)
- [vision/](vision/README.md) · [plans/](plans/README.md)
