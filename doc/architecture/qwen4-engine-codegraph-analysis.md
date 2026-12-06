# Qwen4 Apple Silicon Engine Architecture — CodeGraph Analysis

Code-level comparative analysis of the six relevant inference engine repositories cloned locally into `external/` (gitignored) and indexed with `codegraph` on 2026-12-06. Every architectural claim and operational caveat below is verified directly against source files on disk.

## Indexed Repositories

| Engine | Repo & Commit (`external/`) | CodeGraph Index | Primary Qwen4 Implementation |
|---|---|---|---|
| **oMLX** | `jundot/omlx` @ `4fb81c9` | 1,500 files, 62,507 nodes, 168,188 edges | Python + Metal (`omlx/patches/mlx_vlm_qwen4_exp_compat/`, `omlx/custom_kernels/`, `omlx/speculative/dflash/`) |
| **mlx-serve** | `ddalcu/mlx-serve` @ `8539359` | 1,719 files, 32,228 nodes, 84,098 edges | Zig + Metal + MLX (`src/plugins/qwen4_exp/`, 25+ Zig/Metal files) |
| **Splash** | `incoai/splash` @ `26e237f` | 853 files, 37,960 nodes, 133,034 edges | C++ / ObjC / Metal + Python server (`runtime/model/Qwen4Exp.{hpp,cpp}`, `runtime/model/Runtime.cpp`, `server/`) |
| **TensorFold** | `ashhart/TensorFold` @ `d7fcc8d4` | 4,198 files, 91,171 nodes, 250,112 edges | Zig + Metal (`zig/src/families/qwen4/` — 118 files, `zig/kernels/metal/tfq6/tfq6.metal`) |
| **nanoattention** | `justrach/nanoattention` @ `17d0673` | 129 files, 3,162 nodes, 8,628 edges | Zig + Metal megakernels (`src/mega/qwen4.metal`, `src/config.zig`, `src/model.zig`) |
| **llama.cpp** | `ggml-org/llama.cpp` @ `4f96610` | 3,629 files, 76,861 nodes, 270,220 edges | C++ / ggml-metal (`src/models/qwen4exp.cpp`, `common/speculative.cpp`, `common/chat.cpp`) |

> Note: CodeGraph currently parses Python, C/C++, ObjC, Swift, TypeScript/JS, and Metal (most shaders); Zig source files (`.zig`) inside `mlx-serve`, `TensorFold`, and `nanoattention` were analyzed alongside CodeGraph via direct source inspection.

## Side-by-Side Architecture Comparison

