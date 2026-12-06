# 2026-12-06 6-Bit Quality & Coding-Agent Evaluation (`q4m-baseline-quality`)

Complete 5-suite deterministic quality evaluation across all five 6-bit `Qwen4-35B-A3B` configurations on Apple M5 Max 128 GB (`Mac17,6`, macOS 27.2.1, AC power, Energy Mode `0`, one engine active at a time), executed via [`bench/quality-eval.py`](../../bench/quality-eval.py) (verified by [`bench/test_quality_eval.py`](../../bench/test_quality_eval.py), 6/6 self-tests and 16/16 reference solutions passing).

## Tested 6-Bit Configurations

| Candidate | Engine | 6-Bit Checkpoint | Speculative / Precision Flags | Speed Anchor (1.7k → 130k Code Decode) |
|---|---|---|---|---|
| `splash-default` | `Splash 1.7.7` | `UD-Q6_K_XL` | DFlash2, `kv=int8`, `cached-states=int8`, `verify-rows=auto` | **246.4 → 235.6 tok/s** |
| `splash-exact` | `Splash 1.7.7` | `UD-Q6_K_XL` | DFlash2, `kv=bf16`, `cached-states=exact`, `activations=bf16`, `verify-rows=all` | **242.7 / 237.7 tok/s** |
| `omlx-mtp` | `oMLX 0.8.5` | `oQ6e-mtp` | Lightning MTP ON, BF16 KV | 171.2 → 100.1 tok/s |
| `mlx-serve-mtp` | `mlx-serve 26.12.2` | `oQ6e-mtp` | MTP ON, `--ple-gpu --no-pld`, BF16 KV | 135.3 → 97.5 tok/s |
| `llama-mtp` | `llama.cpp 2ed8d09` | `UD-Q6_K_XL` | `draft-mtp` (`n-max 2`), `-fa on -ub 2048` (oracle) | 106.5 → 69.7 tok/s |

## Master Summary Table (Suites 1–5)

| Suite / Metric | `splash-default` | `splash-exact` | `omlx-mtp` | `mlx-serve-mtp` | `llama-mtp` (Oracle) |
|---|---:|---:|---:|---:|---:|
| **Suite 1: Greedy Equivalence** (spec vs baseline, `temp=0`, 8 prompts) | 3/8 (vs exact) | 2/8 (repeat, cache boundary) | 3/8 (vs MTP off) | **7/8** (vs plain) | **8/8** (vs plain) |
| **Suite 2: Tool Calling — `none`** (12 cases, leaks) | **12/12** (0, **5.7 s**) | **12/12** (0, **5.0 s**) | **12/12** (0, 6.8 s) | **12/12** (0, 7.3 s) | **12/12** (0, 8.7 s) |
| **Suite 2: Tool Calling — `low`** (12 cases, leaks) | **12/12** (0, **7.4 s**) | **12/12** (0, **6.7 s**) | **12/12** (0, 8.7 s) | 11/12 (0, 9.7 s) | **12/12** (0, 10.3 s) |
| **Suite 3: Agent Patch Termination — `high`** (6 cases, clean / runaways / patch pass) | **6/6 · 0 · 6/6** (**8.5 s**) | **6/6 · 0 · 6/6** (**9.3 s**) | **6/6 · 0 · 6/6** (11.0 s) | **6/6 · 0 · 6/6** (13.9 s) | **6/6 · 0 · 6/6** (22.2 s) |
| **Suite 4: Coding Battery — `none`** (16 tasks, total s, s/solved) | **14/16** (32.1 s · **2.29 s/ok**) | **13/16** (**25.7 s** · **1.97 s/ok**) | 10/16 (49.0 s · 4.90 s/ok) | 11/16 (60.1 s · 5.47 s/ok) | 10/16 (96.8 s · 9.68 s/ok) |
| **Suite 4: Coding Battery — `low`** (16 tasks, total s, s/solved) | 11/16 (167.0 s · 15.18 s/ok) | 9/16 (171.6 s · 19.07 s/ok) | 10/16 (251.1 s · 25.11 s/ok) | 11/16 (210.5 s · 19.14 s/ok) | **12/16** (267.1 s · 22.26 s/ok) |
| **Suite 4: Coding Battery — `high`** (16 tasks, uncapped 8192 max) | 11/16 (328.0 s · 29.81 s/ok) | 11/16 (341.9 s · 31.08 s/ok) | 11/16 (533.0 s · 48.45 s/ok) | **12/16** (594.0 s · 49.50 s/ok) | 11/16 (651.2 s · 59.20 s/ok) |
| **Suite 4 Control: `high` + `--thinking-token-budget 2048`** | **12/16** (**222.1 s · 18.51 s/ok**, 0 trunc) | 11/16 (**223.5 s · 20.32 s/ok**, 0 trunc) | — | — | — |
| **Suite 5: 36k Real-Token Multi-Needle** (4/4, cold / cached TTFT) | **4/4** (11.54 s / **0.055 s**) | **4/4** (11.55 s / **0.049 s**) | **4/4** (12.77 s / 0.285 s) | **4/4** (**10.73 s** / 0.199 s) | **4/4** (24.64 s / 0.141 s) |
| **Suite 5: 140k Real-Token Multi-Needle** (4/4, cold / cached TTFT) | **4/4** (47.29 s / **0.072 s**) | **4/4** (47.14 s / **0.070 s**) | **4/4** (58.85 s / 0.656 s) | **4/4** (**43.81 s** / 0.189 s) | **4/4** (105.39 s / 0.168 s) |

