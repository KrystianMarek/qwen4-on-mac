# 2026-12-06 Phase 2 GGUF Sweep & 4-Engine M5 Max Leaderboard (`UD-Q6_K_XL` vs `oQ6e-mtp`)

Smoke tests, full 4-sweep benchmarks, exact-precision control checks, and cross-engine comparison for **`Splash 1.7.7 + DFlash2`**, **`llama.cpp` (`2ed8d09`, `draft-mtp`)**, and **`mlx-serve 26.12.2 --mlx-gguf`** sharing identical **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`, 52.2 GB)** weights — alongside Phase 1 MLX results (`oMLX 0.8.5` and `mlx-serve 26.12.2` on `oQ6e-mtp`) for tickets `q4m-baseline-engines` and `q4m-baseline-speed`.

## Machine & Engine Configurations

- **Machine:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, ~614 GB/s), macOS 27.2.1 (`26B131`), AC power, Energy Mode `0`, one engine active at a time
- **Shared GGUF Checkpoint:** `unsloth/Qwen4-35B-A3B-GGUF` `UD-Q6_K_XL` (2 shards, 49 GiB / 52.2 GB, stock Qwen4-35B-A3B weights, KLD `0.0247`)
- **Draft Checkpoint (Splash):** `RadixArk/Qwen4-35B-A3B-Dflash2` (754 MB, 406 MB loaded)
- **Tested Configurations:**
  - **`Splash 1.7.7 + DFlash2` (default):** `--language-only --offline --ple-memory off --max-context 160K --max-concurrent-requests 8` (`weights=original`, `activations=bf16`, `kv-format=int8`, `cached-states=int8`, `verify-rows=auto`)
  - **`Splash 1.7.7 + DFlash2` (exact control):** adds `--kv-format bf16 --cached-states exact --activations bf16 --verify-rows all`
  - **`llama.cpp` (`2ed8d09`):** `llama-server -ngl 999 -fa on -b 2048 -ub 2048 --jinja --spec-type draft-mtp --spec-draft-n-max 2` (`-c 163840 -np 1` for Sweeps 1/2/4; `-c 65536 -np 8` for Sweep 3)
  - **`mlx-serve 26.12.2 --mlx-gguf`:** `--mlx-gguf --mtp --ple-gpu --no-pld --prefix-cache-mem 8GB --max-concurrent 8 --warmup-full` (experimental GGUF-on-MLX path)

## 1. Functional Smoke Tests (`bench/smoke-test.py`, `UD-Q6_K_XL`)

| Check | `Splash 1.7.7 + DFlash2` | `llama.cpp` (`2ed8d09`, `draft-mtp`) | `mlx-serve 26.12.2 --mlx-gguf` |
|---|---|---|---|
| Load time (warm / cold) | 4.44 s weights (27 s w/ 18-step warmup; 4 s warm) | 11 s cold (3 s warm) | 23 s w/ `--warmup-full` (`29.7 GB` Metal resident) |
| `/v1/models` & `READY` | Pass (`0.096 s`) | Pass (`0.739 s`) | Pass (`0.135 s`) |
| Tool calling (`get_weather`) | Pass (`tool_calls`, no markup leak) | Pass (`tool_calls`, no markup leak) | Pass (`tool_calls`, no markup leak) |
| `reasoning_effort` (`none`/`low`/`high`) | Pass (`0` / `60` / `273` chars) | Pass (`0` / `60` / `253` chars) | Pass (`0` / `60` / `282` chars) |
| Speculative status | DFlash2 active (`4.9–5.6 tok/cycle`) | `draft-mtp` `n-max 2` (`77%` accept, `2.54` len) | **`mtp_loaded: false`** (no MTP on GGUF yet) |

## 2. Four-Engine M5 Max Leaderboard (6-Bit Tier, 3-Run Medians)

### A. Code Context Scaling & Prefix-Cache Reuse (1.7k → 130k Real Tokens, Thinking OFF, 256 Out)

| Real Prompt Tok | Metric | `Splash 1.7.7` (DFlash2) | `oMLX 0.8.5` (MTP) | `mlx-serve 26.12.2` (MTP) | `llama.cpp` (`draft-mtp`) |
|---:|---|---:|---:|---:|---:|
| **~1,749** | Cold prefill (tok/s) | **4,990** | 4,166 | 3,433 | 2,277 |
| | Cached TTFT (s) | 0.04 | 0.11 | 0.06 | **0.03** |
| | Decode (tok/s) | **246.4** | 171.2 | 135.3 | 106.5 |
| **~13,840** | Cold prefill (tok/s) | 3,952 | 4,140 | **4,906** | 1,964 |
| | Cached TTFT (s) | **0.03** | 0.24 | 0.06 | **0.03** |
| | Decode (tok/s) | **222.4** | 138.1 | 118.4 | 106.3 |
| **~55,300** | Cold prefill (tok/s) | 3,845 | 3,702 | **4,079** | 1,650 |
| | Cached TTFT (s) | **0.04** | 1.38 | 0.07 | **0.04** |
| | Decode (tok/s) | **243.6** | 122.7 | 127.2 | 104.5 |
| **~129,600** | Cold prefill (tok/s) | 3,192 | 3,003 | **3,442** | 1,151 |
| | Cached TTFT (s) | **0.05** | 1.84 | 0.11 | 0.06 |
| | Decode (tok/s) | **235.6** | 100.1 | 97.5 | 69.7 |

> **`mlx-serve 26.12.2 --mlx-gguf` note:** Smoke test at 1,748 tokens measured **2,009 tok/s prefill / 80.9 tok/s decode** because `--mlx-gguf` does not yet wire the GGUF MTP head (`mtp_loaded: false`). Not competitive with native MLX `mlx-serve` or `Splash 1.7.7`, so full 130k sweep was skipped.

### B. Exact-Precision Control on `Splash 1.7.7 + DFlash2` (`--kv-format bf16 --cached-states exact --activations bf16 --verify-rows all`)

| Real Prompt Tok | Default (`int8` KV/state, `auto` verify) | Exact (`bf16` KV, `exact` state, `all` verify) | Delta |
|---:|---|---|---|
| **~1,750** | 4,990 prefill · **246.4 decode** · 0.04 s cached | 3,348 prefill · **242.7 decode** · **0.03 s** cached | **-1.5% decode**, -33% prefill |
| **~13,839** | 3,952 prefill · **222.4 decode** · 0.03 s cached | 3,292 prefill · **237.7 decode** · **0.03 s** cached | **+6.9% decode**, -17% prefill |

Splash's ~240 tok/s decode advantage comes almost entirely from **lossless DFlash2 drafting and its native C++/Metal Qwen4Exp backend**, not from INT8 KV or lossy state caching.

### C. Thinking-ON (`reasoning_effort="high"`, 1,024 Max) & Prose (Thinking OFF, 256 Out)

| Workload / Prompt Tok | `Splash 1.7.7` (DFlash2) | `oMLX 0.8.5` (MTP) | `mlx-serve 26.12.2` (MTP) | `llama.cpp` (`draft-mtp`) |
|---|---:|---:|---:|---:|
| Thinking ON — ~4,065 tok decode | **192.1** (3,575 pf) | 130.9 (2,943 pf) | 119.4 (2,713 pf) | 84.3 (1,259 pf) |
| Thinking ON — ~32,400 tok decode | **176.3** (3,329 pf) | 124.2 (3,159 pf) | 101.7 (**3,371** pf) | 81.2 (1,391 pf) |
| Prose — ~3,345 tok decode | **180.1** (2,963 pf) | 130.2 (2,720 pf) | 107.6 (**3,141** pf) | 91.9 (1,351 pf) |
| Prose — ~9,920 tok decode | **161.4** (**3,119** pf) | 134.2 (3,013 pf) | 110.7 (2,909 pf) | 87.7 (1,378 pf) |
| Prose — ~39,505 tok decode | **154.6** (3,165 pf) | 124.1 (3,009 pf) | 106.0 (**3,314** pf) | 85.7 (1,350 pf) |

### D. Concurrency (~4,065 Prompt Tokens, 256 Out, Thinking OFF)

| Concurrent | `Splash 1.7.7` Agg / Per-Req | `oMLX 0.8.5` Agg / Per-Req | `mlx-serve 26.12.2` Agg / Per-Req | `llama.cpp` (`-np 8`) Agg / Per-Req |
|---:|---:|---:|---:|---:|
| **1** | **207 / 205.1** | 149 / 148.3 | 122 / 121.6 | 94 / 93.1 |
| **2** | **191 / 177.5** | 69 / 37.9 | 110 / 60.4 | 84 / 57.8 |
| **4** | **178 / 89.2** | 106 / 31.6 | 99 / 35.7 | 86 / 22.9 |
| **8** | **186 / 89.4** | 120 / 17.3 | 106 / 13.5 | 66 / 10.7 |

### E. Memory, Power & Thermals (`macmon`, 2 s Sampling)

| Metric | `Splash 1.7.7` | `oMLX 0.8.5` | `mlx-serve 26.12.2` | `llama.cpp` |
|---|---:|---:|---:|---:|
| Peak unified RAM (`macmon`) | 96.3 GB (`67.5 GB` Metal peak) | 91.2 GB | **88.1 GB** | 89.5 GB |
| Median / Peak GPU power | 29.4 W / **57.0 W** | 33.0 W / 81.1 W | 25.6 W / 77.8 W | **20.0 W** / 72.9 W |
| Peak CPU power | 52.0 W | 29.7 W | 21.3 W | **17.0 W** |
| Peak GPU temperature | 97.7 °C | 96.9 °C | **90.3 °C** | 92.3 °C |

## Key Conclusions (4 of 5 Tier 1 Engines Measured)

1. **`Splash 1.7.7 + DFlash2` is the clear speed leader on 6-bit Qwen4-35B-A3B:** It won **every decode cell** across code, prose, thinking-on, and concurrency — and **held `235.6 tok/s` decode at 130k real context** (2.35–2.42× faster than `oMLX` and `mlx-serve`, and 3.38× faster than `llama.cpp`), with **`0.03–0.05 s` cached-prefix TTFT** even at 130k tokens. Even with 100% exact BF16 KV + exact cached states + deterministic verify (`--verify-rows all`), Splash still decoded at **`238–243 tok/s`**.
2. **`mlx-serve 26.12.2` (native MLX) still holds the cold-prefill crown past 14k tokens** (`4,906 → 4,079 → 3,442 tok/s`), runs coolest (`90.3 °C`) with lowest peak RAM (`88.1 GB`), and delivers `0.06–0.11 s` cached TTFT.
3. **`oMLX 0.8.5` remains the fastest MLX-native single-user decoder** (`171 → 100 tok/s`), but trails `Splash + DFlash2` on decode and trails `Splash`, `mlx-serve`, and `llama.cpp` on 55k–130k cached-prefix TTFT (`1.38–1.84 s`).
4. **`llama.cpp` (`2ed8d09`) is rock-solid and lowest-power** (`20.0 W` median GPU, `0.03–0.06 s` cached TTFT), making it the ideal **quality & reliability reference oracle** for `q4m-baseline-quality`, though its prefill (`1.15–2.28k tok/s`) and decode (`70–107 tok/s`) lag Splash by 2–3×.
5. **Remaining Tier 1 engine:** `TensorFold 1.3.10` (`TensorFold/Qwen4-35B-A3B-TFQ-4.60`, 44.4 GB), followed by `q4m-baseline-quality` across the finalists (`Splash` exact vs default, `oMLX`, `mlx-serve`, `llama.cpp`, `TensorFold`).

## Related

- [Phase 1 MLX Sweep: `oMLX 0.8.5` vs `mlx-serve 26.12.2`](2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md)
- [2026-12-06 `oQ6e-mtp` Smoke Tests](2026-12-06-oQ6e-mtp-smoke-tests.md)
- [Qwen4 M5 Max Benchmark Protocol](qwen4-m5-max-protocol.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [Status](../status.md) · [Benchmarks Index](README.md)
