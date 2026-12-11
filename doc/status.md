# Status

Current progress snapshot — the narrative complement to `bd status`. Refresh on
any status change and during each [wiki-lint](runbooks/wiki-lint.md) pass. For
the live work queue, run `bd ready` and `bd status`.

_Last updated: 2026-12-11_

## In progress

- _No active blockers._ Cycle 1 6-bit baseline ([ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)) and Cycle 2 Gate 1 screening (`q4m-frontier-screen`) + 8-bit evaluation (`q4m-eval-8bit`) are **complete**.

## Done recently

- **2026-12-11:** Completed **`q4m-eval-8bit`** (8-bit `Cloudroom-8bit` GGUF + forensic diff + `hletrd` 8-bit MLX + `Splash 1.8.0` & `TensorFold 1.4.2` upgrades — [2026-12-10-8bit-cloudroom-gguf-eval.md](benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md)):
  - Built [`bench/gguf-forensic-diff.py`](../bench/gguf-forensic-diff.py) and proved across all 882 common tensors that `Cloudroom-8bit` stripped `blk.40.*` (MTP), left embeddings/routers/norms/layers `0–9` untouched, and applied a surgical **rank-4 Heretic orthogonalization** on layers `10–33` (`attn_output`, `ssm_out`, `ffn_down_exps`: **98.1%–98.8%** top-4 SVD energy).
  - Upgraded **Splash `1.7.7 -> 1.8.0`** (+25–30% 1.7k–14k throughput on stock `UD-Q6_K_XL`: **308.3 tok/s** decode, **5,685 tok/s** prefill, **44.25%** DFlash2 acceptance) and **TensorFold `1.3.10 -> 1.4.2`** (confirmed `.gguf` hard refusal and `MissingTensor` on `hletrd`'s unquantized BF16 hyper-connections in `weights.zig:116`).
  - Benchmarked `Cloudroom-8bit` on `Splash 1.8.0 + DFlash2` (**163–220 tok/s** `--weights original`, **252.6 tok/s** `--weights auto`, **41.30%** DFlash2 acceptance, **14/16** `coding_low`, **6/6** agent termination, **4/4** 153k retrieval, **0/6** refusals) and `hletrd-mlx-8bit` on `mlx-serve 26.12.2 --mtp` (**97–118 tok/s**, **12/12** tool calling `none` & `low`, **13/16** coding `none` & `low`, **4/4** 140k retrieval, **0/6** refusals). **Verdict:** retain ADR-0001 stock `UD-Q6_K_XL` on upgraded `Splash 1.8.0 + DFlash2` as the trusted daily driver.
- **2026-12-10:** Completed **`q4m-frontier-screen`** (Gate 1 weight threat-screening CLI tooling): installed `gguf-radar 0.1.9` and `modelaudit 0.2.61` via `uv tool`, baseline-scanned cached `UD-Q6_K_XL` and `oQ6e-mtp`, remote-prescanned shortlisted Cycle 2 abliterated repos ([2026-12-10-model-screening-cli-tooling.md](sources/2026-12-10-model-screening-cli-tooling.md)), and published [doc/runbooks/model-screening.md](runbooks/model-screening.md).

- **2026-12-07:** Validated the ADR-0001 daily driver under sustained 7-phase Droid BYOK multi-turn coding & playtest-iteration load (`q4m-byok-spike-quake`, `q4m-byok-spike-quake-playability`, `q4m-byok-spike-quake-phase7`): supervised `Qwen4-35B-A3B (Splash)` (`t6`) building and iterating a **9,132-LOC Rust + Metal Quake FPS** in [`spikes/quake-metal/`](../spikes/quake-metal/) using `mise` + `cargo` + `uv`/`pytest` (**973** Splash requests, **0** failures, **99.93%** prefix-cache reuse across 332.32M prompt tokens, **249.0 tok/s** decode, **114.4 ms** p50 TTFT, **83.16 GB** peak / **70.17 GB** end RAM / `0 B` spill at 67% context, **141/141** tests passing, three live `--idle-release 10m` wakes with **917,792 tokens** restored from SSD prefix cache), followed by a **CodeGraph architectural audit** (`15` files, `509` nodes, `1,811` edges) documenting 5 runtime bugs, 3 dependency cycles, 838 LOC dead/hallucinated code, and concrete guidance/guardrail lessons for `Qwen4-35B-A3B` — [2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md)).
- **2026-12-06:** Documented designated daily driver in [daily-driver-splash-qwen4.md](runbooks/daily-driver-splash-qwen4.md) + `README.md` + updated [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) to `--max-context 1024K`, and validated `Splash 1.7.7 + DFlash2` up to **1,006,108 real tokens** (**4/4** retrieval at 262k, 524k, and 1,006k, **0.11–0.18 s** cached TTFT, **140.1 tok/s** decode, **100.8 GB** peak RAM, **0 B** SSD spill — [2026-12-06-splash-1m-max-context.md](benchmarks/2026-12-06-splash-1m-max-context.md), `q4m-daily-driver-maxctx`).
- **2026-12-06:** Completed `q4m-baseline-quality` & `q4m-baseline-pareto`: implemented [`bench/quality-eval.py`](../bench/quality-eval.py) + self-tests, ran all 5 suites across all five 6-bit configurations + `--thinking-token-budget 2048` control ([2026-12-06-6bit-quality-eval.md](benchmarks/2026-12-06-6bit-quality-eval.md)), and recorded the default setup in [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`).

- **2026-12-06:** Cross-checked `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` ([2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md)), cloned all 6 relevant engine repos into gitignored `external/`, indexed them with `codegraph`, and documented code-verified findings in [qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md) (oMLX grammar-only auto-thinking-budget, TensorFold HTTP 400 on `presence_penalty`, Splash root `tokenizer.json` requirement, `mlx-serve --mlx-gguf` 3-way GGUF reuse, Harness Leaderboard `temperature=0.2` reasoning-loop trap, Looped Qwen4 exclusion).

- **2026-12-06:** Refreshed macOS runner shortlist from primary sources ([2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)): dropped Ollama, shortlisted **`TensorFold v1.3.10+`** (native Metal `TFQ-Ultra-4.50bpw` shipped Dec 5) and **`mlx-serve v26.12.2+`** (M5 NAX kernels), bumped **`Splash`** to `1.7.7+`, and incorporated the `gitmlxbench` coding-agent reliability finding (`oMLX` vs `llama.cpp`) into our protocol and `bd` tickets.
- **2026-12-05:** Initialized `qwen4-on-mac` from `ai-assisted-development`, imported `spocks-research-desk` baseline research and [`bench/openai-bench.py`](../bench/openai-bench.py), and opened epic `q4m-baseline`.

## Blocked / waiting

- `q4m-frontier-abliterated` is blocked by `q4m-frontier-weight-diff` (extend `bench/gguf-forensic-diff.py` to safetensors/MLX + assess DIY local abliteration before expanding beyond standalone localhost containment — see [research note](sources/2026-12-07-abliterated-weight-threat-screening-research.md)).
- `q4m-sub6bit-tensorfold` closed as superseded by `q4m-frontier-tf`.

## Next up (Cycle 2 frontier — `q4m-frontier-cycle2`)

1. **`q4m-frontier-tf` (P2, Ready — Track B, independent):** Run `modelaudit` check and benchmark upgraded **TensorFold `1.4.2`** TFQ sub-6-bit packs (`TFQ-4.60` 44.4 GB and/or `TFQ-Ultra-4.50bpw` 63 GiB) on Metal vs. ADR-0001 (`bench/smoke-test.py`, `bench/openai-bench.py` without `presence_penalty`, `macmon`, `bench/quality-eval.py`).
2. **`q4m-frontier-weight-diff` (P2, Ready — Track A Gate 2):** Extend [`bench/gguf-forensic-diff.py`](../bench/gguf-forensic-diff.py) to safetensors/MLX checkpoints + assess DIY local abliteration (`heretic` / `mlx-heretic`) as a zero-supply-chain-risk alternative.
3. **`q4m-frontier-abliterated` (P2, Blocked by Gate 2 — Track A Eval):** Evaluate additional screened or DIY-abliterated builds under runtime containment (`garak`/XSTest probes vs. ADR-0001).
4. **No model autostart:** the model is started manually (`Splash.app` menu bar or CLI); the `launchd` LaunchAgent option in the [daily-driver runbook](runbooks/daily-driver-splash-qwen4.md) is **not** adopted on this system.
5. Deferred/optional: stock `oQ8e-mtp` (8-bit) vs 6-bit; re-test `mlx-serve`/`oMLX` once DFlash2 support lands for `qwen4_exp`; quake-metal spike remediation (concluded & skipped per user decision).

## Related

- [goals.md](goals.md) · [log.md](log.md) · [index.md](index.md) · [overview.md](overview.md)
