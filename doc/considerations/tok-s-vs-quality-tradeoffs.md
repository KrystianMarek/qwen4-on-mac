# Consideration: Tok/s vs Model Quality Trade-offs for Qwen4-35B-A3B on M5 Max 128 GB

## Context

`Qwen4-35B-A3B` (35B total / ~3.8B active parameters, ~20B n-gram embedding table, ~2B MTP head, 1M native context, Apache 2.0) fits comfortably inside the 128 GB unified memory of this MacBook Pro M5 Max (40-core GPU, 614 GB/s, macOS 27.2.1). Early research imported from [spocks-research-desk](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) shows that multiple engines and quantization formats already run on day 0 (2026-12-04), but reported numbers are almost entirely community- or vendor-submitted, with no independent same-harness M5 Max comparison pairing throughput (`tok/s`) and quality.

Our core goal is to locate the **sweet spot between Tok/s and model quality** for real interactive and coding-agent workloads on this exact machine.

## Options

### 1. Quantization Precision & Format

- **oMLX mixed-precision affine (`oQ6e-mtp`, 48.7 GB resident)** — default quality-first candidate; ~119–149 tok/s community decode at 1k–32k context, ~94 tok/s at 128k+. No published independent KLD/eval yet.
- **oMLX mixed-precision affine (`oQ4e-mtp`, 35.2 GB resident)** — speed-first candidate; ~130–193 tok/s community decode at 1k–32k context. No published independent KLD/eval yet.
- **oMLX mixed-precision affine (`oQ8e-mtp`, 62.1 GB resident)** — high-precision reference ceiling inside 128 GB (still well under the ~96–102 GB default wired limit).
- **Unsloth Dynamic GGUF (`UD-Q6_K_XL` / `UD-Q4_K_XL`) on `llama.cpp`** — best documented quality curve (Unsloth self-reported KLD vs BF16: 0.0247 for `UD-Q6_K_XL`, 0.0375 for `UD-Q4_K_XL`, vs 0.3356 for uniform `mlx_lm.convert -q` 4-bit); ~118 tok/s with MTP on M5 Max, but ~2.2x slower long-context prefill than MLX on Qwen3.6 proxy.
- **Ollama `qwen4:35b-a3b-nvfp4` (36 GB, MLX runner + MTP)** — zero-effort baseline; independent M5 Max run measured 75–102 tok/s with thinking off, mixed tool-calling quality on short excerpts.
- **Uniform `mlx-community` 4-bit/6-bit/8-bit** — avoid as daily drivers; Unsloth's KLD measurements suggest uniform 4-bit degrades dramatically relative to dynamic/mixed-precision quants.

### 2. Speculative Decoding

- **Built-in MTP head (oMLX Lightning MTP / `llama.cpp --spec-type draft-mtp --spec-draft-n-max 2`)** — lossless when verification is exact; adds ~1.3–1.7x decode speedup depending on prompt predictability (code > prose) and engine.
- **RadixArk DFlash2 drafter (`RadixArk/Qwen4-35B-A3B-Dflash2`, ~395M)** — supported automatically by Splash 1.7.6, in `llama.cpp` (`draft-dflash2`), and on oMLX `main` (via Splash external engine). High vendor claims (up to ~232–246 tok/s), zero independent M5 Max Qwen4 verification yet.

### 3. Wall-Clock Latency vs Reasoning Quality (`reasoning_effort`)

- `reasoning_effort`: `xhigh` / `high` (default) / `low` / `off`.
- Turning thinking `off` or `low` dramatically reduces wall-clock answer time, often dwarfing engine differences, but Qwen warns that low reasoning effort in multi-turn agent loops can increase retries and total token spend.
- Keeping `preserve_thinking` enabled is critical for prefix-cache hit rates in multi-turn sessions; clients that strip earlier reasoning break prompt caching on every turn.

### 4. Secondary Speed Knobs With Quality Risk

- **oMLX INT8 Activation Prefill:** community run reported ~6.7k tok/s prefill vs ~3.4–5.1k without, with no published quality verification.
- **KV cache quantization (TurboQuant / Affine4 / Affine8 / INT8):** unnecessary below ~200k context on 128 GB (16-bit KV only grows ~8 GB across 195k tokens due to 10/40 attention layers). Keep off unless testing 500k–1M context.
- **SSD n-gram table offload:** saves ~18–23 GB RAM; unnecessary on 128 GB for single-model use under ~200k context, and its speed penalty on M5 Max is unmeasured.

## Trade-offs

| Lever | Speed impact | Quality / fidelity impact | Evidence strength |
|---|---|---|---|
| `oQ6e-mtp` vs `oQ4e-mtp` | ~15–25% slower decode, similar prefill | Likely small delta if oQ behaves like Unsloth UD, but **unmeasured for oQ** | Community speed only; no oQ quality eval |
| oMLX vs `llama.cpp` | oMLX faster decode (~1.7x on M4 Max MTP) and ~2.2x faster long-context prefill (Qwen3.6 proxy) | `llama.cpp` + Unsloth UD has published KLD and `llama-bench` reproducibility | High on M4 Max / Qwen3.6; needs M5 Max Qwen4 test |
| MTP vs DFlash2 | DFlash2 may add another 20–50% on code | Exact-verification speculative decoding should preserve output distribution; verify with greedy token-equality test | Vendor / CUDA Spark only for Qwen4 |
| `reasoning_effort` (`high` vs `low`/`off`) | Largest wall-clock latency lever | Directly trades reasoning depth and coding/tool accuracy | Model card guidance + YoMotherboard note |
| INT8 Activation Prefill | Potentially +30–50% prefill tok/s | Unknown output drift | Single community run |

## Leaning

Start with **oMLX + `oQ6e-mtp` (MTP on, SSD KV cache on, n-gram in RAM, KV quant off)** as the quality-first anchor and **`oQ4e-mtp`** as the speed anchor, benchmarked head-to-head against **`llama.cpp` (`UD-Q6_K_XL` / `UD-Q4_K_XL` + MTP)**, **Ollama (`nvfp4`)**, and **Splash + DFlash2** using [qwen4-m5-max-protocol.md](../benchmarks/qwen4-m5-max-protocol.md). Only promote a default recommendation to an ADR after both speed and quality runs complete on this M5 Max.

## Open Questions

- How much real-world coding and tool-calling quality does `oQ4e-mtp` give up relative to `oQ6e-mtp` and `oQ8e-mtp`?
- Does Splash + DFlash2 beat oMLX + Lightning MTP on sustained code and prose prompts on this 40-core M5 Max, and does it preserve greedy token equality?
- Does oMLX pass `reasoning_effort` cleanly through the OpenAI API, and what is the multi-turn prefix-cache hit rate with `preserve_thinking`?
- Does oMLX INT8 Activation Prefill introduce measurable quality degradation?
- When TensorFold merges Metal Qwen4-35B-A3B support (issue `#6323` / PR `#6287`) or `mlx-lm` cuts a Qwen4 release, how do they shift the Pareto frontier?

## Related

- [Primary baseline source](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Benchmark protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Overview](../overview.md) · [Goals](../goals.md) · [Status](../status.md)