| Dimension | oMLX (`4fb81c9`) | mlx-serve (`8539359`) | Splash (`26e237f`) | TensorFold (`d7fcc8d4`) | nanoattention (`17d0673`) | llama.cpp (`4f96610`) |
|---|---|---|---|---|---|---|
| **M5 NAX Metal kernels** | Custom QSA & residual Metal kernels (`omlx/custom_kernels/`) | Dedicated M5 NAX QSA kernel (`qsa_nax.metal` / `msv_qsa_score`), shared across prefill/decode/verify | Native Metal + optional ANE FFN offload (`runtime/ops/AneFfn.hpp`, `--disable-ane`) | Native Metal `tfq6` + NAX tiles (`Tfq6NaxTg16` in `tfq6.metal`), `metal_{attention,experts,gdn,hc,ple,tfq6}.zig` | Fused Metal megakernels (`src/mega/qwen4.metal`: `mk_qwen4_router_bf16_topk`, GPU SplitMix64 PLE hash) | Standard `ggml-metal` (`src/models/qwen4exp.cpp`) |
| **PLE (n-gram table) strategy** | `virtual_ple.py` / SSD offload toggle; RAM-resident on 128 GB | Deferred PLE (`ple_defer` + `flushDeferredPle`) to avoid GPU barriers; `--ple-gpu` no-copy GPU wrap; reads Unsloth GGUF 2nd shard in place | `Qwen4PleHash` + `SparseRowStore` (`--ple-memory`) | `metal_ple.zig`; lookup tables fit RAM or stay on disk per device fit report | GPU SplitMix64 hash + dilated conv (`ple_token_at` in `src/mega/qwen4.metal`) | Lazy-loaded mmap from GGUF shard 2 by default |
| **Speculative decoding** | Lightning MTP; `main` also has `omlx/speculative/dflash/` (`DFlash2DraftModel`) & PR #5928 Splash engine (not in `0.8.5` release) | Native Qwen4 MTP (`mtp.zig`, solo rounds by design; grouped-expert NAX tile reverted as loss) | Automatic RadixArk DFlash2 verified in `runtime/model/Runtime.cpp` | Release `v1.3.10` runs `--no-drafts` on Qwen4 Metal; DFlash2 exists on CUDA / other families | RadixArk DFlash2 (`--draft`) with bit-identical greedy parity | `draft-mtp` (`common_speculative_impl_draft_mtp`) and `draft-dflash2` |
| **Quantization formats** | MLX `oQ` 3–8 bit (`oQ8e`/`oQ6e`/`oQ4e-mtp`) | MLX `oQ` packs **AND** native `--mlx-gguf` for Unsloth `qwen4exp` GGUFs (affine g32) | Unsloth/ggml GGUFs + HF MLX packs (must have root `tokenizer.json`) | `TFQ-Ultra-4.50bpw` (`TFP6` zero-LUT ALU) + `main` `#6394` MLX 8-bit | **4-bit and 8-bit MLX only** (`supportedBits`: `bits == 4 \|\| bits == 8`, no 6-bit) | All GGUF quants (`UD-Q6_K_XL`, `UD-Q4_K_XL`, `Q8_0`, etc.) |
| **Concurrency & caching** | Continuous batching + tiered RAM/SSD KV cache | Per-slot batched attention (`perSlotBatchedAttn` past 1024 KV, M5 Max `descBatchedAttn` 2k–32k); prefill yields 25% share to decode (`DEFAULT_DECODE_SHARE = 0.25`) | `runtime/engine/Cache.hpp` persistent SSD tier + v1.7.7 end-of-reply agent cache | Server admission + disk prompt cache (`--prompt-cache-gib`, `--prompt-cache-disk`) | Single-stream CLI & C API (no HTTP server) | Multi-slot `llama-server` with hybrid context checkpoints |
| **`reasoning_effort` & `thinking_budget`** | `_apply_qwen4_moe_reasoning_mode()` strips conflicting `enable_thinking`; **`ThinkingBudgetProcessor` auto-sets a budget ONLY on grammar-constrained requests** unless configured per-model (`thinking_budget_enabled`) | Pure-Zig Jinja2 template + `generation_defaults` hierarchy (`--reasoning-effort` / request body) | First-class `--reasoning-effort`, `--default-reasoning-effort`, and **in-verifier `--thinking-token-budget`** (`Runtime.cpp:379` cuts off thinking cleanly mid-DFlash2 verify!) | `--thinking`/`--no-thinking`, `--reasoning-effort`, `--thinking-budget`, `--loop-guard`, `--loop-guard-stop`, `--tool-think-close`; bundled `qwen4-ultra` tokenizer (`qwen4_release_assets.zig`) | CLI / `tools/chat.py` (no OpenAI reasoning API) | `jinja::caps_apply_reasoning_effort()` (`common/chat.cpp:1278`) |
| **Tool calling** | `qwen3_coder` XML parser (`omlx/patches/mlx_vlm_qwen4_exp_compat/chat.py`) | Native Zig tool dialects (`src/host/chat/tools/`) + format corpus tests | Native OpenAI/Responses/Messages tool parser (`server/dialects/openai.py`) | Native OpenAI tool parser + `--tool-think-close` | `tools/qwen4_tool_protocol.py` (CodeGraff adapter only) | `common/chat.cpp` native Qwen4 tool parser |

## Key Code-Verified Findings That Change Our Plans

