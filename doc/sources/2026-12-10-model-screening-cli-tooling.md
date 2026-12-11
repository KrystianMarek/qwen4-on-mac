# Model-Screening CLI Tooling & Gate 1 Scan Results (2026-12-10)

Empirical capture for `q4m-frontier-screen` (Gate 1) and `q4m-eval-8bit-preflight` on Apple M5 Max (`Mac17,6`, macOS 27.2.1).

## 1. Installed CLI Tooling (`uv tool`, Python 3.12)

| Tool | Version | License | Purpose | Notes |
|---|---:|---|---|---|
| `gguf-radar` | `0.1.9` | MIT | Remote HF range-fetch & local GGUF container/padding/template/YARA scanner | Scans ~50 GB remote GGUFs in ~2 s via 16.78 MB range fetch |
| `modelaudit` | `0.2.61` | MIT | Multi-format (GGUF, safetensors, Jinja2 SSTI, pickle, manifest) static scanner | Installed version `0.2.61` (newer than `0.2.59` dry-run baseline) |
| `protectai/modelscan` | _not installed_ | Apache-2.0 | Excluded | Silently skips `.safetensors` (upstream issue `#290`) |

> **Static-scanner limitation:** Neither `gguf-radar` nor `modelaudit` can detect weight-space sleeper triggers or covert behavioral backdoors hidden inside floating-point or quantized tensors (`microsoft/llm-backdoor-scanner` is CUDA-only). Weight-level diffing is handled in Gate 2 (`q4m-frontier-weight-diff`) and our Cloudroom-8bit forensic diff (`q4m-eval-8bit-engines`).

## 2. Baseline Scans of Already-Cached Stock Checkpoints

