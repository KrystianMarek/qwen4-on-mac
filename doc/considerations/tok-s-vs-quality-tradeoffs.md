# Consideration: Tok/s vs Model Quality Trade-offs for Qwen4-35B-A3B on M5 Max 128 GB

## Context

`Qwen4-35B-A3B` (35B total / ~3.8B active parameters, ~20B n-gram embedding table, ~2B MTP head, 1M native context, Apache 2.0) fits comfortably inside the 128 GB unified memory of this MacBook Pro M5 Max (40-core GPU, 614 GB/s, macOS 27.2.1). Combining the [day-0 research](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) with our [2026-12-06 macOS runners cross-check](../sources/2026-12-06-web-macos-runners-landscape.md), five serious Apple Silicon runners now support Qwen4-35B-A3B natively: **`oMLX`**, **`mlx-serve`**, **`Splash`**, **`TensorFold`**, and **`llama.cpp`** (Ollama has been dropped due to lower speed and flat multi-request scaling).

Our core goal is to locate the **sweet spot between Tok/s and model quality** for real interactive and coding-agent workloads on this exact machine.

## Options

### 1. Engine + Quantization Candidates

- **`oMLX` 0.8.5+ with `oQ8e-mtp` (62.1 GB) / `oQ6e-mtp` (48.7 GB) / `oQ4e-mtp` (35.2 GB):**
  - Established M5 Max 128 GB speed leader: `gitmlxbench` measured `oQ8e-mtp` (High thinking) at **147 tok/s decode, 5,620 tok/s prefill, 0.68 s TTFT, 0.37 J/tok**.
  - **Major quality/behavior caveat:** in `gitmlxbench`, `oMLX` matched `llama.cpp` on raw API / `pi` HumanEval (94–96) but scored **0 on Aider and hart** because the model burned the full 65,536-token budget in reasoning without writing code. Needs local reproduction and root-cause isolation.
- **`mlx-serve` v26.12.2+ with `oQ8e-mtp` / `oQ6e-mtp` / `oQ4e-mtp` (or `--mlx-gguf`):**
  - Directly targets M5 silicon with **NAX kernels** for QSA prefill, HC epilogue, and draft checks (`--ple-gpu`, 8K sliding draft window past 128K).
  - Beat `oMLX 0.8.5` head-to-head on M5 Ultra (`PR #1463`) on 10k prefill (+12%), TTFT (61 vs 103 ms), warm prefix-cache turn (34 vs 112 ms), and 8-user throughput (+31%), while matching single-user decode.
- **`TensorFold` v1.3.10+ (native Metal) with `TensorFold/Qwen4-35B-A3B-TFQ-Ultra-4.50bpw`:**
  - Newly live on Apple Silicon Metal as of 2026-12-05 (`tensorfold-native` and `mlx_tf`); `main` (`#6394`, `#6484`) also adds `mlx-community/Qwen4-35B-A3B-8bit` serving and batched PLE prefill.
  - **Compelling quality-per-bit curve:** `TFQ-Ultra-4.50bpw` (`TFP6` zero-LUT pure-ALU native signed-int8, 4.50 bpw routed / 6.0 bpw shared / 100% BF16 non-MoE & PLE, `62.69 GiB` total = 100% RAM-resident on 128 GB) reports **Held-Out KL `0.023324` (`A8`), Top-1 `95.59%`, ΔPPL `+0.166%`** — matching 6–8 bit dynamic GGUFs at 4.50 bpw.
  - **Unknowns:** no published M5 Max tok/s yet, and release `1.3.10` documents `--no-drafts --no-thinking` (need to test thinking/draft availability and long-context speed).
