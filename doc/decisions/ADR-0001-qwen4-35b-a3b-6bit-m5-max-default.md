# ADR-0001: Default 6-Bit `Qwen4-35B-A3B` Setup on Apple M5 Max 128 GB

## Status

Accepted

## Date

2026-12-06

## Context

We benchmarked all shortlisted macOS inference engines on this MacBook Pro (`Mac17,6`, Apple M5 Max 40-core GPU, 128 GB unified memory, ~614 GB/s, macOS 27.2.1) to find the empirical Pareto frontier between throughput (`tok/s`, TTFT, prefix-cache reuse, concurrency) and real-world quality (greedy speculative fidelity, tool calling, coding-agent termination, executable coding `pass@1`, and 36k/140k long-context retrieval).

Because all four 6-bit configurations (`unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL` and `mlx-community/Qwen4-35B-A3B-oQ6e-mtp`) already exceed 100 tok/s single-stream (106–246 tok/s), Cycle 1 stayed at 6-bit fidelity rather than dropping to 4-bit/4.6-bit quants (deferred to `q4m-sub6bit-tensorfold`).

### Empirical 6-Bit Pareto Frontier (Speed + Quality Combined)

| Configuration | Code Decode (1.7k → 130k) | Cold Prefill (14k → 130k) | 140k Cached TTFT | Tool Call (`none`/`low`) | Agent Patches (`high`) | Coding `none` (`s/ok`) | Coding `high` (`s/ok`) | 36k / 140k Retrieval | Peak RAM / GPU Temp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`Splash 1.7.7 + DFlash2` (default)** | **246 → 236 tok/s** | 4.0k → 3.2k | **0.072 s** | **12/12 · 12/12** | **6/6 (8.5 s)** | **14/16 (2.29 s)** | **12/16 (18.5 s w/ 2k cap)** | **4/4 · 4/4** | 96.3 GB / 97.7 °C |
| **`Splash 1.7.7 + DFlash2` (exact BF16)** | **243 → 238 tok/s** | 3.3k | **0.070 s** | **12/12 · 12/12** | **6/6 (9.3 s)** | **13/16 (1.97 s)** | 11/16 (20.3 s w/ 2k cap) | **4/4 · 4/4** | ~96 GB |
| **`mlx-serve 26.12.2` (`oQ6e-mtp`)** | 135 → 98 tok/s | **4.9k → 3.4k** | 0.189 s | 12/12 · 11/12 | 6/6 (13.9 s) | 11/16 (5.47 s) | **12/16** (49.5 s) | **4/4 · 4/4** | **88.1 GB / 90.3 °C** |
| **`oMLX 0.8.5` (`oQ6e-mtp`)** | 171 → 100 tok/s | 4.1k → 3.0k | 0.656 s | **12/12 · 12/12** | 6/6 (11.0 s) | 10/16 (4.90 s) | 11/16 (48.5 s) | **4/4 · 4/4** | 91.2 GB / 96.9 °C |
| **`llama.cpp 2ed8d09` (`UD-Q6_K_XL`, `draft-mtp`)** | 107 → 70 tok/s | 2.0k → 1.2k | 0.168 s | **12/12 · 12/12** | 6/6 (22.2 s) | 10/16 (9.68 s) | 11/16 (59.2 s) | **4/4 · 4/4** | 89.5 GB / 92.3 °C |

## Decision

