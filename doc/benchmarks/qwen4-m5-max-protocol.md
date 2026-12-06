# Qwen4-35B-A3B on M5 Max 128 GB — Benchmark & Quality Protocol

Defines the standardized measurement protocol for locating the Tok/s vs model quality Pareto frontier on this machine. Synthesized from [2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) and the [2026-12-06 macOS runners cross-check](../sources/2026-12-06-web-macos-runners-landscape.md), and executed via [`bench/openai-bench.py`](../../bench/openai-bench.py).

## Machine Baseline

Record these fields in every dated benchmark report (`doc/benchmarks/YYYY-MM-DD-<description>.md`):

- **Machine:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, ~614 GB/s)
- **OS:** macOS 27.2.1 (check `sw_vers` per run)
- **Power / thermals:** plugged in, lid open, macOS Energy Mode recorded, no competing GPU apps; log chip/GPU power and thermals via `macmon` (`brew install macmon`, no `sudo` needed) or `sudo powermetrics --samplers gpu_power,thermal -i 5000`
- **Software versions:** exact engine version / git commit, checkpoint Hugging Face repo + revision, MTP/drafter toggle, KV cache and prefill settings

## Candidate Matrix (Cycle 1 — Shortlisted Tier 1)

Ollama is explicitly excluded (flat concurrency scaling and lower single-user throughput than native Metal/MLX engines).

| Priority | Engine | Checkpoint / Quant | Speculative Decoding | Why Shortlisted |
|---:|---|---|---|---|
| 1 | **`oMLX` 0.8.5+** | `mlx-community/Qwen4-35B-A3B-oQ8e-mtp`, `-oQ6e-mtp`, `-oQ4e-mtp` | Lightning MTP on | Established M5 Max 128 GB baseline (147 tok/s decode, 5,620 tok/s prefill on `oQ8e` in `gitmlxbench`); tiered RAM+SSD KV cache |
| 2 | **`mlx-serve` v26.12.2+** | Same `oQ8e-mtp` / `oQ6e-mtp` / `oQ4e-mtp` (and optionally Unsloth GGUF via `--mlx-gguf`) | MTP on (`--ple-gpu`) | Dedicated M5 NAX kernels; beat `oMLX 0.8.5` on M5 Ultra 10k prefill (+12%), TTFT, warm cache turn (3.3x), and 8-user throughput (+31%) |
| 3 | **`Splash` 1.7.7+** | `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL` / `UD-Q4_K_M` (and MLX) | RadixArk DFlash2 | Automatic DFlash2 drafting (community M5 Max reports up to 232–326 tok/s) + v1.7.7 end-of-reply multi-turn agent cache |
| 4 | **`TensorFold` v1.3.10+** (and `main` if needed) | `TensorFold/Qwen4-35B-A3B-TFQ-4.60` (44.4 GB) / `TFQ-4.05` (42.2 GB) — or community `aakaashj/Qwen4-35B-A3B-TFQ-Ultra` (47.1 GB) | Plain (`--no-drafts` in 1.3.10; re-test drafts when enabled) | Native Metal TFQ (`TFP6` zero-LUT pure-ALU); Q8-tier fidelity at ~4.5–4.6 bpw, 100% RAM-resident on 128 GB; no public M5 Max tok/s numbers yet |
| 5 | **`llama.cpp` (b12969+, source build)** | `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL` / `UD-Q4_K_XL` (and `ggml-org` Q8_0) | `draft-mtp` (`n-max 2`) and `draft-dflash2` | Reproducible reference & agentic reliability anchor (scored 94 Aider / 91 hart vs oMLX 0 in `gitmlxbench`) |
| Control | **`oMLX` 0.8.5+** | `oQ6e-mtp` | MTP off | Measures net MTP gain on this hardware |

### Shared-Checkpoint Efficiency (CodeGraph-Verified)