- **`Splash` 1.7.7+ with Unsloth `UD-Q6_K_XL` / `UD-Q4_K_M` (or MLX) + RadixArk DFlash2:**
  - Automatic DFlash2 drafting (community MBP M5 Max reports up to 232–326 tok/s on coding tasks) plus v1.7.7 end-of-reply state caching for multi-turn agents (24/24 follow-up hits, TTFT 129 ms → 54 ms on M5 Pro).
  - Needs independent M5 Max benchmark and greedy token-equality verification.
- **`llama.cpp` (`b12969+`, source build) with Unsloth `UD-Q6_K_XL` / `UD-Q4_K_XL` or `ggml-org` `Q8_0` + `draft-mtp` / `draft-dflash2`:**
  - Best-documented GGUF quality curve (Unsloth self-reported KLD vs BF16: `0.0247` for `UD-Q6_K_XL`, `0.0375` for `UD-Q4_K_XL`, vs `0.3356` for uniform `mlx_lm.convert -q` 4-bit) and **much higher coding-agent reliability** in `gitmlxbench` (`Aider` 94, `hart` 91, MMLU 87 vs `oMLX` 74), at the cost of slower raw speed (98 tok/s decode, 1,664 tok/s prefill).
- **Uniform `mlx-community` 4-bit/6-bit/8-bit:** avoid 4-bit as a daily driver (high KLD degradation vs dynamic/mixed-precision quants).

### 2. Speculative Decoding

- **Built-in MTP head (`oMLX` Lightning MTP, `mlx-serve` MTP, `llama.cpp --spec-type draft-mtp --spec-draft-n-max 2`):** lossless under exact verification; adds ~1.3–1.7x decode speedup depending on prompt predictability (code > prose) and engine (note: `eppser/qwen4-mac-bench` observed `llama.cpp` MTP slightly hurting non-thinking short prose decode by ~10%, confirming prompt-dependent behavior).
- **RadixArk DFlash2 drafter (`RadixArk/Qwen4-35B-A3B-Dflash2`, ~395M):** auto-loaded by `Splash 1.7.7`, available in `llama.cpp` (`draft-dflash2`), and on `oMLX main`. Highest raw decode ceiling if greedy equivalence holds.

### 3. Wall-Clock Latency vs Reasoning Quality (`reasoning_effort`)

