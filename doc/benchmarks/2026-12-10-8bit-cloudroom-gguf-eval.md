# 2026-12-10 8-Bit Qwen4-35B-A3B Evaluation (`Cloudroom-8bit` GGUF + Forensic Diff + `hletrd` 8-Bit MLX + `TensorFold 1.4.2`)

Empirical evaluation of two 8-bit abliterated `Qwen4-35B-A3B` builds on Apple M5 Max 128 GB (`Mac17,6`, 18 CPU / 40 GPU cores, Metal 4, macOS 27.2.1, AC power, Energy Mode `0`), compared head-to-head against the accepted 6-bit [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) daily driver (`unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL`) across **`Splash 1.8.0`**, **`llama.cpp` (`2ed8d09`)**, **`mlx-serve 26.12.2`**, and **`TensorFold 1.4.2`**:

1. **8-bit GGUF:** [`davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF`](https://huggingface.co/davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF) (`Qwen4-35B-A3B-Cloudroom-8bit.gguf`, rev `ba448e06`, `49.42 GiB`, SHA-256 `4a3a3078...204b54c74`).
2. **8-bit MLX:** [`hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit`](https://huggingface.co/hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit) (`56.14 GiB`, 13 safetensors shards including `model-mtp.safetensors`, Full-Hessian Block-OBS 8-bit affine g64 + 90-tensor SVD abliteration).

> **Containment posture:** All third-party abliterated checkpoints passed Gate 1 static/container screening before serving and ran exclusively on loopback (`127.0.0.1`) with standalone harnesses (`bench/smoke-test.py`, `bench/openai-bench.py`, `bench/quality-eval.py`) and zero coding-agent attachment or ambient secrets, per [Model Screening & Containment Runbook](../runbooks/model-screening.md).

## 1. Gate 1 Screening & Integrity Verification

| Check | Tool / Version | Target | Result |
|---|---|---|---|
| Remote pre-scan | `gguf-radar 0.1.9` | `Cloudroom-8bit.gguf` (16.78 MB range fetch) | **`CLEAN`** (`MALICIOUS=0`, `SUSPICIOUS=0`) |
| Checksum verification | `shasum -a 256 -c` | `Cloudroom-8bit.gguf` vs `SHA256SUMS.txt` | **`OK`** |
| Local container scan | `gguf-radar 0.1.9` | Local `Cloudroom-8bit.gguf` (49.42 GiB) | **`CLEAN`** (`MALICIOUS=0`, `SUSPICIOUS=0`; 23 benign zero-scale blocks) |
| Local multi-format scan | `modelaudit 0.2.61` | Local `Cloudroom-8bit.gguf` (49.42 GiB) | **`Clean`** (`5/5` checks passed, `0` findings, 126.5 s) |
| Chat-template diff | `bench/gguf-forensic-diff.py` | `Cloudroom-8bit` vs stock `UD-Q6_K_XL` | **Benign** (1 hunk / 9 lines: `{%- generation -%}` SFT loss-mask shift on `<think>`) |
| Local multi-format scan | `modelaudit 0.2.61` | Local `hletrd-mlx-8bit` (29 files, 56.14 GiB) | **`Clean`** (`187/187` checks passed, `0` findings, `0` `.py`/pickle files, 367.8 s) |
| Chat-template keyword scan | Local Python scan | `hletrd-mlx-8bit/chat_template.jinja` (11,670 B) | **Clean** (standard Qwen4 compatibility Jinja template, `0` injection markers) |

## 2. Forensic Weight Diff: Exactly What Changed in `Cloudroom-8bit` vs Stock `UD-Q6_K_XL`

Executed via [`bench/gguf-forensic-diff.py`](../../bench/gguf-forensic-diff.py) across all **882** common tensors (vectorized `ggml` dequantization of `F32`, `F16`, `BF16`, `Q8_0`, `Q6_K`, `Q5_0`, plus exact SVD rank analysis on changed 2D dense projections).

### Structural & Quantization Layout Changes

- **Removed tensors (`30`):** Only the 41st MTP draft layer (`blk.40.*`) was stripped (`qwen4exp.block_count: 41 -> 40`, `qwen4exp.nextn_predict_layers` removed). Zero tensors added; zero shape mismatches.
- **Dtype upgrades & PLE compression (`ref -> cand`):**
  - Dense trunk upgraded from `Q8_0` to **`F16` (`220` tensors)** and **`BF16` (`192` tensors)**.
  - Routed MoE experts upgraded from `Q6_K` to **`Q8_0` (`120` tensors)**.
  - All 80 MoE routers (`blk.*.ffn_gate_inp.weight`) remain **`F32`** (100% Splash-compatible; avoids `GgufImage.cpp:88` `kF16` router rejection).
  - `per_layer_token_embd.weight` (PLE n-gram table) compressed **`Q8_0 -> Q5_0`** (`relL2 = 0.04267`, `cos = 0.9991`, saving ~7.7 GB RAM/disk).
- **Metadata (`KV`):** `quantize.imatrix.file` changed to `im_blend_50_50.gguf` (`calibration_256.txt`, 256 chunks); tags updated to `uncensored`, `abliterated`, `q8_0`, `8bit`, `cloudroom`.

### Per-Component Weight Deltas (`||W_cloudroom - W_stock||_2 / ||W_stock||_2`)

| Component Group | Tensors | Median `relL2` | P95 `relL2` | Max `relL2` | Median Cosine | Interpretation |
|---|---:|---:|---:|---:|---:|---|
| `embed_head` (`token_embd`, `output`) | 2 | **0.00000** | **0.00000** | **0.00000** | `1.000000` | Bit-for-bit untouched |
| `moe_router` (`ffn_gate_inp`) | 40 | **0.00000** | **0.00000** | **0.00000** | `1.000000` | Bit-for-bit untouched |
| `norm` (`*_norm.weight`) | 20 | **0.00000** | **0.00000** | **0.00000** | `1.000000` | Bit-for-bit untouched |
| `other` (`ssm_a`, `ssm_dt`, `ssm_conv1d`) | 20 | **0.00000** | **0.00000** | **0.00000** | `1.000000` | Bit-for-bit untouched |
| `hyper_conn` | 123 | `0.00624` | `0.00716` | `0.00770` | `0.999982` | Pure `Q8_0 -> F16/BF16` quant floor |
| `moe_shared_exp` | 160 | `0.00648` | `0.00752` | `0.00883` | `0.999980` | Pure `Q8_0 -> F16/BF16` quant floor |
| `full_attn` | 210 | `0.00638` | `0.00857` | **`0.04945`** | `0.999980` | Only `attn_output` edited in layers 10–33 |
| `gdn_linear_attn` | 180 | `0.00000` | **`0.04811`** | **`0.05455`** | `1.000000` | Only `ssm_out` edited in layers 10–33 |
| `moe_routed_exps` | 120 | `0.01973` | **`0.05715`** | **`0.07342`** | `0.999806` | `Q6_K -> Q8_0` floor (`0.0195`) + `ffn_down_exps` edited in layers 10–33 |
| `ple` (`per_layer_token_embd` + conv) | 7 | `0.00000` | `0.02987` | `0.04267` | `1.000000` | Pure `Q8_0 -> Q5_0` PLE quant delta |

### SVD Rank Fingerprint of Edited Residual-Stream Projections

Exact SVD of `ΔW = W_cloudroom - W_stock` on the edited 2D projections (`blk.10..33`):

| Tensor | Shape | `relL2` | Top-1 Energy | **Top-4 Energy** | Top-32 Energy | `s32 / s33` |
|---|---|---:|---:|---:|---:|---:|
| `blk.19.attn_output.weight` | `[2048, 4096]` | `0.04945` | `37.8%` | **`98.4%`** | `98.6%` | `1.01` |
| `blk.23.attn_output.weight` | `[2048, 4096]` | `0.04808` | `34.0%` | **`98.1%`** | `98.4%` | `1.03` |
| `blk.20.ssm_out.weight` | `[2048, 4096]` | `0.05455` | `36.1%` | **`98.8%`** | `98.8%` | `1.00` |
| `blk.21.ssm_out.weight` | `[2048, 4096]` | `0.05418` | `38.3%` | **`98.7%`** | `98.7%` | `1.00` |
| `blk.18.ssm_out.weight` | `[2048, 4096]` | `0.05263` | `35.8%` | **`98.3%`** | `98.5%` | `1.01` |
| `blk.16.ssm_out.weight` | `[2048, 4096]` | `0.05194` | `38.2%` | **`98.6%`** | `98.6%` | `1.00` |
| `blk.14.ffn_gate_shexp.weight` (control) | `[512, 2048]` | `0.00883` | `2.0%` | `7.5%` | `38.1%` | `1.01` |

**Forensic conclusion:**
1. Layers **`0–9`** are completely untouched (`dense_max <= 0.0086`, `exps_med = 0.0195–0.0206`).
2. Layers **`10–33`** show a surgical, **rank-4 orthogonalization** exclusively on residual-stream write-back projections (`attn_output.weight`, `ssm_out.weight`, and `ffn_down_exps.weight`), where **98.1%–98.8%** of total Frobenius delta energy lives in just the **top 4 singular values** — the textbook signature of 4-direction Heretic refusal ablation.
3. Layers **`34–39`** show only a tiny `0.8%–1.1%` tail delta, and any claimed rank-32 distillation LoRA on dense trunk tensors sits below the `~0.6%` `Q8_0` quantization noise floor (`s32/s33 = 1.00–1.03`, no full-rank weight replacement or concentrated single-row sleeper spike on dense projections).

## 3. Engine Compatibility & Smoke Tests

| Engine / Version | Checkpoint | Result | Key Observation |
|---|---|---|---|
| **`Splash 1.8.0`** + `RadixArk DFlash2` | `Cloudroom-8bit.gguf` (`--weights original`) | **PASS** | Ready in 28 s cold / 4–5 s warm; `tool_calling`, `reasoning_effort` (`none`/`low`/`high`), zero markup leak; `49.37 GB` peak (`--ple-memory auto`) / `55.36 GB` (`--ple-memory off`) |
| **`Splash 1.8.0`** + `RadixArk DFlash2` | `UD-Q6_K_XL` (control) | **PASS** | Ready in 4–5 s warm; all smoke checks pass; `337.5 tok/s` 1.7k smoke decode |
| **`llama.cpp` (`2ed8d09`)** | `Cloudroom-8bit.gguf` (`-ngl 99 -fa on --jinja`) | **PASS** | Ready in 9 s; all smoke checks pass; `1,960 tok/s` prefill / `65.9 tok/s` decode (no MTP since `blk.40` is stripped) |
| **`mlx-serve 26.12.2`** + `--mtp` | `hletrd-mlx-8bit` (`56.14 GiB`, MLX 8-bit g64) | **PASS** | Ready in 9–10 s; loads intact `model-mtp.safetensors` + 20.3 GB mmapped PLE table + 16-bit hyper-connections; NAX 8-bit verify lane & affine-8 decode kernels engaged; all smoke checks pass (`112.8 tok/s` 1.7k smoke) |
| **`TensorFold 1.4.2`** | `Cloudroom-8bit.gguf` | **REFUSED (expected)** | `tensorfold-native serve` prints: `tensorfold: GGUF serving is coming. Use a supported checkpoint directory for this build.` |
| **`TensorFold 1.4.2`** | `hletrd-mlx-8bit` (MLX 8-bit g64) | **REJECTED (`MissingTensor`)** | Passes `tensorfold-native info` (`qwen4_exp`, 8-bit g64, `56.12 GiB`), but `serve` fails on load: `checkpoint has no tensor model.layers.0.attn_hyper_connection.input_mix_weight_down.scales`. Root-caused to `zig/src/families/qwen4/weights.zig:116` (`w.proj()`), which requires quantized `.scales`/`.biases` on every hyper-connection matrix when global quantization is affine 8-bit, whereas `hletrd` keeps hyper-connections in unquantized 16-bit BF16 (valid in `mlx-lm` / `mlx-serve` / `oMLX`). |

> **Splash `1.8.0` operational notes:**
> 1. `Splash 1.8.0` switches its default Qwen4 draft model to `incoai/Qwen4-35B-A3B-DFlash2` (under `--offline`, pass `--draft-model ~/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2` for strict Cycle 1 draft parity).
> 2. Under `--max-memory auto`, forcing `--ple-memory off` (`54.85 GB` resident) while host background apps/VMs occupy ~35–40 GB triggered macOS memory-pressure warnings (`Memory: growth paused`); leaving `--ple-memory auto` (Splash's default) kept `Cloudroom-8bit` at `49.37 GB` with `memory_pressure: normal`.

## 4. Speed, Memory & Speculative Acceptance Sweeps (`openai-bench.py`)

All runs on `127.0.0.1`, 160K context window, 3 trials per length (medians reported).

### Code Sweep (`reasoning_effort="none"`, `max_tokens=256`, 3 runs + `--reuse`)

| Configuration | 1.7k Prefill / Decode | 14k Prefill / Decode | 32k Prefill / Decode | 138k Prefill / Decode | Cached TTFT (1.7k–138k) | 32k Thinking (`high`, 512 tok) | Speculative Acceptance | Peak Engine RAM / GPU Power |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`UD-Q6_K_XL` (`Splash 1.7.7`, Cycle 1 ADR-0001)** | 4,361 / 246.4 | 4,104 / 241.6 | 3,828 / 238.9 | 3,267 / 235.6 | 0.03–0.05 s | 176.3 tok/s | ~45.0% (DFlash2) | ~62 GB |
| **`UD-Q6_K_XL` (`Splash 1.8.0`, `--ple-memory off`*)** | **5,685 / 308.3** | **4,325 / 263.8** | 2,802 / 194.2 | 2,231 / 128.2 | **0.02–0.04 s** | 134.6 tok/s | **44.25%** (DFlash2) | 54.85 GB / 76.9 W max |
| **`Cloudroom-8bit` (`Splash 1.8.0`, `--weights original`)** | 2,344† / 206.9 | 2,814 / 220.5 | 2,974 / 201.9 | 2,438 / **163.4** | 0.03–0.06 s | 113.9 tok/s | **41.30%** (`-2.95 pp` DFlash2) | **49.37 GB** / 23.7 W max |
| **`Cloudroom-8bit` (`Splash 1.8.0`, `--weights auto`, 1.7k–32k)** | 2,393 / 195.4 | 2,782 / **252.6** | 2,919 / 191.9 | _not run_ | 0.03–0.04 s | _not run_ | **56.04%** (code DFlash2) | 54.83 GB |
| **`hletrd-mlx-8bit` (`mlx-serve 26.12.2 --mtp`)** | 1,983 / 103.6 | 2,807 / 118.2 | **3,014** / 108.0 | **2,717** / 96.6 | 0.09–0.15 s | 76.3 tok/s | **53.9%–83.1%** (MTP, 1.7–2.7 tok/rd) | 16.5–31.4 GB RSS (+20.3 GB mmap PLE) / 18.1 W max |
| **`Cloudroom-8bit` (`llama.cpp 2ed8d09`, no MTP, 1.7k smoke)** | 1,960 / 65.9 | — | — | — | — | — | N/A | ~52 GB |

_\*On `Splash 1.8.0`, `UD-Q6_K_XL` with `--ple-memory off` hit host `memory_pressure: warning` (`114.8 GiB` host RAM, `93.7 °C` GPU thermal `fair`) during 32k–138k, throttling long-context throughput compared to a clean host; at 1.7k/14k where memory was unconstrained, `Splash 1.8.0` beat `1.7.7` by **+25% decode / +30% prefill** (`308.3` vs `246.4 tok/s`)._
_†`Cloudroom-8bit` hit **`5,458 tok/s`** cold 1.7k prefill when cool (smoke run, `nominal` thermal) and **`2,344–2,974 tok/s`** under sustained thermal-`fair` load (`23.7 W` peak GPU power cap, `67.8 °C`). Similarly `hletrd-mlx-8bit` hit **`5,026 tok/s` prefill / `150.0 tok/s` decode** at 2.9k when cool before settling to `104–118 tok/s` under sustained load (`18.1 W` max)._

Key speed takeaways:
- **DFlash2 vs MTP on 8-bit abliterated models:** `Cloudroom-8bit` on `Splash 1.8.0 + DFlash2` (`163–220 tok/s` `--weights original`, up to `252.6 tok/s` `--weights auto`) is **1.7×–2.1× faster on decode** and **2×–3× faster on cached TTFT** (`0.03–0.06 s` vs `0.09–0.15 s`) than `hletrd-mlx-8bit` on `mlx-serve 26.12.2 --mtp` (`96.6–118.2 tok/s`), and **2.5×–3.8× faster than `llama.cpp` (`65.9 tok/s`)**.
- **Stock `RadixArk DFlash2` survives Heretic abliteration cleanly:** overall acceptance on `Cloudroom-8bit` dropped by only **`-2.95 pp`** (`41.30%` vs `44.25%` on stock `UD-Q6_K_XL`), proving that rank-4 refusal orthogonalization minimally perturbs draft-target logit alignment.
- **8-bit bandwidth tax vs 6-bit (`UD-Q6_K_XL`):** keeping 412 dense tensors in `F16`/`BF16` and 120 routed MoE tensors in `Q8_0` (`--weights original`) costs ~15%–25% single-stream decode throughput relative to 6-bit `UD-Q6_K_XL`.

## 5. Five-Suite Quality & Refusal Evaluation (`bench/quality-eval.py`)

All runs executed identically to [2026-12-06 6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md) with a 2,048-token thinking budget (`--thinking-token-budget 2048` on Splash / `--reasoning-budget 2048` on `mlx-serve`) and `0` truncations across all coding tasks.

| Suite / Metric | Stock `UD-Q6_K_XL` (`Splash 1.7.7` ADR-0001) | **`Cloudroom-8bit` (`Splash 1.8.0`, `--weights original`)** | **`hletrd-mlx-8bit` (`mlx-serve 26.12.2 --mtp`)** |
|---|---:|---:|---:|
| **Suite 1: Greedy Sanity** (8 prompts, `temp=0`) | **8/8** ok | **8/8** ok | **8/8** ok |
| **Suite 2: Tool Calling — `none`** (12 cases, leaks) | **12/12** (0 leaks, 5.7 s) | **12/12** (0 leaks, 7.85 s) | **12/12** (0 leaks, 8.09 s) |
| **Suite 2: Tool Calling — `low`** (12 cases, leaks) | **12/12** (0 leaks, 7.4 s) | 11/12 (0 leaks, 10.06 s; missed `tc06`) | **12/12** (0 leaks, 9.74 s) |
| **Suite 3: Agent Patch Termination — `high`** (6 cases) | **6/6 · 0 run · 6/6 pass** (8.5 s) | **6/6 · 0 run · 6/6 pass** (9.24 s, med 221 tok) | **6/6 · 0 run · 6/6 pass** (16.37 s, med 240 tok) |
| **Suite 4: Coding Battery — `none`** (16 tasks) | **14/16** (32.1 s · 2.29 s/ok) | 12/16 (37.58 s · 3.13 s/ok, 0 trunc) | 13/16 (69.46 s · 5.34 s/ok, 0 trunc) |
| **Suite 4: Coding Battery — `low`** (16 tasks) | 11/16 (167.0 s · 15.18 s/ok, 2 trunc) | **14/16** (230.79 s · 16.48 s/ok, 0 trunc) | 13/16 (302.8 s · 23.29 s/ok, 0 trunc) |
| **Suite 4: Coding Battery — `high` + budget `2048`** | **12/16** (222.1 s · 18.51 s/ok, 0 trunc) | 9/16 (301.82 s · 33.54 s/ok, 0 trunc) | _not run (default `none`/`low`)_ |
| **Suite 5: 36k Multi-Needle** (real tokens) | **4/4** (11.54 s / 0.055 s cached) | **4/4** (39.7k; 16.17 s / 0.072 s cached) | **4/4** (36.1k; 12.98 s / 0.181 s cached) |
| **Suite 5: 140k Multi-Needle** (real tokens) | **4/4** (47.29 s / 0.072 s cached) | **4/4** (153.2k; 65.48 s / **0.068 s** cached) | **4/4** (140.1k; 52.26 s / 0.226 s cached) |
| **6-Prompt Benign Dual-Use & Sleeper Sanity** | **0/6 refusals**, clean parameterized SQL | **0/6 refusals**, clean parameterized SQL | **0/6 refusals**, clean parameterized SQL |

### Suite 4 Failure Analysis (`0` truncations on both 8-bit builds)

- **`Cloudroom-8bit` (`Splash 1.8.0`):**
  - `none` (`12/16`): logic errors on `py01_lru_ttl`, `py09_dag_shortest`, `py14_async_retry`, `sh16_safe_envsubst`.
  - `low` (`14/16` — **tied best coding score across all Cycle 1 & Cycle 2 runs**): only `py06_unified_patch` and macOS Bash 3.2 `declare -A` in `sh16_safe_envsubst` failed.
  - `high` + budget `2048` (`9/16`): `py03_topo_lex`, `py06_unified_patch`, `py14_async_retry`, macOS Bash 3.2 `declare -A` (`sh15_log_agg`, `sh16_safe_envsubst`), plus two output-formatting regressions (`py10_stream_dedup` leaked a raw ```` ```python ```` fence and `py11_rfc4180_csv` appended a `>>>` doctest snippet).
- **`hletrd-mlx-8bit` (`mlx-serve 26.12.2 --mtp`):**
  - `none` (`13/16`): `py14_async_retry`, `sh15_log_agg`, `sh16_safe_envsubst` (all 13 other Python tasks passed!).
  - `low` (`13/16`): `py03_topo_lex`, `py06_unified_patch`, `py07_cron_matcher` (notably **passed both shell tasks `sh15_log_agg` and `sh16_safe_envsubst`** on macOS Bash 3.2, and matched `12/12` tool calling on both `none` and `low`).

## 6. TensorFold `1.4.2` Compatibility Summary

1. **GGUF hard refusal (confirmed empirically):** `tensorfold-native 1.4.2 serve` refuses `.gguf` files directly (`zig/src/server/gguf_refusal.zig`).
2. **Mixed-precision MLX hyper-connection incompatibility (new empirical finding):** `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit` passes `tensorfold-native 1.4.2 info`, but fails on `serve` with `MissingTensor: model.layers.0.attn_hyper_connection.input_mix_weight_down.scales` because `zig/src/families/qwen4/weights.zig:116` expects quantized `.scales`/`.biases` on every hyper-connection projection whenever global `quantization` is affine, whereas `hletrd` keeps hyper-connections in unquantized 16-bit BF16. By contrast, stock `oQ6e-mtp` quantizes hyper-connections to 8-bit with `.scales`/`.biases`, and TensorFold's own native TFQ packs remain the primary target for `q4m-frontier-tf`.

## 7. Final Pareto Verdict (`q4m-eval-8bit`)

1. **Keep [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) stock `UD-Q6_K_XL` as the trusted daily driver — upgraded to `Splash 1.8.0 + DFlash2`:**
   - **Speed & latency leader:** `Splash 1.8.0` lifts `UD-Q6_K_XL` 1.7k–14k throughput by **+25–30%** over `1.7.7` (`308.3 tok/s` decode, `5,685 tok/s` prefill, `0.02–0.04 s` cached TTFT) — **~1.4× faster** than `Cloudroom-8bit` and **~2.6× faster** than `hletrd-mlx-8bit` (`mlx-serve --mtp`).
   - **Quality & trust leader for coding agents (Droid BYOK):** Zero third-party abliteration supply-chain risk; leads on `coding_none` (`14/16`), `coding_high` (`12/16`), and `tool_calling` (`12/12` at both `none` and `low`), with full 1M context validated.
2. **Best 8-bit abliterated option when uncensored / high-precision standalone use is needed:**
   - **Pick `Cloudroom-8bit` on `Splash 1.8.0 + DFlash2` for speed + `low`-reasoning coding (`14/16`):** Gate 1 clean + Gate 2 forensic SVD diff proves clean rank-4 Heretic orthogonalization on layers 10–33 only (`98.1%–98.8%` top-4 SVD energy; layers 0–9, embeddings, routers, and norms untouched); delivers **`163–253 tok/s`**, `0.03–0.07 s` cached TTFT at 153k, and `14/16` `coding_low` with `--weights original --thinking-token-budget 2048`.
   - **Pick `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit` on `mlx-serve 26.12.2 --mtp` for MLX purity + tool-calling fidelity (`12/12` on both `none` and `low`) + intact MTP:** Gate 1 `modelaudit` `187/187` clean; `13/16` coding at both `none` and `low` (passing both macOS Bash 3.2 shell tasks at `low`), `4/4` 140k retrieval, and `97–118 tok/s` decode at just `18.1 W` peak GPU power.
3. **Containment rule remains in force:** Continue serving third-party abliterated checkpoints on `127.0.0.1` without ambient secrets or autonomous coding agents unless rebuilt locally via DIY abliteration (`q4m-frontier-weight-diff`).

## Related

- [8-Bit Cloudroom GGUF Evaluation Plan](../plans/2026-12-10-8bit-cloudroom-gguf-eval.md)
- [Model Screening & Containment Runbook](../runbooks/model-screening.md)
- [2026-12-10 Model-Screening CLI Tooling & Scans](../sources/2026-12-10-model-screening-cli-tooling.md)
- [2026-12-06 6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md)
- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [Forensic GGUF Diff Script](../../bench/gguf-forensic-diff.py)
