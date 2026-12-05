# macOS / Apple Silicon Qwen4-35B-A3B Runners Landscape (2026-12-06 Web Cross-Check)

Captured on 2026-12-06 via primary-source checks (GitHub releases, PRs/issues, Hugging Face model cards, and published M5 Max benchmarks) to refresh the day-0 (2026-12-04) shortlist from [2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md).

## Key Changes Since 2026-12-04

1. **TensorFold now runs `Qwen4-35B-A3B` natively on Apple Silicon Metal (`v1.3.10`, released 2026-12-05).**
   - [TensorFold v1.3.10 release](https://github.com/ashhart/TensorFold/releases/tag/v1.3.10): ships macOS arm64 native Metal (`tensorfold-native`) and `mlx_tf` serving [`TensorFold/Qwen4-35B-A3B-TFQ-Ultra-4.50bpw`](https://huggingface.co/TensorFold/Qwen4-35B-A3B-TFQ-Ultra-4.50bpw) (pinned revision `76b5c11840f0abd833ff81c7cdd431837a848249`), with Qwen4 tokenizer & chat template bundled in `share/tensorfold/tokenizers/qwen4-ultra/`.
   - **Fidelity vs footprint ([HF model card](https://huggingface.co/TensorFold/Qwen4-35B-A3B-TFQ-Ultra-4.50bpw)):** `TFP6` zero-LUT pure-ALU native signed-int8 with Hessian-LDLQ-H + MCKP rate allocation (`4.50 bpw` routed, `6.0 bpw` shared, 100% untouched BF16/F32 non-MoE & PLE). Total footprint `62.69 GiB` (`24.54 GiB` GPU neural weights + `38.15 GiB` BF16 PLE) — fits 100% resident in 128 GB unified RAM. Vendor-reported quality: **Held-Out KL `0.023324` (`A8`), Top-1 Agreement `95.59%`, ΔPPL `+0.166%`** (plus `TFQ-Pro-4.00bpw` at KL `0.028033`, Top-1 `95.14%`).
   - **Active `main` developments post-`v1.3.10` ([CHANGELOG.md](https://raw.githubusercontent.com/ashhart/TensorFold/main/CHANGELOG.md), 296 commits since tag):** PR `#6394` adds single-Mac Metal serving (solo, `--parallel N`, multi-turn prompt cache) for `mlx-community/Qwen4-35B-A3B-8bit` on the Flash Next Metal engine; PR `#6484` batches PLE n-gram row staging per prefill window on Metal. Note: release `v1.3.10` example runs with `--no-drafts --no-thinking` and no public M5 Max tok/s numbers exist yet; also watch [issue #6537](https://github.com/ashhart/TensorFold/issues/6537) regarding `1.3.10` DFlash2/serial-loop regression on Qwen3.8-27B.

2. **`mlx-serve v26.12.2` ("Faster Qwen4", released 2026-12-05) emerged as a top M5 contender.**
   - [mlx-serve v26.12.2 release](https://github.com/ddalcu/mlx-serve/releases/tag/v26.12.2) & [PR #1463](https://github.com/ddalcu/mlx-serve/pull/1463): adds M5 **NAX kernels** for Qwen4-35B-A3B QSA prefill, HC epilogue, and draft checks; `--ple-gpu` option; Unsloth Qwen4 GGUF support via `--mlx-gguf`; sliding 8K draft window past 128K context.
   - **Back-to-back vs `oMLX 0.8.5` on `oQ4e-mtp` (M5 Ultra, MTP on, `--ple-gpu`, PR `#1463`):**
     - 10k prefill: **11,423 vs 10,224 tok/s** (`mlx-serve` +12%)
     - TTFT: **61 vs 103 ms**
     - Warm prefix-cache turn: **34 vs 112 ms** (3.3x faster)
     - Single-user decode: **255 vs 256 tok/s** (tied)
     - 8 concurrent users total: **397 vs 304 tok/s** (+31%; 4 users: `oMLX` led 300 vs 253)
   - Note ([issue #1512](https://github.com/ddalcu/mlx-serve/issues/1512)): on M4 Max (no NAX), `mlx-serve` still wins TTFT (-5% solo, -36% worst 8-user) but trails `oMLX` slightly on 24K prefill (-7%) and 8-user total (-13% to -17%). On M5 Max (which has NAX), `mlx-serve` should capture the M5 NAX gains.

3. **`Splash v1.7.7` (released 2026-12-05) sharpened multi-turn agent caching and DFlash2 decode.**
   - [Splash 1.7.7 release](https://github.com/incoai/splash/releases/tag/1.7.7): caches end-of-reply state for Qwen4-35B-A3B so follow-up tool turns reuse the full prefix (24/24 hits on M5 Pro, median follow-up TTFT 129 ms → 54 ms, total prefill 5,306 → 1,015 tokens); cuts GPU dispatches per decode step (-2.8% GPU time); adds Looped Qwen4 adapter support and community GGUFs (mradermacher, DevQuasar).
   - Automatic RadixArk DFlash2 drafting (`RadixArk/Qwen4-35B-A3B-Dflash2`). Community X reports claim up to [232 tok/s on 32-core M5 Max](https://x.com/inco_ai/status/2128743253319291340) (vendor) and [326 tok/s on MBP M5 Max](https://x.com/Michaelzsguo/status/2129020917783072827) (community, unverified independently).

4. **Independent same-harness M5 Max 128 GB benchmark: `oMLX` vs `llama.cpp` ([gitmlxbench/benchtest](https://github.com/gitmlxbench/benchtest/blob/main/COMPARISONS.md), 2026-12-05).**
   - Same Apple M5 Max 128 GB, High thinking, 18 cells (Tetris, HumanEval all 164, MMLU 40 across raw API, raw+, pi, opencode, Aider, hart):
     - **`oMLX 0.8.5` (`oQ8e-mtp`, MTP on):** **147 tok/s** median decode (+50%), **5,620 tok/s** prefill (3.4x), **0.68 s** TTFT (3.2x faster), **0.37 J/tok**, 71 Wh total.
     - **`llama.cpp` (source build `>= b12969`, `ggml-org` `Q8_0` + `draft-mtp` n=2):** **98 tok/s** median decode, **1,664 tok/s** prefill, **2.17 s** TTFT, **0.47 J/tok**, 97 Wh total.
   - **Critical agentic quality divergence:** Both engines matched on raw API / raw+ / `pi` HumanEval (94–96). However, through **`Aider` and `hart`**, `oMLX` scored **0** (burned the entire 65,536-token budget reasoning without emitting code), while **`llama.cpp` scored 94 on Aider and 91 on hart** (and 87 vs 74 mean MMLU across 6 harnesses; `opencode` scored 0 on HumanEval on both engines). Cause of the `oMLX` vs `llama.cpp` reasoning-runaway difference is currently unknown and must be tested directly.

5. **Why `Ollama` is dropped ([eppser/qwen4-mac-bench](https://github.com/eppser/qwen4-mac-bench), 2026-12-04, MacBook Pro M5 Max 64 GB):**
   - Ollama 0.40.21 measured **90 tok/s** single-user (similar to plain `llama.cpp` at 89 tok/s without MTP) and **92 tok/s at 4 parallel requests** (essentially zero concurrency scaling vs `llama.cpp`'s 204 tok/s), with hidden prompt-cache reuse complicating clean prefill measurement. Outclassed on speed, concurrency, and low-level tuning by `oMLX`, `mlx-serve`, `Splash`, `TensorFold`, and `llama.cpp`.
   - Useful tooling takeaway from `eppser/qwen4-mac-bench`: [`macmon`](https://github.com/vladkens/macmon) (`brew install macmon`) reads chip/GPU power and thermals on Apple Silicon without `sudo`.

6. **Other engines checked (not Tier 1 as of 2026-12-06):**
   - **[Kapitsa `v0.2.43`](https://github.com/nace-ai/kapitsa/releases) (2026-12-04):** Qwen4-35B-A3B MLX 4-bit support + separated `reasoning_content`; still no published Qwen4 M5 Max numbers. Keep on Tier 2 watchlist.
   - **[NukeTorch `1.0.5`](https://github.com/NukeTorch/nuketorch/releases) (2026-11-21):** No Qwen4 release yet.
   - **[mlx-lm `v0.32.2`](https://github.com/ml-explore/mlx-lm/releases) (2026-10-15):** Still no Qwen4 release; PR `#2141` runs at ~78 tok/s without MTP (`eppser/qwen4-mac-bench`).

## Related

- [Day-0 baseline from spocks-research-desk](2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Sources Index](README.md)
- [Benchmark protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Tok/s vs quality trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
