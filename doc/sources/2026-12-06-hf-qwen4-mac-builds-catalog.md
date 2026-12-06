# Hugging Face Catalog: Mac-Runnable Qwen4 4-Bit & 6-Bit Builds (2026-12-06)

Live snapshot queried via the Hugging Face Hub API (`https://huggingface.co/api/models`) on **2026-12-06**. At snapshot time there were **229 unique Qwen4 repositories** on the Hub, all derived from **`Qwen/Qwen4-35B-A3B`** (aside from empty placeholders and two unrelated 4B repos). Every 4-bit and 6-bit build fits comfortably within the MacBook Pro M5 Max 128 GB unified memory budget.

> **Clarification on `UD-Q6_K_XL`:** `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`) is quantized from the **stock** `Qwen/Qwen4-35B-A3B` weights (`UD` = Unsloth Dynamic 2.0 mixed-precision recipe), **not** an abliterated or uncensored build.

## 1. Stock `Qwen4-35B-A3B` Builds (4-Bit & 6-Bit)

### MLX / Apple Silicon Native

| Hugging Face Repo | Bits | Size | Downloads | Root `tokenizer.json` | Compatible Local Engines | Notes |
|---|---:|---:|---:|:---:|---|---|
| `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` | ~4-bit | 35.2 GB | 66,353 | No | `oMLX`, `mlx-serve` | Most downloaded MLX build; mixed-precision `oQ` + MTP |
| `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` | ~6-bit | 48.7 GB | 19,946 | No | `oMLX`, `mlx-serve` | High-precision `oQ` + MTP; recommended Cycle 1 MLX anchor |
| `unsloth/Qwen4-35B-A3B-MLX-4bit` | 4-bit | 34.9 GB | 35,101 | Yes | `oMLX`, `mlx-serve`, `Splash`, `nanoattention` | Unsloth Dynamic 4-bit MLX; widest MLX cross-engine compatibility (incl. `nanoattention` 4/8-bit limit) |
| `mlx-community/Qwen4-35B-A3B-4bit` | 4-bit | 32.2 GB | 23,235 | Yes | `oMLX`, `mlx-serve`, `Splash`, `nanoattention` | Standard 4-bit MLX (multimodal) |
| `mlx-community/Qwen4-35B-A3B-4bit-text` | 4-bit | 31.3 GB | 8,186 | Yes | `oMLX`, `mlx-serve`, `Splash`, `nanoattention` | Text-only 4-bit MLX (vision encoder stripped) |
| `mlx-community/Qwen4-35B-A3B-6bit` | 6-bit | 46.1 GB | 5,486 | Yes | `oMLX`, `mlx-serve`, `Splash` | Standard 6-bit MLX; works with Splash MLX loader (unlike `oQ6e-mtp`) |
| `mlx-community/Qwen4-35B-A3B-6bit-text` | 6-bit | 45.2 GB | 2,642 | Yes | `oMLX`, `mlx-serve`, `Splash` | Text-only 6-bit MLX |
| `Duckets/Qwen4-35B-A3B-Splash-4bit` | 4-bit | 30.4 GB | 2,083 | Yes | `Splash` | Pre-packed specifically for Splash |

### GGUF (`llama.cpp`, `Splash 1.7.7`, and `mlx-serve --mlx-gguf`)

| Hugging Face Repo | Downloads | 4-Bit Variants | 6-Bit Variants | Notes |
|---|---:|---|---|---|
| `unsloth/Qwen4-35B-A3B-GGUF` | 11,246,009 | `UD-IQ4_XS` (32.0 GB), `UD-Q4_K_M` (35.2 GB), `UD-Q4_K_XL` (36.2 GB) | `UD-Q6_K` (50.9 GB), `UD-Q6_K_XL` (52.2 GB) | Unsloth Dynamic 2.0, 2-shard layout with reusable PLE shard 2 |
| `ggml-org/Qwen4-35B-A3B-GGUF` | 1,124,488 | `Q4_K_M` (32.9 GB, 3 shards) | — | Official `llama.cpp` org build |
| `lmstudio-community/Qwen4-35B-A3B-GGUF` | 544,417 | `Q4_K_M` (36.1 GB) | `Q6_K` (51.3 GB) | Single-file GGUF builds |
| `bartowski/Qwen4-35B-A3B-GGUF` | 255,740 | `IQ4_XS` (32.2 GB), `Q4_K_M` (37.3 GB) | `Q6_K_S` (52.0 GB), `Q6_K` (53.3 GB), `Q6_K_L` (54.9 GB) | Standard imatrix GGUF builds |