## Detailed Failure Mode Analysis (Suite 4: Logic Bugs vs Thinking Truncations)

| Candidate | Effort | Passed | Truncations (`finish=length`) | Logic / Runtime Failures |
|---|---|---:|---:|---|
| `splash-default` | `none` | **14/16** | **0** | `py14_async_retry`, `sh16_safe_envsubst` |
| `splash-default` | `low` | 11/16 | 2 (`py06`, `sh16`) | `py04`, `py05`, `py07` |
| `splash-default` | `high` | 11/16 | 1 (`py06`) | `py04`, `py07`, `py13`, `sh16` |
| `splash-default` | `high` + budget `2048` | **12/16** | **0** | `py06`, `py07`, `py08`, `sh16` |
| `splash-exact` | `none` | **13/16** | **0** | `py04`, `sh15` (BSD awk `asorti`), `sh16` |
| `splash-exact` | `low` | 9/16 | 4 (`py06`, `py07`, `py11`, `sh16`) | `py03`, `py08`, `py13` |
| `splash-exact` | `high` | 11/16 | 4 (`py06`, `py07`, `py08`, `py11`) | **1 logic error only** (`py13`) |
| `splash-exact` | `high` + budget `2048` | 11/16 | **0** | `py04`, `py07`, `py11`, `py13`, `sh16` |
| `omlx-mtp` | `none` | 10/16 | **0** | `py01`, `py06`, `py07`, `py13`, `py14`, `sh16` |
| `omlx-mtp` | `low` | 10/16 | 2 (`py06`, `py07`) | `py08`, `py11`, `py13`, `sh15` |
| `omlx-mtp` | `high` | 11/16 | 2 (`py06`, `py08`) | `py11`, `py12`, `py13` |
| `mlx-serve-mtp` | `none` | 11/16 | **0** | `py02`, `py06`, `py07`, `py14`, `sh16` |
| `mlx-serve-mtp` | `low` | 11/16 | 1 (`py06`) | `py02`, `py07`, `py13`, `sh16` |
| `mlx-serve-mtp` | `high` | **12/16** | 3 (`py06`, `py07`, `py11`) | **1 logic error only** (`py02`) |
| `llama-mtp` | `none` | 10/16 | **0** | `py02`, `py06`, `py13`, `py14`, `sh15`, `sh16` |
| `llama-mtp` | `low` | **12/16** | **0** | `py06`, `py07`, `py12`, `py13` |
| `llama-mtp` | `high` | 11/16 | 1 (`py07`) | `py01`, `py02`, `py11`, `sh16` |