- **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`):** serves **three** Tier 1 engines on identical weights — `llama.cpp`, `Splash 1.7.7` (with `RadixArk/Qwen4-35B-A3B-Dflash2`), AND `mlx-serve --mlx-gguf` (reads shard 2 PLE table in place from page cache; shard 2 is byte-identical across Unsloth quants and can be symlinked for `UD-Q4_K_XL`).
- **`mlx-community/Qwen4-35B-A3B-oQ6e-mtp`:** serves both `oMLX 0.8.5` and `mlx-serve 26.12.2` (not `Splash`, because `oQ6e-mtp` lacks a root `tokenizer.json` required by Splash's MLX loader). Recommended #1 download to establish the 6-bit MTP baseline first.
- **Full 4-bit & 6-bit checkpoint catalog (stock + abliterated/uncensored):** see [2026-12-06-hf-qwen4-mac-builds-catalog.md](../sources/2026-12-06-hf-qwen4-mac-builds-catalog.md) (incl. `unsloth/Qwen4-35B-A3B-MLX-4bit` for 4-way MLX + `nanoattention` testing).

### Tier 2 Watchlist & Explicit Exclusions (Not Shortlisted for Cycle 1)

- **`nanoattention` v0.3.71 (Zig + Metal + DFlash2):** Pure Metal megakernels (287–362 tok/s on M3 Ultra), but `supportedBits` is 4-bit / 8-bit MLX only (no 6-bit) and it exposes CLI/C API only (no OpenAI server). Optional raw decode-ceiling probe after Tier 1.
- **`Osaurus` 1.0.17 (`JANG_6M`):** 29 GiB RAM, 95.5% top-1 agreement, bundled DFlash2, but JANG format is locked to Osaurus/vMLX with no published speed benchmarks.
- **`Kapitsa` 0.2.43+:** Supports Qwen4 MLX 4-bit with separated `reasoning_content`; no Qwen4 M5 Max benchmark yet — optional follow-up after Tier 1.
- **`NukeTorch` 1.0.5:** Fast M5 Metal engine on Qwen3.6, no Qwen4 support yet as of 2026-12-06.
- **`mlx-lm`:** No Qwen4 release yet (draft PRs only, no MTP, slower decode).
- **Looped Qwen4 adapters (`Looped-Qwen4-35B-A3B`, `Loop4-HC v3.0`) — excluded:** `unsupported` in `spocks-research-desk` (40–55% decode slowdown at T=3; independent 3-seed reruns show gains inside run-to-run noise).

## Speed Sweep Commands

Use [`bench/openai-bench.py`](../../bench/openai-bench.py) (smoke-test with `--runs 1 --lengths 1024` first on each newly installed engine):

```bash
B=bench/openai-bench.py

# 1. Non-thinking cross-engine parity sweep (code prompt, 1k to 131k, plus prefix-cache reuse)
# Note: omit presence_penalty (or set 0) for cross-engine parity because TensorFold returns HTTP 400 on non-zero presence_penalty.
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 1024,8192,32768,131072 --max-tokens 256 --runs 3 --reuse \
  --extra '{"reasoning_effort":"off","temperature":0.7,"top_p":0.8,"top_k":20}'

# 2. Thinking-on agentic sweep (Qwen recommended thinking sampling)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 4096,32768 --max-tokens 1024 --runs 3 \
  --extra '{"reasoning_effort":"high","temperature":1.0,"top_p":0.95,"top_k":20}'

# 3. Concurrency sweep (aggregate throughput)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 4096 --concurrency 1,2,4,8

# 4. Prose prompt comparison (MTP / DFlash2 acceptance differs sharply between code and prose)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 1024,8192,32768 --max-tokens 256 --runs 3 \
  --filler-file <prose.txt> --task "Summarise the text above in 300 words." \
  --extra '{"reasoning_effort":"off","temperature":0.7,"top_p":0.8,"top_k":20,"presence_penalty":1.5}'
```

Also record per candidate:

- Cold model load time (first request after server start)
- Peak unified memory footprint and chip power / energy per token (`macmon`) at 1k and 131k
- Verification that `reasoning_effort` passes through properly (and whether thinking can be toggled on `TensorFold 1.3.10`)
- Multi-turn prefix-cache hit rate with `preserve_thinking` on vs stripped

## Quality Evaluation Plan

Speed alone is insufficient; pair top speed candidates (`oQ8e` / `oQ6e` / `oQ4e` on `oMLX` and `mlx-serve`, `TFQ-Ultra-4.50bpw` on `TensorFold`, `UD-Q6_K_XL` / `UD-Q4_K_XL` on `llama.cpp` and `Splash+DFlash2`, plus `reasoning_effort` `high` / `low` / `off` and INT8 activation prefill on/off) with:

1. **Greedy equivalence / sanity check:** confirm MTP and DFlash2 produce token-identical greedy output vs plain decoding on fixed prompts.
2. **Tool calling & structured output probe:** OpenAI function-calling schema compliance, valid JSON, non-empty argument extraction, and abstention when no tool applies.
3. **Coding-agent reasoning termination & temperature check:** explicitly test multi-turn coding-agent prompts at Qwen-recommended thinking sampling (`temperature=1.0, top_p=0.95` — **never** pin low temperature like `0.2`, which caused Mistral Vibe to drop to 48.3% via reasoning loops on the Qwen4 Harness Leaderboard). Compare `oMLX` default vs explicit `thinking_budget` (CodeGraph confirmed `oMLX` auto-sets `thinking_budget` only on grammar-constrained requests), `Splash --thinking-token-budget` (in-verifier cutoff), `TensorFold --thinking-budget --loop-guard --tool-think-close`, `mlx-serve`, and `llama.cpp`.
4. **Real coding task battery:** ~20 repeatable coding/debugging/refactoring prompts scored objectively (tests pass / exact fixes) alongside wall-clock time-to-solution (incorporating thinking token count).
5. **Long-context retrieval:** needle / cross-file reasoning checks at 32k and 128k context.

## Related

- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [2026-12-06 Spock's Research Desk Qwen4 update](../sources/2026-12-06-spocks-research-desk-qwen4-update.md)
- [Tok/s vs quality trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
- [2026-12-06 macOS runners cross-check](../sources/2026-12-06-web-macos-runners-landscape.md)
- [Primary day-0 baseline source](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Benchmarks index](README.md) · [Goals](../goals.md) · [Status](../status.md)
