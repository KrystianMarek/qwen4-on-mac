# 2026-12-06 Max Context Window Test (`1,048,576` Tokens): Designated Daily Driver (`Splash 1.7.7 + DFlash2`)

Empirical stress test of our designated 6-bit daily driver (**`Splash 1.7.7 + RadixArk/Qwen4-35B-A3B-Dflash2`** on **`unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL`**) at Qwen4-35B-A3B's full native **1,048,576-token (`1024K`)** context window on Apple M5 Max 128 GB (`Mac17,6`, macOS 27.2.1, AC power, Energy Mode `0`, ticket `q4m-daily-driver-maxctx`).

## Server Configuration Verified

```bash
splash serve \
  --model unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL \
  --model-dir /Users/krystian/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL \
  --draft-model /Users/krystian/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2 \
  --language-only \
  --offline \
  --host 127.0.0.1 \
  --port 18106 \
  --ple-memory off \
  --max-context 1024K \
  --max-concurrent-requests 8 \
  --thinking-token-budget 2048 \
  --no-webui
```

- **Ready time:** `3 s` (weights loaded in `3.79 s`; idle Metal allocation `54.15 GB`, identical to `160K` because Splash allocates KV extents dynamically in `90 MB` increments).
- **Effective context confirmed by `/status`:** `maximum_context_tokens: 1048576` (`bound: model`, `kv_format: int8`, `cached_states: int8`, `activations: bf16`, `verify_rows: auto`, `kv_capacity_tokens: 5,234,688` dynamic RAM capacity across `58.42 GB` headroom + `32.0 GiB` SSD spill quota).

## Scaling Results (`36k` → `1,006,108` Real Tokens)

Executed via [`bench/quality-eval.py`](../../bench/quality-eval.py) Suite 5 (`long_context`, 4 scattered code needles at 10% / 35% / 65% / 90% depth + cross-file synthesis, `reasoning_effort="none"`) plus a 256-token sustained decode audit at `1,006,108` tokens. (36k & 140k rows from [2026-12-06-6bit-quality-eval.md](2026-12-06-6bit-quality-eval.md) shown for full curve continuity.)

| Real Prompt Tokens | % of 1M Window | Cold TTFT (s) | Net Cold Prefill (tok/s) | Cached TTFT — Client / Server (s) | Cached Decode (tok/s) | Multi-Needle Retrieval |
|---:|---:|---:|---:|---:|---:|---:|
| **36,058** | 3.4% | 11.54 | 3,125 | **0.055** / ~0.04 | ~200+ | **4/4** |
| **140,068** | 13.4% | 47.29 | 2,962 | **0.072** / ~0.06 | ~220 | **4/4** |
| **262,423** | 25.0% | 67.64 (67.48 srv) | **3,889** | **0.054** / **0.043** | **166–214** (`3.3–4.7` tok/cyc) | **4/4** |
| **524,493** | 50.0% | 167.43 (167.08 srv) | **3,139** | **0.101** / **0.072** | **176–205** (`3.7–5.2` tok/cyc) | **4/4** |
| **1,006,095** | **96.0%** | 423.67 (422.97 srv) | **2,317** | **0.155** / **0.115** | **138–195** (`3.5–5.4` tok/cyc) | **4/4** |
| **1,006,108** *(256-tok audit)* | **96.0%** | — *(cached)* | — | **0.175** / **0.130** | **140.1** (`3.9` tok/cyc, `1.995 s` total) | **All 4 modules accurate** |

> Note: At `1,006,095` tokens, `26,240` prefix tokens were reused from the prior `524k` run (`979,855` newly prefilled tokens in `422.97 s` = `2,317 tok/s` net prefill).

## Memory, SSD Spill & Thermals (`macmon` + `/status`)

| Metric | Value | Notes |
|---|---:|---|
| **Peak unified RAM (`macmon`)** | **100.8 GB** / 128 GB | **27+ GB free headroom** even with `1,006,108` tokens active |
| **SSD KV spill used (`disk.used_bytes`)** | **0 B** (`spilled_kv_read_bytes: 0`) | Entire 1M-token INT8 KV cache + states stayed **100% RAM-resident** |
| **Splash token cache hit rate** | **78.4%** (`6.41M / 8.18M` tokens) | 11/13 requests hit prefix cache; `0` failures |
| **GPU power (`macmon`, 2 s samples)** | **34.0 W** med / **88.1 W** max | `15.3 W` max CPU, `156.8 W` max system power |
| **Peak GPU temperature** | **96.6 °C** | `thermal_state: nominal`, `metal.healthy: true`, `capacity_failures: 0` |

## Conclusions

1. **Full 1,048,576-token native context is production-usable on this M5 Max 128 GB:** `Splash 1.7.7 + DFlash2` (`UD-Q6_K_XL`) kept the entire **1,006,108-token** context 100% resident in RAM (`100.8 GB` peak, zero SSD spill), scored **12/12 (4/4 at 262k, 524k, and 1,006k)** on multi-needle cross-file retrieval, answered cached follow-ups in **`0.115–0.175 s`**, and sustained **`140.1 tok/s` decode** (still well above our 100+ tok/s single-stream target!).
2. **Safe to ship `--max-context 1024K` as the daily-driver default:** Because Splash allocates KV extents on demand, setting `--max-context 1024K` adds zero idle memory overhead (`54.15 GB` idle, 3 s startup) while removing any artificial `160K` ceiling for giant monorepo or log-analysis sessions.

## Related

- [Designated Daily Driver Runbook](../runbooks/daily-driver-splash-qwen4.md)
- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md)
- [Phase 2 GGUF Speed Sweep](2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)
