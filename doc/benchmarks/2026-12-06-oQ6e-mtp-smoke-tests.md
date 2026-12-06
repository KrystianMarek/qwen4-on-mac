# 2026-12-06 Smoke Tests & Initial M5 Max Readings (`oQ6e-mtp`)

First empirical verification of **`mlx-community/Qwen4-35B-A3B-oQ6e-mtp`** (48.7 GB on disk, 6-bit mixed-precision MLX with native MTP head) on **`oMLX 0.8.5`** and **`mlx-serve 26.12.2`** (M5 NAX) for ticket `q4m-baseline-engines`.

## Environment

- **Hardware:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, ~614 GB/s)
- **OS:** macOS 27.2.1 (default Apple Metal working-set cap 107.5 GB; `iogpu.wired_limit_mb` unset)
- **Checkpoint:** `/Users/krystian/.omlx/models/Qwen4-35B-A3B-oQ6e-mtp` (`mlx-community/Qwen4-35B-A3B-oQ6e-mtp`)
- **Harness:** [`bench/smoke-test.py`](../../bench/smoke-test.py) + [`bench/openai-bench.py`](../../bench/openai-bench.py) (1,024-target / ~1,748 real code prompt tokens, 128 output tokens, non-thinking sampling `temperature=0.7, top_p=0.8, top_k=20`, no `presence_penalty`)
- **Isolation:** One engine active at a time; isolated server state in `/tmp/` (user `~/.omlx/settings.json` untouched)

## Functional Smoke-Test Results

| Check | `oMLX 0.8.5` (MTP ON) | `oMLX 0.8.5` (MTP OFF) | `mlx-serve 26.12.2` (MTP ON, `--ple-gpu`) |
|---|---|---|---|
| `/v1/models` visibility | Pass | Pass | Pass (`context_length: 1048576`, `mtp_loaded: true`) |
| Cold / warm load | 10.22 s cold (`45.74 GB` actual) | 6.65 s warm (`45.19 GB` actual) | 28 s cold w/ `--warmup-full` (7 s warm; `48.7 GB` resident) |
| Basic completion (`READY`) | Pass (`reasoning` separated) | Pass (`reasoning` separated) | Pass (`reasoning` separated) |
| Tool calling (`get_weather`) | Pass (`tool_calls`, no leaked markup) | Pass (`tool_calls`, no leaked markup) | Pass (`tool_calls`, no leaked markup) |
| `reasoning_effort: "off"` | Thinking OFF (`reasoning_chars: 0`) | Thinking OFF (`reasoning_chars: 0`) | **Ignored — stayed thinking ON (`303` chars)** |
| `reasoning_effort: "none"` | Thinking OFF (`reasoning_chars: 0`) | — | **Thinking OFF (`reasoning_chars: 0`)** |
| `enable_thinking: false` | Thinking OFF (`reasoning_chars: 0`) | — | **Thinking OFF (`reasoning_chars: 0`)** |
| `reasoning_effort: "low"` / `"high"` | Pass (53 / 340 reasoning chars) | Pass (53 / 251 reasoning chars) | Pass (60 / 156 reasoning chars) |

## Initial Throughput Readings (~1,748 Prompt Tokens, 128 Output Tokens, Thinking OFF)

| Engine | Speculative / Flags | Trials | TTFT (s) | Prefill (tok/s) | Decode (tok/s) | Notes |
|---|---|---:|---:|---:|---:|---|
| **`oMLX 0.8.5`** | Lightning MTP ON (default) | 3 (median) | **0.44** | **4,009** | **179.8** | Server-side: `186.3 / 181.1 / 154.0 tok/s`; runs 1–2 got `copy=31/42` prompt-copy draft hits inside Lightning MTP |
| **`oMLX 0.8.5`** | MTP OFF (control) | 1 | **0.42** | **4,158** | **121.0** | Enables 80 exact hybrid projection pairs (disabled when MTP verify is active) |
| **`mlx-serve 26.12.2`** | Native MTP ON (`--mtp --ple-gpu --no-pld --warmup-full`) | 3 (median) | **0.38** | **4,619** | **165.9** | **+15% faster prefill** than `oMLX`; server-side: `177.4 / 145.1 / 167.8 tok/s` (`--no-pld` disabled prompt-copy) |
| **`mlx-serve 26.12.2`** | Plain / MTP OFF (`--no-mtp --ple-gpu --no-pld --warmup-full`) | 3 (median) | **0.38** | **4,612** | **113.6** | **+46.0% net MTP decode speedup** (`113.6 → 165.9 tok/s`) with zero prefill penalty |

## Operational Findings & Protocol Updates

1. **`oMLX 0.8.5` requires `trust_remote_code: true` per model for `oQ6e-mtp`:** Default `model_settings.json` sets `trust_remote_code: false`, causing HTTP 409 because the checkpoint ships `tokenization_qwen4.py` / `processing_qwen4.py`. Enabling `"trust_remote_code": true` resolves it immediately.
2. **Use `"reasoning_effort": "none"` (or `"enable_thinking": false`) across engines:** `mlx-serve 26.12.2` follows OpenAI naming (`"none"` turns thinking off) and ignores Qwen4's raw `"off"` string, leaving thinking enabled. Both `oMLX 0.8.5` and `mlx-serve 26.12.2` honor `"reasoning_effort": "none"` and `"enable_thinking": false`. Updated [`bench/smoke-test.py`](../../bench/smoke-test.py) and [qwen4-m5-max-protocol.md](qwen4-m5-max-protocol.md).
3. **Prompt-copy drafting parity:** `mlx-serve` enables Prompt Lookup Decoding (`--pld`) by default; we passed `--no-pld` for synthetic filler fairness. In `oMLX`, Lightning MTP also performs prompt-copy drafting (`copy=31/42 in 6` on repeated code blocks, lifting decode from `154` to `181–186 tok/s`). In the full `q4m-baseline-speed` sweep we must compare both code (with/without PLD) and novel prose prompts so prompt-copy hits are separated from pure speculative speed.
4. **`mlx-serve 26.12.2` DFlash2 status on Qwen4:** Launching `--no-mtp --drafter RadixArk-Qwen4-35B-A3B-Dflash2` logged `[plugin] qwen4_exp: the drafter ... needs the plugin's trunk_weight and layer capture: served without it` and fell back to plain decoding (`drafter_loaded: false`). DFlash2 testing remains scoped to **`Splash 1.7.7`** and **`llama.cpp`** (and Tier 2 `nanoattention`).

## Related

- [Qwen4 M5 Max Benchmark Protocol](qwen4-m5-max-protocol.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [2026-12-06 Hugging Face Qwen4 Mac Builds Catalog](../sources/2026-12-06-hf-qwen4-mac-builds-catalog.md)
- [Status](../status.md) · [Benchmarks Index](README.md)