- `reasoning_effort`: `xhigh` / `high` (default) / `low` / `off` (no `medium` level in Qwen4's chat template yet).
- Turning thinking `off` or `low` is the single largest wall-clock latency lever, often dwarfing engine choice, but Qwen warns low reasoning can increase multi-turn agent retries. Conversely, `gitmlxbench` showed `high` thinking can run away to 65k tokens on certain agent harnesses (`oMLX` + Aider/hart; both engines + opencode).
- **Temperature & harness sensitivity (Dec 6 Harness Leaderboard + CodeGraph):** Across 20 coding harnesses (198 tasks), harness choice swung Qwen4-35B-A3B by 13.8 pp (Claude Code 62.1% vs Mistral Vibe 48.3%, where fixed `temperature=0.2` triggered reasoning loops). Meanwhile CodeGraph revealed that `oMLX` auto-enables `thinking_budget` only on grammar-constrained requests, whereas `Splash 1.7.7` enforces `--thinking-token-budget` inside its DFlash2 verifier and `TensorFold` provides `--thinking-budget` + `--loop-guard`.
- Keeping `preserve_thinking` on is essential for multi-turn prefix-cache reuse.
- **Looped Qwen4 adapters (`Looped-Qwen4-35B-A3B`, `Loop4-HC v3.0`)** trade 40–55% decode speed at T=3 for unverified gains inside run-to-run noise — excluded from Cycle 1.

### 4. Secondary Speed Knobs With Quality Risk

- **oMLX INT8 Activation Prefill:** community run reported ~6.7k tok/s prefill vs ~3.4–5.1k without; output drift unverified.
- **KV cache quantization & SSD n-gram offload:** unnecessary below ~200k context on 128 GB (16-bit KV grows only ~8 GB over 195k tokens; even 62 GB `oQ8e` and `TFQ-Ultra-4.50bpw` fit completely in RAM with generous headroom).

## Trade-offs

| Lever | Speed impact | Quality / fidelity impact | Evidence strength |
|---|---|---|---|
| `oMLX` vs `mlx-serve` (same `oQ` pack) | `mlx-serve v26.12.2` leads on M5 prefill (+12%), TTFT, warm cache (3.3x), and 8-user concurrency (+31%); tied solo decode | Same weights, but coding-agent behavior (`Aider`/`hart` runaway) untested on `mlx-serve` | High on M5 Ultra (`PR #1463`); needs M5 Max test |
| `TensorFold TFQ-Ultra-4.50bpw` vs `oQ6e`/`oQ8e` | Unmeasured on M5 Max (no drafts in `1.3.10` yet) | Vendor KL `0.0233` / Top-1 `95.59%` at 4.50 bpw (Q8-tier fidelity) | Strong vendor KLD; zero independent speed/agent runs |
| `Splash + DFlash2` vs MTP engines | Potential 1.5–2x decode ceiling on code (up to 232–326 tok/s claimed) + strong multi-turn reply cache (`1.7.7`) | Should preserve distribution under exact verification; must prove with greedy token equality | Vendor + community reports; needs M5 Max test |
| `oMLX` vs `llama.cpp` | `oMLX` +50% decode, 3.4x prefill, 0.37 vs 0.47 J/tok | `llama.cpp` vastly more reliable in coding agents (`Aider` 94 / `hart` 91 vs `oMLX` 0) | Same-harness M5 Max 128 GB (`gitmlxbench`, Dec 5) |
| `reasoning_effort` (`high` vs `low`/`off`) | Largest wall-clock latency lever | Trades reasoning depth vs runaway token-budget risk | Model card + `gitmlxbench` + `eppser` |

## Leaning

Benchmark all five shortlisted engines on this M5 Max 128 GB under [qwen4-m5-max-protocol.md](../benchmarks/qwen4-m5-max-protocol.md): **`oMLX`**, **`mlx-serve`**, **`Splash` (+ DFlash2)**, **`TensorFold` (`TFQ-Ultra-4.50bpw`)**, and **`llama.cpp`**. Pay special attention to whether `mlx-serve`, `Splash`, or `TensorFold` combine `oMLX`-class speed with `llama.cpp`-class coding-agent reliability, and only promote a default recommendation to an ADR after both Tok/s and quality runs complete locally.

## Open Questions

- Why did `Qwen4-35B-A3B` exhaust its 65,536-token reasoning budget on `oMLX` (`Aider`/`hart`) while terminating cleanly on `llama.cpp` — and do `mlx-serve`, `Splash`, and `TensorFold` terminate cleanly on the same agentic prompts?
- What actual prefill and decode Tok/s does `TensorFold v1.3.10` (`TFQ-Ultra-4.50bpw`) achieve on this 40-core M5 Max, and how soon do MTP/DFlash2 drafts and thinking mode land on its Metal path?
- Does `mlx-serve v26.12.2` reproduce its M5 Ultra NAX prefill/TTFT/cache lead over `oMLX 0.8.5` on our 40-core M5 Max?
- Does `Splash 1.7.7 + DFlash2` sustain >200 tok/s on real code and prose prompts while maintaining greedy token equality?
- How much real coding quality separates `oQ8e`, `oQ6e`, `oQ4e`, `TFQ-Ultra-4.50bpw`, and `UD-Q6_K_XL`?

## Related

- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [2026-12-06 Spock's Research Desk Qwen4 update](../sources/2026-12-06-spocks-research-desk-qwen4-update.md)
- [2026-12-06 macOS runners cross-check](../sources/2026-12-06-web-macos-runners-landscape.md)
- [Primary day-0 baseline source](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Benchmark protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Overview](../overview.md) · [Goals](../goals.md) · [Status](../status.md)