1. **Primary Daily Driver (Interactive Coding, Agents, Long Context):**
   Adopt **`Splash 1.7.7 + RadixArk/Qwen4-35B-A3B-Dflash2`** serving **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`, 52.2 GB)** with default runtime precision (`kv-format=int8`, `cached-states=int8`, `verify-rows=auto`) and `--thinking-token-budget 2048` when thinking is enabled:

   ```bash
   splash serve \
     --model unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL \
     --model-dir /Users/krystian/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL \
     --draft-model /Users/krystian/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2 \
     --language-only \
     --offline \
     --host 127.0.0.1 \
     --port 8000 \
     --ple-memory off \
     --served-model-name qwen4 \
     --max-context 1024K \
     --max-concurrent-requests 8 \
     --default-reasoning-effort none \
     --thinking-token-budget 2048 \
     --persistent-cache
   ```

   Validated up to **1,006,108 real tokens** (96% of Qwen4's native `1,048,576` window) in [2026-12-06-splash-1m-max-context.md](../benchmarks/2026-12-06-splash-1m-max-context.md): **4/4** retrieval at 262k, 524k, and 1,006k tokens, **0.11–0.18 s** cached TTFT and **140.1 tok/s** decode at 1M tokens, **100.8 GB** peak RAM with **0 B** SSD spill. Operational runbook: [Daily Driver Runbook](../runbooks/daily-driver-splash-qwen4.md).

2. **Exact-Precision High-Assurance Variant (Zero Lossy KV/State Quantization):**
   When strict BF16 KV / exact cached-state fidelity is desired (e.g., long mathematical proofs or regression checks), add `--kv-format bf16 --cached-states exact --activations bf16 --verify-rows all`. Decode stays at **238–243 tok/s** with **0.03–0.07 s** cached TTFT (trading only ~17–33% cold prefill speed).

3. **Default `reasoning_effort` & Sampling Policy:**
   - Default to **`reasoning_effort="none"`** (`temperature=0.7, top_p=0.8, top_k=20`) for interactive coding, tool calls, refactors, and long-context lookups — empirically fastest (`2.3 s/solved`) and highest standalone `pass@1` (`14/16`).
   - Switch to **`reasoning_effort="high"`** (`temperature=1.0, top_p=0.95, top_k=20`, **never** pinned low temperature like `0.0/0.2`) paired with Splash's `--thinking-token-budget 2048` (or `4096` for complex debugging) for multi-step architectural reasoning and hard bug triage.

4. **Secondary / Specialized Profiles Retained On Disk:**
   - **Coolest / Quietest & Fastest Cold Prefill (`mlx-serve 26.12.2` on `oQ6e-mtp`):** Best when doing heavy one-shot cold-context ingestion (`4,906 → 3,442 tok/s` prefill) or minimizing fan noise (`90.3 °C` peak, `88.1 GB` peak RAM, `0.19 s` 140k cached TTFT).
   - **Deterministic Reference Oracle (`llama.cpp 2ed8d09` on `UD-Q6_K_XL`, `draft-mtp`):** Retained as the **8/8 exact greedy** verification oracle and lowest-power server (`20.0 W` median GPU).

## Consequences

### Positive

- **2.35–3.38x faster decode at long context (130k):** `235.6 tok/s` vs `100.1` (`oMLX`), `97.5` (`mlx-serve`), and `69.7` (`llama.cpp`).
- **Instant multi-turn coding-agent cache reuse:** `0.05–0.07 s` cached TTFT up to 140k real tokens (**9.4x faster** than `oMLX`).
- **Zero quality penalty from Splash's default INT8 KV / cached-states** verified empirically up to 140k real tokens (`12/12` tools, `6/6` patches, `14/16` coding `none`, `4/4` 36k & 140k retrieval).
- **Eliminates thinking-budget truncation failures** via Splash's in-verifier `--thinking-token-budget 2048` (`0/16` truncations, `-35%` wall-clock time).

### Negative

- `Splash` peaks hotter and uses slightly more RAM (`97.7 °C`, `96.3 GB` system RAM) than `mlx-serve` (`90.3 °C`, `88.1 GB`).
- `Splash` greedy repeatability across prefix-cache chunk boundaries (`2–3/8` exact char match at `temp=0`) is weaker than `llama.cpp` (`8/8`) and `mlx-serve` (`7/8`), though task correctness is unaffected.
- `Splash` requires an extra 754 MB draft checkpoint (`RadixArk/Qwen4-35B-A3B-Dflash2`) alongside `UD-Q6_K_XL`.

### Risks

- Future `oMLX` / `mlx-serve` releases wiring `DFlash2` on `qwen4_exp` or future 6-bit/8-bit `TensorFold` Metal releases could shift the Pareto frontier; re-benchmark when those land.
- `--thinking-token-budget 2048` may be too tight for deep multi-file architectural problems where 4k–6k reasoning tokens are genuinely needed; raise to `4096` per-server or use `reasoning_effort="none"` for straightforward tasks.

## Alternatives Considered

- **`oMLX 0.8.5` (`oQ6e-mtp`):** Fastest MLX-native single-user decoder (`171 → 100 tok/s`) with a polished UI and SSD KV cache, but 2.35x slower decode and 9.4x slower 140k cached TTFT than `Splash`, plus lower `coding_none` score (`10/16` vs `14/16`).
- **`mlx-serve 26.12.2` (`oQ6e-mtp`):** Best cold prefill past 14k (`4.9k → 3.4k tok/s`), coolest thermals (`90.3 °C`), and `7/8` greedy parity, but 2.4x slower long-context decode (`97.5 tok/s`) until DFlash2 lands for `qwen4_exp`.
- **`llama.cpp 2ed8d09` (`UD-Q6_K_XL`):** Rock-solid `8/8` greedy oracle and lowest power (`20 W` med GPU), but 2.3–3.4x slower decode and 2.5–3x slower prefill.
- **Sub-6-bit quants (`TensorFold TFQ-4.60`, `UD-Q4_K_XL`, `oQ4e-mtp`):** Unnecessary for Cycle 1 because 6-bit already achieves `236–246 tok/s` single-stream on this 128 GB M5 Max.

## References

- [6-Bit Quality & Coding-Agent Evaluation](../benchmarks/2026-12-06-6bit-quality-eval.md)
- [Phase 2 GGUF Speed Sweep & 4-Engine Leaderboard](../benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)
- [Phase 1 MLX Speed Sweep](../benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md)
- [Qwen4 M5 Max Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Tok/s vs Quality Trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