### Engine-Specific Formats (TensorFold TFQ & Osaurus JANG)

| Hugging Face Repo | Bits / Format | Size | Downloads | Root `tokenizer.json` | Bundled DFlash2 | Compatible Local Engine | Notes |
|---|---|---:|---:|:---:|:---:|---|---|
| `TensorFold/Qwen4-35B-A3B-TFQ-4.60` | 4.60 bpw TFQ | 44.4 GB | 220 | No | No | `TensorFold 1.3.10` | Highest official TensorFold TFQ repo on HF (`tensorfold-native` ships bundled tokenizer) |
| `TensorFold/Qwen4-35B-A3B-TFQ-4.05` | 4.05 bpw TFQ | 42.2 GB | 88 | No | No | `TensorFold 1.3.10` | Official ~4-bit TensorFold TFQ repo |
| `aakaashj/Qwen4-35B-A3B-TFQ-Ultra` | ~4.5+ bpw TFQ | 47.1 GB | 124 | Yes | No | `TensorFold 1.3.10` | Community TFQ-Ultra build |
| `aakaashj/Qwen4-35B-A3B-TFQ-Balanced` | ~4.0+ bpw TFQ | 43.0 GB | 76 | Yes | No | `TensorFold 1.3.10` | Community TFQ-Balanced build |
| `OsaurusAI/Qwen4-35B-A3B-JANG_4M` | 4-bit JANG | 36.8 GB | 462 | Yes | Yes | `Osaurus` / `vMLX` (Tier 2) | Runtime-locked JANG with bundled DFlash2 |
| `OsaurusAI/Qwen4-35B-A3B-JANG_6M` | 6-bit JANG | 45.1 GB | 349 | Yes | Yes | `Osaurus` / `vMLX` (Tier 2) | Runtime-locked JANG with bundled DFlash2 |

## 2. Abliterated / Uncensored `Qwen4-35B-A3B` Builds (4-Bit & 6-Bit)

### MLX

| Hugging Face Repo | Bits | Size | Downloads | Root `tokenizer.json` | Compatible Local Engines | Notes |
|---|---:|---:|---:|:---:|---|---|
| `dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp` | ~4-bit | 35.2 GB | 9,191 | No | `oMLX`, `mlx-serve` | Most downloaded uncensored MLX; preserves `oQ4e` + MTP |
| `vanch007/Qwen4-35B-A3B-Uncensored-oQ6e-mtp` | ~6-bit | 48.7 GB | 2,566 | No | `oMLX`, `mlx-serve` | 6-bit uncensored `oQ6e` + MTP |
| `Chungulus/Qwen4-35B-A3B-Uncensored-MLX-oQ4e-MTP` | ~4-bit | 35.2 GB | 1,815 | No | `oMLX`, `mlx-serve` | Alternate uncensored `oQ4e-mtp` build |
| `orcarouter/Qwen4-35B-A3B-abliterated-MLX` | ~4 / ~5-6-bit | 34 GB / 43 GB subdirs | 0 (102 likes) | No | `oMLX`, `mlx-serve` | Contains two mixed-precision MLX subdirectories |
| `Shiftedx/Qwen4-35B-A3B-MLX-4bit-Abliterated` | 4-bit | 32.2 GB | 5,031 | No | `oMLX`, `mlx-serve` | Abliterated 4-bit MLX |
| `AtomicChat/Qwen4-35B-A3B-Uncensored-MLX-AD-4bit` | 4-bit | 35.6 GB | 869 | Yes | `oMLX`, `mlx-serve`, `Splash`, `nanoattention` | Adaptive Dynamic 4-bit MLX |
| `alexcovo/Qwen4-35B-A3B-OBLITERATED-MLX-4bit-text` | 4-bit | 31.3 GB | 359 | Yes | `oMLX`, `mlx-serve`, `Splash`, `nanoattention` | OBLITERATUS base (no MTP tensors) |
| `alexcovo/Qwen4-35B-A3B-OBLITERATED-MLX-6bit` | 6-bit | 46.1 GB | 226 | Yes | `oMLX`, `mlx-serve`, `Splash` | OBLITERATUS base (no MTP tensors) |

