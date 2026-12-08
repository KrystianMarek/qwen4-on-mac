# Goals

Long-horizon (north star) and short-horizon (current cycle) goals. When a goal
is met, move it to "Achieved"; when direction changes, revise it and note the
change in [log.md](log.md).

## North star (long horizon)

- Discover and maintain the empirical **Tok/s vs model quality Pareto frontier** for running the latest **Qwen4** models locally on this MacBook Pro M5 Max 128 GB across interactive chat, coding agents, and long-context workloads.
- Keep our daily-driver local inference configuration reproducible, evidence-backed (measured on this machine, not vendor claims), and updated as new Qwen4 checkpoints and Apple Silicon engines land.

## Current cycle (short horizon)

Epic: `q4m-frontier-cycle2` — *Weight threat-screening, abliterated Qwen4 quants & TensorFold sub-6-bit frontier*

- [ ] `q4m-frontier-screen` (P1, Gate 1) — Set up local CLI model scanners (`gguf-radar` + `modelaudit` via `uv tool`), baseline-scan cached models, remote-prescan abliterated HF repos, and write `doc/runbooks/model-screening.md`. See [research note](sources/2026-12-07-abliterated-weight-threat-screening-research.md).
- [ ] `q4m-frontier-weight-diff` (P2, Gate 2 — blocked by `q4m-frontier-screen`) — Build `bench/weight-diff-audit.py` (row-outlier Z-scores + `arXiv:2612.02704` SVD projection residual vs. stock base) and assess DIY local abliteration (`heretic` / `mlx-heretic`).
- [ ] `q4m-frontier-abliterated` (P2 — blocked by `q4m-frontier-screen` & `q4m-frontier-weight-diff`) — Evaluate screened (or DIY-abliterated) `Qwen4-35B-A3B` builds under runtime containment (`bench/quality-eval.py` + `garak`/refusal probes + speed/RAM vs. ADR-0001).
- [ ] `q4m-frontier-tf` (P2, independent) — Benchmark TensorFold `1.3.10` TFQ sub-6-bit packs (`TFQ-4.60`, `TFQ-Ultra-4.50bpw`) on Qwen4-35B-A3B Metal vs. the ADR-0001 baseline (omitting `presence_penalty`).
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