| Checkpoint | Format | `gguf-radar 0.1.9` | `modelaudit 0.2.61` | Notes |
|---|---|---|---|---|
| `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`, 2 shards, 52.2 GB) | GGUF v3 | `CLEAN` (`2/2` shards, `MALICIOUS=0`, `SUSPICIOUS=0`) | `Clean` (`9/9` checks passed, `0` findings) | Verified clean stock reference |
| `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (10 shards, 48.7 GB, `~/.omlx/models/`) | MLX safetensors | N/A (not GGUF) | `Clean` on finalized shards (`model-00001..00005` scanned clean before timeout; full-dir scan flagged 7 stale `.cache/huggingface/download/*.incomplete` partial files with out-of-bounds tensor offsets, `0` issues in finalized model files) | Operational gotcha documented in `doc/runbooks/model-screening.md` |

## 3. Remote Pre-Scan Table — Shortlisted Abliterated HF Repositories

All scans performed remotely without downloading full ~50 GB weights.

### GGUF Repositories (`gguf-radar 0.1.9` range-fetch)

| Hugging Face Repo | Sampled File(s) | Format / Arch | Size | Verdict | Notes |
|---|---|---|---:|---|---|
| `davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF` (`rev ba448e06`) | `Qwen4-35B-A3B-Cloudroom-8bit.gguf` | GGUF v3, `qwen4exp`, 882 tensors | 49.42 GiB (53.06 GB) | **`CLEAN`** (`0` mal / `0` susp) | `chat_template` diff vs stock `UD-Q6_K_XL`: only 1 benign 9-line `{%- generation -%}` SFT loss-mask hunk; all 80 MoE routers (`ffn_gate_inp`) are `F32` (Splash-compatible) |
| `OpenUncensored/Qwen4-35B-A3B-Uncensored-GGUF` | `Q4_K_M`, `Q6_K` | GGUF v3, `qwen4exp` | 36.01 / 51.01 GB | **`CLEAN`** (`2/2` sampled) | 5 additional GGUFs (`Q8_0`, `mmproj`, `mtp-*`) not sampled under `--max-files 2` |
| `AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF` | `AD-IQ2_XS` (2 shards) | GGUF v3, `qwen4exp` | 12.71 / 11.52 GB | **`CLEAN`** (`2/2` sampled) | 21 additional GGUFs not sampled under `--max-files 2` |
| `synthetic0x/Qwen4-35B-A3B-Heretic-GGUF` | `BF16`, `IQ1_M` | GGUF v3, `qwen4exp` | 111.09 / 20.67 GB | **`CLEAN`** (`2/2` sampled) | 24 additional GGUFs not sampled under `--max-files 2` |
| `SC117/Qwen4-35B-A3B-abliterated-UD-GGUF` | `P3-LoRA-r2-F16`, `UD-IQ2_XS-00001` | GGUF v3, `qwen4exp` | 69 MB / 12.95 GB | **`CLEAN`** (`2/2` sampled) | 18 additional GGUFs not sampled under `--max-files 2` |

### MLX / Safetensors Repositories (Hub File-Tree, Template & TensorFold `1.4.2` Config Audit)

| Hugging Face Repo | Quant / Shards | Root `tokenizer.json` | Risky / Executable Files | `TensorFold 1.4.2` Admission | Notes |
|---|---|---:|---|---|---|
| `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit` | 8-bit affine g64, 13 shards (`56.14 GiB`) | Yes | **None (`[]`)** | **Admitted** (`qwen4_exp`, 8-bit g64) | 2-pass Triton Full-Hessian Block-OBS + 90-tensor SVD abliteration (`max rel Frob delta 5.65e-5`); includes `model-mtp.safetensors`; top TensorFold 8-bit MLX candidate |
| `AtomicChat/Qwen4-35B-A3B-Uncensored-MLX-AD-8bit` | 8-bit affine g64, 12 shards (`55.79 GiB`) | Yes | **None (`[]`)** | **Admitted** (`qwen4_exp`, 8-bit g64) | Scale-1.8 EN/RU refusal edit; zero `.py` files |
| `cookieshake/Qwen4-35B-A3B-Heretic-v3-KO-Gate-mlx-8bit` | 8-bit affine g64, 12 shards (`54.99 GiB`) | Yes | 4 upstream `*.py` (`encoding_qwen4.py` etc.) | **Admitted** (`qwen4_exp`, 8-bit g64) | Korean-focused (`language: ko`, `KO-Gate`); deprioritized vs `hletrd` |
| `Chungulus/Qwen4-35B-A3B-Uncensored-MLX-8bit` | 8-bit affine g64, 33 shards (`55.78 GiB`) | No | None beyond upstream config | **Admitted** (`qwen4_exp`, 8-bit g64) | Missing root `tokenizer.json` |
| `alexcovo/Qwen4-35B-A3B-OBLITERATED-MLX-6bit` | 6-bit affine g64, 9 shards (`46.1 GiB`) | Yes | Not audited beyond TF probe | **Admitted** (`qwen4_exp`, 6-bit g64) | Confirmed `TensorFold 1.4.2` supports 6-bit MLX on `qwen4_exp` |
| `vanch007/Qwen4-35B-A3B-Uncensored-oQ6e-mtp` | ~6-bit `oQ6e`, 10 shards (`48.7 GiB`) | No | 4 upstream `*.py` | **Admitted** (`qwen4_exp`, 6-bit g64) | Missing root `tokenizer.json`; uses custom HF `*.py` |
| `dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp` | ~4-bit `oQ4e`, 7 shards (`35.2 GiB`) | No | 4 upstream `*.py` | Not tested | Missing root `tokenizer.json`; uses custom HF `*.py` |

## Related

- [Model Screening & Containment Runbook](../runbooks/model-screening.md)
- [2026-12-07 Weight Threat-Screening Research](2026-12-07-abliterated-weight-threat-screening-research.md)
- [2026-12-06 HF Qwen4 Mac Builds Catalog](2026-12-06-hf-qwen4-mac-builds-catalog.md)
- [2026-12-10 8-Bit Cloudroom GGUF Eval Plan](../plans/2026-12-10-8bit-cloudroom-gguf-eval.md)