### GGUF (`llama.cpp`, `Splash 1.7.7`, and `mlx-serve --mlx-gguf`)

| Hugging Face Repo | Downloads | 4-Bit Variants | 6-Bit Variants | Notes |
|---|---:|---|---|---|
| `OpenUncensored/Qwen4-35B-A3B-Uncensored-GGUF` | 2,434,709 | `Q4_K_M` (36.0 GB) | `Q6_K` (51.0 GB) | Includes separate 1.3 GB `mtp-...-Q4_K_M.gguf` |
| `AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF` | 1,876,298 | `AD-IQ4_XS` (35.4 GB), `AD-Q4_K_M` (38.6 GB) | `AD-Q6_K` (54.1 GB) | Highest-liked uncensored GGUF (845 likes); Adaptive Dynamic |
| `synthetic0x/Qwen4-35B-A3B-Heretic-GGUF` | 1,051,409 | `IQ4_XS` (33.6 GB), `Q4_K_M` (36.0 GB) | `Q6_K` (51.0 GB) | Heretic abliteration + separate 1.3 GB MTP GGUF |
| `SC117/Qwen4-35B-A3B-abliterated-UD-GGUF` | 777,324 | `UD-IQ4_XS` (32.0 GB), `UD-Q4_K_M` (35.2 GB), `UD-Q4_K_XL` (36.2 GB) | `UD-Q5_K_XL` (43.2 GB) | Unsloth Dynamic 2-shard layout |
| `dealignai/Qwen4-35B-A3B-UNCENSORED-GGUF` | 167,622 | `Q4_K_M` (37.4 GB) | `Q6_K` (51.3 GB) | Separate 1.3 GB MTP GGUF; also offers `JANG_4M` / `JANG_6M` repos |

## 3. Compatibility & Selection Notes for Cycle 1

1. **Recommended Cycle 1 starting checkpoint:** `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (48.7 GB) establishes the 6-bit quality anchor with MTP intact on both `oMLX 0.8.5` and `mlx-serve 26.12.2` (~4.8 GB already cached locally).
2. **Best second download (3-way engine reuse):** `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`, 52.2 GB) unlocks `Splash 1.7.7 + DFlash2`, `llama.cpp`, and `mlx-serve --mlx-gguf` on identical 6-bit weights.
3. **Widest 4-bit MLX probe:** `unsloth/Qwen4-35B-A3B-MLX-4bit` (34.9 GB) includes root `tokenizer.json` and runs across `oMLX`, `mlx-serve`, `Splash`, and Tier 2 `nanoattention` (which only accepts 4-bit or 8-bit MLX).
4. **TensorFold HF repo ID verification:** The official live TensorFold Hugging Face repos are `TensorFold/Qwen4-35B-A3B-TFQ-4.60` (44.4 GB) and `TensorFold/Qwen4-35B-A3B-TFQ-4.05` (42.2 GB), alongside community `aakaashj/Qwen4-35B-A3B-TFQ-Ultra` (47.1 GB).

## Related

- [Qwen4 M5 Max Benchmark Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [2026-12-06 Spock's Research Desk Qwen4 update](2026-12-06-spocks-research-desk-qwen4-update.md)
- [Sources Index](README.md) · [Wiki Index](../index.md)