1. **Root cause hypothesis for `oMLX` coding-agent runaway (`Aider`/`hart` score 0 in `gitmlxbench`):**
   - In `external/omlx/omlx/server.py:5375-5385`, `oMLX` automatically applies `thinking_budget` **only when a grammar constraint (`response_format` / xgrammar) is active**. For normal open-ended coding-agent requests, `thinking_budget` is `None` unless explicitly configured per-model or passed in the request.
   - Combined with Joel Niklaus's Harness Leaderboard finding that low temperatures (`temperature=0.2`) trigger Qwen4 reasoning loops, our quality suite (`q4m-baseline-quality`) must test `oMLX` both **with default settings** and **with an explicit `thinking_budget`** at Qwen's recommended thinking sampling (`temperature=1.0, top_p=0.95`), and compare against `Splash`'s in-verifier `--thinking-token-budget` and `TensorFold`'s `--thinking-budget --loop-guard`.
2. **`TensorFold` rejects non-zero `presence_penalty` with HTTP 400:**
   - Verified in `external/TensorFold/zig/src/server/kept_probs.zig:33` and `penalty_request_test.zig:89-106`.
   - Our original non-thinking sweep command in [qwen4-m5-max-protocol.md](../benchmarks/qwen4-m5-max-protocol.md) passed `"presence_penalty": 1.5`, which will fail with HTTP 400 on TensorFold. The protocol now separates a **cross-engine parity sweep (`presence_penalty: 0` / omitted)** from optional Qwen-default instruct sampling sweeps on engines that support `presence_penalty`.
3. **One Unsloth GGUF download serves THREE Tier 1 engines (`llama.cpp`, `Splash 1.7.7`, AND `mlx-serve --mlx-gguf`):**
   - Verified in `external/mlx-serve/src/plugins/qwen4_exp/AGENTS.md`: `--mlx-gguf` loads Unsloth `qwen4exp` GGUFs onto `mlx-serve`'s M5 NAX MLX kernels and reads the 2nd shard (the entire PLE table) directly from the OS page cache.
   - Furthermore, the 2nd shard of Unsloth's 2-shard `Qwen4-35B-A3B-GGUF` packs is **byte-identical across all quants**, so adding `UD-Q4_K_XL` later only requires downloading shard 1 (~14–16 GB) and symlinking shard 2!
4. **`Splash 1.7.7` MLX checkpoint constraint (`tokenizer.json`):**
   - Verified in `external/splash/install/upstream.py:33,559-566`: Splash requires a `tokenizer.json` at the repo root (or `TOKENIZER_COMPAT`). `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` ships `encoding_qwen4.py` without a root `tokenizer.json`, so Splash should be benchmarked on **Unsloth `UD-Q6_K_XL` / `UD-Q4_K_M` GGUF** (which also avoids redundant downloads) or an MLX pack with `tokenizer.json`.
5. **`mlx-serve` warmup & measurement hygiene:**
   - Verified in `external/mlx-serve/AGENTS.md`: always warm up (`--warmup-full` or a real warm-up generation) before measuring so one-time Metal kernel compilation does not inflate TTFT; `mlx-serve` also exposes `--ple-gpu` and `MLX_SERVE_DIAG=step-trace` for profiling.
6. **`nanoattention` scope confirmed:**
   - Verified in `external/nanoattention/src/config.zig:296`: supports only **4-bit and 8-bit** MLX packs (`bits == 4 || bits == 8`, no 6-bit) and has no OpenAI HTTP server. Valuable as a Tier 2 raw Zig+Metal+DFlash2 decode-ceiling probe, not a Cycle 1 OpenAI server candidate.

## References

- [2026-12-06 Spock's Research Desk Qwen4 update](../sources/2026-12-06-spocks-research-desk-qwen4-update.md)
- [2026-12-06 web macOS runners cross-check](../sources/2026-12-06-web-macos-runners-landscape.md)
- [Benchmark Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Tok/s vs Quality Trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
- [Architecture Index](README.md) · [Overview](../overview.md)