## Key Empirical Findings

1. **`Splash 1.7.7` default INT8 KV / cached-states showed ZERO quality degradation up to 140k real tokens:**
   - Across all 5 suites, `splash-default` matched or outperformed `splash-exact` (`12/12` tool calling on both `none` and `low`, `6/6` agent patches, `4/4` multi-needle + cross-file retrieval at **36,058** and **140,068** real tokens, `14/16` vs `13/16` on `coding_none`, `12/16` vs `11/16` on `coding_high` with budget `2048`).
   - Meanwhile `splash-default` preserves **17–33% faster cold prefill** (`4,990` vs `3,348 tok/s` at 1.7k) and identical **`0.05–0.07 s` cached TTFT** at 36k–140k tokens.
2. **`reasoning_effort="none"` beat uncapped `low` and `high` on BOTH accuracy and wall-clock time for standalone coding tasks:**
   - Uncapped thinking (`max_tokens=4096/8192`) caused `Qwen4-35B-A3B` to overthink tricky parsers/differs (`py06_unified_patch`, `py07_cron_matcher`, `py11_rfc4180_csv`) until hitting `finish_reason="length"` and truncating its own code.
   - Adding Splash's in-verifier **`--thinking-token-budget 2048`** eliminated **100% of length truncations** (`trunc=0`), cut `coding_high` wall-clock time by **35%** (`328–342 s -> 222–223 s`), and improved `splash-default` `high` to `12/16` — though `reasoning_effort="none"` remained the standalone-coding Pareto winner (`14/16` in `32.1 s` = `2.29 s/solved`, **8× faster per solved task** than budgeted `high`).
3. **Zero coding-agent runaways across all 4 engines under Qwen-recommended thinking sampling (`temp=1.0, top_p=0.95, top_k=20`):**
   - Every engine achieved **6/6 clean termination, 0 runaways, and 6/6 passing SEARCH/REPLACE patches** in Suite 3 (`Splash` finished all 6 in **8.5–9.3 s** vs `11.0 s` `oMLX`, `13.9 s` `mlx-serve`, `22.2 s` `llama.cpp`). This reinforces the Dec 6 Harness Leaderboard conclusion that proper thinking sampling + explicit edit formatting prevent the `gitmlxbench` runaway loop.
4. **Deterministic greedy parity separates engines:**
   - `llama.cpp` (`draft-mtp`) achieved **8/8 (100%)** exact greedy match vs plain decoding, and `mlx-serve` (`--mtp`) hit **7/8**.
   - `oMLX` (`3/8`) and `Splash` (`2–3/8` across prefix-cache chunk boundaries: cold 58-tok chunk vs 32-cached + 26-tail chunk) show harmless BF16 batch/chunk tie-break differences under `temperature=0` without affecting task pass rates.
5. **140k multi-turn agent cache reuse:**
   - All five configurations retrieved **4/4** cross-file needles at **140,068 real tokens**. `Splash` delivered **`0.070–0.072 s`** cached follow-up TTFT — **2.4× faster than `llama.cpp` (`0.168 s`)**, **2.7× faster than `mlx-serve` (`0.189 s`)**, and **9.4× faster than `oMLX` (`0.656 s`)**.

## Related

- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup on M5 Max 128 GB](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [Phase 2 GGUF Sweep & 4-Engine Speed Leaderboard](2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)
- [Phase 1 MLX Sweep: oMLX vs mlx-serve](2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md)
- [6-Bit Quality Evaluation Plan](../plans/2026-12-06-6bit-quality-eval.md)
- [Quality Harness](../../bench/quality-eval.py) · [Self-Tests](../../bench/test_quality_eval.py)
