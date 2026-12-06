# 2026-12-06 Phase 1 Speed Sweep: `oMLX 0.8.5` vs `mlx-serve 26.12.2` (`oQ6e-mtp`)

Head-to-head throughput, long-context scaling (1.7k → 130k real tokens), prefix-cache reuse, thinking-on, concurrency (`c=1,2,4,8`), prose vs code, and thermal/power comparison on identical **`mlx-community/Qwen4-35B-A3B-oQ6e-mtp`** weights (ticket `q4m-baseline-speed`).

## Machine & Test Configuration

- **Machine:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, ~614 GB/s)
- **OS & Power:** macOS 27.2.1 (Build `26B131`), AC power attached (80%), Energy Mode `0` (Automatic), lid open, no competing GPU/disk load, 15 s cooldown between engines
- **Checkpoint:** `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (48.7 GB on disk, 6-bit mixed-precision MLX + native MTP head)
- **Engines:**
  - **`oMLX 0.8.5`:** `omlx serve --headless --no-hf-cache`, isolated `--base-path`, `trust_remote_code=true`, `mtp_enabled=true`, `max_context_window=262144`, `hot_cache_max_size=8GB`, `max_concurrent_requests=8`
  - **`mlx-serve 26.12.2` (`fast`, `mlx 0.33.0`, NAX on):** `mlx-serve --serve --mtp --ple-gpu --no-pld --prefix-cache-mem 8GB --max-concurrent 8 --warmup-full`
- **Harness:** [`bench/openai-bench.py`](../../bench/openai-bench.py) (3-run medians unless noted; `--extra '{"reasoning_effort":"none","temperature":0.7,"top_p":0.8,"top_k":20}'` for non-thinking, `reasoning_effort="high", temperature=1.0, top_p=0.95, top_k=20` for thinking-on)

## 1. Code Prompt Scaling & Prefix-Cache Reuse (1.7k → 130k Real Tokens, Thinking OFF, 256 Out)

| Real Prompt Tok | `oMLX` TTFT (s) | `mlx-serve` TTFT (s) | `oMLX` Prefill (tok/s) | `mlx-serve` Prefill (tok/s) | `oMLX` Cached TTFT (s) | `mlx-serve` Cached TTFT (s) | `oMLX` Decode (tok/s) | `mlx-serve` Decode (tok/s) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **~1,749** | **0.42** | 0.51 | **4,166** | 3,433 | 0.11 | **0.06** | **171.2** | 135.3 |
| **~13,839** | 3.34 | **2.82** | 4,140 | **4,906** | 0.24 | **0.06** | **138.1** | 118.4 |
| **~55,298** | 14.93 | **13.56** | 3,702 | **4,079** | 1.38 | **0.07** | 122.7 | **127.2** |
| **~129,565** | 43.10 | **37.65** | 3,003 | **3,442** | 1.84 | **0.11** | **100.1** | 97.5 |

## 2. Thinking-ON Sweep (`reasoning_effort="high"`, 1,024 Max Tokens)

| Real Prompt Tok | `oMLX` TTFT (s) | `mlx-serve` TTFT (s) | `oMLX` Prefill (tok/s) | `mlx-serve` Prefill (tok/s) | `oMLX` Decode (tok/s) | `mlx-serve` Decode (tok/s) |
|---:|---:|---:|---:|---:|---:|---:|
| **~4,066** | **1.38** | 1.50 | **2,943** | 2,713 | **130.9** | 119.4 |
| **~32,399** | 10.26 | **9.61** | 3,159 | **3,371** | **124.2** | 101.7 |

## 3. Concurrency Scaling (~4,068 Prompt Tokens, 256 Out, Thinking OFF)

| Concurrent | `oMLX` Aggregate (tok/s) | `oMLX` Per-Request (tok/s) | `mlx-serve` Aggregate (tok/s) | `mlx-serve` Per-Request (tok/s) |
|---:|---:|---:|---:|---:|
| **1** | **149** | **148.3** | 122 | 121.6 |
| **2** | 69 | 37.9 | **110** | **60.4** |
| **4** | **106** | 31.6 | 99 | **35.7** |
| **8** | **120** | **17.3** | 106 | 13.5 |

## 4. Prose Sweep (`doc/considerations/tok-s-vs-quality-tradeoffs.md`, 256 Out, Thinking OFF)

| Real Prompt Tok | `oMLX` TTFT (s) | `mlx-serve` TTFT (s) | `oMLX` Prefill (tok/s) | `mlx-serve` Prefill (tok/s) | `oMLX` Decode (tok/s) | `mlx-serve` Decode (tok/s) |
|---:|---:|---:|---:|---:|---:|---:|
| **~3,345** | 1.23 | **1.07** | 2,720 | **3,141** | **130.2** | 107.6 |
| **~9,920** | **3.29** | 3.41 | **3,013** | 2,909 | **134.2** | 110.7 |
| **~39,504** | 13.13 | **11.92** | 3,009 | **3,314** | **124.1** | 106.0 |

## 5. Memory, Power & Thermal Telemetry (`macmon`, 2 s Sampling)

| Metric | `oMLX 0.8.5` | `mlx-serve 26.12.2` |
|---|---:|---:|
| Peak unified RAM usage (`macmon`) | 91.2 GB | **88.1 GB** |
| Median / Peak GPU power | 33.0 W / 81.1 W | **25.6 W / 77.8 W** |
| Peak CPU power | 29.7 W | **21.3 W** |
| Peak system power | **161.5 W** | 182.5 W |
| Peak GPU temperature | 96.9 °C | **90.3 °C** |

## Key Takeaways

1. **`mlx-serve 26.12.2` dominates long-context cold prefill and prefix-cache reuse:** From 14k to 130k tokens, `mlx-serve` leads cold prefill by **+10% to +18.5%** (`4,906` vs `4,140` tok/s at 14k; `3,442` vs `3,003` at 130k). On warm prefix reuse, `mlx-serve` returns the first token at **130k context in `0.11 s`** vs `oMLX`'s `1.84 s` (**16.7× faster**; **19.7× faster** at 55k: `0.07 s` vs `1.38 s`). For multi-turn coding agents repeatedly sending large cached prefixes, `mlx-serve`'s turn-to-turn latency advantage is decisive.
2. **`oMLX 0.8.5` leads single-user decode across code, prose, and thinking-on:** `oMLX`'s Lightning MTP verify cycle runs ~25% faster per round (`~13.0 ms/cycle` vs `mlx-serve`'s `~16.6 ms/cycle`) and maintains higher depth-2 acceptance past 8k context (where `mlx-serve` shifted from `depth_policy=accept` to `legacy` at 14k). As a result, `oMLX` led single-user decode by **+17% to +26%** on 1.7k–14k code, prose, and 32k thinking-on (`124.2` vs `101.7 tok/s`), while tying closely at 55k–130k code (`100.1` vs `97.5 tok/s`).
3. **Concurrency ceiling on Qwen4 MoE + MTP:** Neither engine scaled aggregate decode above single-user MTP decode at `c=2..8` (because batch > 1 disables exclusive MTP and activates more distinct MoE experts per step). At `c=2`, `oMLX` dipped sharply to `69 tok/s` aggregate (`37.9` per-request), whereas `mlx-serve` stayed smooth at **`110 tok/s` aggregate (`60.4` per-request, +59%)**.
4. **Thermals & memory:** Both engines stayed comfortably inside 128 GB unified memory even at 130k context with an 8 GB hot KV cache (`88.1`–`91.2 GB` peak RAM); `mlx-serve` ran **6.6 °C cooler** (`90.3 °C` vs `96.9 °C`) and used 3.1 GB less peak RAM.

## Related

- [2026-12-06 `oQ6e-mtp` Smoke Tests](2026-12-06-oQ6e-mtp-smoke-tests.md)
- [Qwen4 M5 Max Benchmark Protocol](qwen4-m5-max-protocol.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [Status](../status.md) · [Benchmarks Index](README.md)
