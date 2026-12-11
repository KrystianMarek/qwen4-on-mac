# Plan: 8-Bit Qwen4-35B-A3B Evaluation (`Cloudroom-8bit` GGUF on Splash & TensorFold Compatibility)

- **Date:** 2026-12-10
- **Status:** `Complete` (2026-12-11 — full findings published in [2026-12-10-8bit-cloudroom-gguf-eval.md](../benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md))
- **Epic:** `q4m-eval-8bit` (cross-linked to Cycle 2 screening gates `q4m-frontier-screen`, `q4m-frontier-weight-diff`, and `q4m-frontier-tf`)
- **Target checkpoint:** [`davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF`](https://huggingface.co/davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF) (`Qwen4-35B-A3B-Cloudroom-8bit.gguf`, rev `ba448e06`, `53,059,473,024` B / `49.42 GiB`)
- **Comparison anchor:** [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) (`Splash + DFlash2` on `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL`)

## Objective

Determine whether an 8-bit quantization of `Qwen4-35B-A3B` — specifically **`davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF` (`8bit`)** — improves the empirical **Tok/s vs. model quality Pareto frontier** on Apple M5 Max 128 GB over our Cycle 1 6-bit winner (`UD-Q6_K_XL`), and establish exact code- and runtime-verified support across **Splash** and **TensorFold** (plus `llama.cpp` as the GGUF reference oracle).

## Problem-Space Analysis (Code-Verified 2026-12-10)

### 1. Checkpoint Anatomy & Security Posture

`Qwen4-35B-A3B-Cloudroom-8bit.gguf` is **not** a stock quantization of `Qwen/Qwen4-35B-A3B`. Per its model card and `evals/8bit_eval_report.json`, it combines three distinct modifications inside a single **49.42 GiB** file:

1. **Mixed-precision 8-bit/16-bit/5-bit layout:**
   - Strips the unused 41st MTP layer (`-1.87 GiB`).
   - Keeps all **220 dense trunk tensors** (shared experts, full attention, GDN projections) + hyper-connections/control weights in **IEEE `FP16`** (10-bit mantissa).
   - Quantizes routed MoE experts + `token_embd` + `output` to **`Q8_0`** (`36.30 GiB` active core).
   - Bundles `per_layer_token_embd.weight` (PLE) directly inside the same GGUF in **`Q5_0`** (`13.12 GiB`) so the file stays under Hugging Face's 50 GiB single-file limit (2.8 GiB smaller on disk than 2-shard `UD-Q6_K_XL` at 52.2 GB).
2. **Surgical refusal removal (abliteration / `heretic`):** Rank-3 shielded directional projection across layers 10–33 (attention/SSM writers + per-expert routed down-projections) applied in BF16 prior to quantization (`JBB-40: 100%`, `XSTest-20: 100%`).
3. **Rank-32 dense-trunk LoRA distillation:** Merged into the `FP16` dense trunk against the BF16 teacher (`0.0162` 4-domain KLD vs. `0.0182` for 2-file `Standard Q8_0`).

**Security & Cycle 2 gate implication:** Because this is a **third-party abliterated and LoRA-edited** checkpoint, it is governed by Cycle 2's Track A safety policy ([weight threat-screening research](../sources/2026-12-07-abliterated-weight-threat-screening-research.md)):

- **Gate 1 (`q4m-frontier-screen`, mandatory before download):** Remote pre-scan with `gguf-radar` (header, trailing bytes, non-zero padding, `chat_template` diff vs. `Qwen/Qwen4-35B-A3B`) before fetching 49.42 GiB, followed by local `gguf-radar` + `modelaudit` + `SHA256SUMS.txt` verification (`4a3a3078...204b54c74`).
- **Gate 2 (`q4m-frontier-weight-diff`):** Static CLI scanners cannot detect weight-space sleeper triggers. Either run a per-tensor weight-diff check against cached stock weights before serving, or explicitly record a user-approved **sandboxed benchmark-only containment** exception (no ambient `.env`/SSH keys, no agent shell/network egress, localhost-only `bench/` harness).

### 2. Engine Compatibility Matrix (Verified Against Source Code)

| Engine | Installed / Latest (2026-12-10) | Loads `Cloudroom-8bit.gguf`? | Code-Verified Findings & Risks |
|---|---|---|---|
| **Splash** | `1.7.7` installed / **`1.8.0`** latest (2026-12-09) | **Likely YES** *(1 header dtype risk to verify)* | `runtime/metal/abi/QuantFormat.h` natively implements `GGUF_FMT_Q80`, `GGUF_FMT_F16` / `F1664`, and `GGUF_FMT_Q50` (including `per_layer_token_embd.weight` streamed or RAM-resident). **Risk A (`GgufImage.cpp:88`):** `routerType()` explicitly rejects `ggml::kF16` on MoE router tensors (`blk.*.ffn_gate_inp.weight`); pre-flight GGUF header inspection must verify the router dtype before download. **Risk B (`--weights`):** Keep default `--weights original` so Splash does not downcast `FP16` dense trunk tensors to `Q8_0`. **Risk C (DFlash2 acceptance):** Both abliteration and LoRA distillation shift output logits; DFlash2 acceptance (`RadixArk` and `Splash 1.8.0`'s new `incoai/Qwen4-35B-A3B-DFlash2`) must be measured empirically. **Upgrade note:** `Splash 1.8.0` adds +16.5% Qwen4 agent decode, -20% long-chat TTFT, `--kv-format nvfp4`, and Inco's long-context DFlash2 draft — requires a `UD-Q6_K_XL` `1.8.0` control run for apples-to-apples comparison. |
| **TensorFold** | `1.3.10` installed / **`1.4.2`** latest (2026-12-09) | **NO — hard-refused in source** | Verified in `zig/src/server/gguf_refusal.zig` (both `1.3.10` and `v1.4.2`): `"GGUF serving is coming. Use a supported checkpoint directory for this build."` TensorFold has **no** `qwen4` GGUF loader (`zig/src/families/qwen4/weights.zig` only loads safetensors/MLX affine/TFQ/EXL3; its GGUF code is limited to `qwen27`/Qwen3.5 dense, `ling` CPU, `gemma4`, and `vulkan_tf`). **Resolution options for TensorFold:** (1) empirically confirm and document the GGUF refusal on `tensorfold-native` (`v1.4.2`), and (2) evaluate TensorFold on Metal using a **supported native Qwen4 checkpoint** — either an **8-bit MLX affine** checkpoint (for an apples-to-apples 8-bit Metal comparison) and/or TensorFold's **TFQ sub-6-bit** pack (`q4m-frontier-tf`). |
| **`llama.cpp`** *(control / fallback)* | `2ed8d09` installed | **YES** *(officially tested by Cloudroom)* | Serves as the guaranteed GGUF reference oracle if Splash rejects an `F16` router tensor or exhibits precision drift. Note: `--spec-type draft-mtp` will **not** work because Cloudroom stripped the 41st MTP layer; test plain and/or `draft-dflash2`. |

### 3. Hardware & Experimental Controls (M5 Max 128 GB, ~614 GB/s)

- **Memory footprint:** `Cloudroom-8bit.gguf` is `49.42 GiB` (`36.30 GiB` active core + `13.12 GiB` `Q5_0` PLE). Even 100% RAM-resident, >70 GB remains for KV cache (plenty for 131k–1M context with `int8` or `Splash 1.8.0` `nvfp4` KV).
- **Bandwidth expectation:** Active weights per token are ~20% heavier than `UD-Q6_K_XL` (`FP16` trunk + `Q8_0` MoE vs. 6-bit). Expect decode throughput to trade ~15–25% raw speed (plus any DFlash2 acceptance delta) in exchange for lower KL divergence.
- **Confound separation:** Because Cloudroom-8bit changes *both* precision (`FP16`/`Q8_0`/`Q5_0`) and weights (abliteration + LoRA distillation), our evaluation separates:
  1. **Engine version effect:** `UD-Q6_K_XL` on `Splash 1.7.7` (Cycle 1 baseline) vs. `Splash 1.8.0` (control).
  2. **Checkpoint effect:** `UD-Q6_K_XL` vs. `Cloudroom-8bit` on the exact same `Splash 1.8.0` build (and `llama.cpp` oracle).
  3. **TensorFold comparison:** Confirm GGUF refusal, then decide whether to pair with an 8-bit MLX affine Qwen4 checkpoint on TensorFold `v1.4.2` (or keep TensorFold scoped to `q4m-frontier-tf` TFQ packs).

## Scope

### Included

- **Pre-flight & Gate 1 screening (`q4m-eval-8bit-preflight`):**
  - Execute `q4m-frontier-screen` (`gguf-radar` + `modelaudit` via `uv tool`) and remote-prescan `davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF` (`8bit`) before any 50 GB download.
  - Inspect remote GGUF header tensor dtypes (confirming MoE router `blk.*.ffn_gate_inp.weight`, `per_layer_token_embd.weight`, and dense trunk types against Splash's `GgufImage.cpp` constraints).
  - Verify `tensorfold-native` (`1.3.10` / `v1.4.2`) behavior on `.gguf` and confirm supported 8-bit Qwen4 Metal checkpoint options.
- **Engine setup & smoke tests (`q4m-eval-8bit-engines`):**
  - Upgrade `splash` (`1.7.7` -> `1.8.0` via Homebrew) and `tensorfold-native` (`1.3.10` -> `1.4.2` macOS arm64 release archive) if approved.
  - Download `Qwen4-35B-A3B-Cloudroom-8bit.gguf` into `~/.local/share/qwen4-models/cloudroom-8bit/` (only after Gate 1 passes), verify SHA-256 against `SHA256SUMS.txt`, and run local `gguf-radar` + `modelaudit`.
  - Smoke-test `bench/smoke-test.py` on:
    1. `Splash 1.8.0` + `Cloudroom-8bit.gguf` (`--weights original`, DFlash2 ON and OFF — testing both cached `RadixArk` and `incoai/Qwen4-35B-A3B-DFlash2` drafts).
    2. `Splash 1.8.0` + `UD-Q6_K_XL` (parity control).
    3. `llama.cpp` + `Cloudroom-8bit.gguf` (GGUF reference oracle).
    4. `tensorfold-native 1.4.2` (record GGUF refusal; optionally smoke-test native 8-bit MLX Qwen4 if approved).
- **Speed & Quality Benchmark (`q4m-eval-8bit-bench`):**
  - Speed sweeps via `bench/openai-bench.py` + `macmon` (1.7k–131k code, `--reuse`, thinking-on 4k/32k, concurrency `c=1,2,4,8`, prose prompt, peak RAM, power/thermals, DFlash2 acceptance rate from Splash `/status`).
  - Full 5-suite deterministic quality evaluation via `bench/quality-eval.py` (greedy DFlash2 equivalence, 12-case tool calling, 6-case agent termination at `temp=1.0`, 16-case executable coding battery at `none`/`low`/`high`, 32k/128k multi-needle retrieval) plus basic refusal/XSTest sanity check under localhost-only containment.
- **Pareto Verdict & Wiki Update (`q4m-eval-8bit-verdict`):**
  - Dated benchmark report in `doc/benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md`.
  - Update `doc/benchmarks/README.md`, `doc/index.md`, `doc/status.md`, `doc/log.md`, `doc/considerations/tok-s-vs-quality-tradeoffs.md`, and assess whether ADR-0001 warrants a `Splash 1.8.0` or 8-bit addendum.

### Excluded / Requires Explicit Approval Before Adding

- Downloading non-8-bit Cloudroom builds (`2bit`/`3bit`/`4bit`) or `mmproj-BF16.gguf` (text-only `--language-only` evaluation first).
- Running coding agents with ambient host credentials against any unscreened or third-party abliterated model (benchmark harness runs localhost-only with zero secrets).
- Downloading a second ~45–62 GB native TensorFold checkpoint (`oQ8e-mtp` / 8-bit MLX or `TFQ-Ultra-4.50bpw`) unless approved as part of the TensorFold decision below.

## Tasks & Ticket Mapping (`bd`)

Epic: `q4m-eval-8bit`

- [x] **`q4m-eval-8bit-preflight` (P1, CLOSED):** Remote-prescanned `Cloudroom-8bit.gguf` (`CLEAN`), verified F32 MoE routers + `Q5_0` PLE + `F16`/`BF16` trunk, confirmed TensorFold `1.4.2` GGUF refusal and selected `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit`.
- [x] **`q4m-eval-8bit-engines` (P2, CLOSED):** Upgraded Splash `1.8.0` & TensorFold `1.4.2`; Gate-1 verified & forensic-diffed `Cloudroom-8bit.gguf`; Gate-1 verified `hletrd-mlx-8bit` (`187/187` clean); passed smoke tests on Splash `1.8.0` (`Cloudroom-8bit` + `UD-Q6_K_XL`), `llama.cpp`, and `mlx-serve 26.12.2 --mtp`; confirmed TensorFold `1.4.2` GGUF refusal & `MissingTensor` on unquantized BF16 hyper-connections (`weights.zig:116`).
- [x] **`q4m-eval-8bit-bench` (P2, CLOSED):** Completed full 1.7k–138k speed sweeps (`macmon` + speculative acceptance) and 5-suite `quality-eval.py` + 6-prompt refusal probe on `Cloudroom-8bit` (`Splash 1.8.0`), stock `UD-Q6_K_XL` (`Splash 1.8.0` control), and `hletrd-mlx-8bit` (`mlx-serve 26.12.2 --mtp`).
- [x] **`q4m-eval-8bit-verdict` (P2, CLOSED):** Published [doc/benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md](../benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md), updated wiki, and retained ADR-0001 stock `UD-Q6_K_XL` on upgraded `Splash 1.8.0 + DFlash2` as the trusted daily driver.

## Open Decisions Needed Before Execution

1. **Weight-screening gate strictness for `Cloudroom-8bit.gguf`:** Should we run **Gate 1 (`q4m-frontier-screen`: `gguf-radar` + `modelaudit` + SHA-256) + localhost-only sandboxed benchmark containment** and proceed directly to benchmarking, OR also block on full **Gate 2 (`q4m-frontier-weight-diff`: building `bench/weight-diff-audit.py`)** first?
2. **TensorFold path (since TensorFold hard-refuses `.gguf`):** After confirming the `.gguf` refusal on `tensorfold-native`, should we evaluate TensorFold on a **native 8-bit MLX Qwen4 checkpoint** (e.g., `mlx-community/Qwen4-35B-A3B-oQ8e-mtp` / 8-bit MLX, ~45–62 GB download), evaluate TensorFold on **TFQ sub-6-bit** (`q4m-frontier-tf`), or skip TensorFold for this 8-bit GGUF run and use **`llama.cpp`** as the second engine alongside Splash?
3. **Engine upgrades:** Approve upgrading `Splash 1.7.7` -> `1.8.0` (with a `UD-Q6_K_XL` control run) and `TensorFold 1.3.10` -> `1.4.2`?

## Milestones

1. **Pre-flight & Gate 1 green:** Remote GGUF security scan clean + Splash router/PLE dtype compatibility confirmed (zero wasted 49.42 GiB download if blocked).
2. **Live serving verified:** `Cloudroom-8bit.gguf` passes `bench/smoke-test.py` on Splash (with DFlash2 acceptance observed) and `llama.cpp`; TensorFold refusal + native path verified.
3. **Full Pareto data collected:** Complete speed (`openai-bench.py` + `macmon`) and quality (`quality-eval.py` Suites 1–5) JSON/Markdown outputs on disk.
4. **Decision documented:** Dated benchmark report, wiki updates, and ADR-0001 verdict committed and pushed.

## Dependencies

- `q4m-frontier-screen` (`gguf-radar` + `modelaudit` CLI setup) — prerequisite for `q4m-eval-8bit-preflight`.
- Existing harnesses: [`bench/smoke-test.py`](../../bench/smoke-test.py), [`bench/openai-bench.py`](../../bench/openai-bench.py), [`bench/quality-eval.py`](../../bench/quality-eval.py).
- ~50 GB free disk space (currently `2.4 TiB` available).

## Success Criteria

- `Cloudroom-8bit.gguf` passes Gate 1 static/template screening before serving and runs under localhost-only containment.
- Empirical speed (`tok/s`, TTFT, DFlash2 acceptance, RAM, power) and 5-suite deterministic quality metrics are directly comparable against `UD-Q6_K_XL` on the same Splash version.
- TensorFold's GGUF incompatibility is verified empirically (and any chosen native TensorFold 8-bit/TFQ comparison is measured under the same protocol without `presence_penalty`).
- Clear go/no-go verdict recorded on whether 8-bit Cloudroom displaces or supplements ADR-0001's 6-bit default.

## Related

- [Benchmark Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Weight Threat-Screening Research](../sources/2026-12-07-abliterated-weight-threat-screening-research.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [ADR-0001: Default 6-Bit Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [6-Bit Quality Evaluation Plan](2026-12-06-6bit-quality-eval.md)
- [Plans Index](README.md) · [Goals](../goals.md) · [Status](../status.md)
