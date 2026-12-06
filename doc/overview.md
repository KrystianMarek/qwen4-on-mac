# Overview

The synthesis front page of this wiki — the high-level idea, kept current as the
project evolves. Start here, then follow the links.

## What this is

**qwen4-on-mac** is an empirical engineering and benchmarking project focused on running the latest **Qwen4** open-weight models locally on Apple Silicon — specifically finding the **sweet spot between throughput (`tok/s`, TTFT, cache reuse, concurrency) and model quality** (quantization fidelity, reasoning effort, tool calling, and real coding performance).

**Target hardware:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, Metal 4), 128 GB unified memory (~614 GB/s), macOS 27.2.1.
**Primary language / runtime:** Python 3 (`uv`), Bash, Markdown (`doc/` LLM Wiki).
**Package manager:** `uv` (Python), Homebrew (`brew` for inference engines).
**Issue tracker:** `bd` with prefix `q4m`.

## Current Default Setup (Cycle 1 Complete — 2026-12-06)

Per [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md), the empirical 6-bit Pareto winner on this M5 Max 128 GB is **`Splash 1.7.7 + RadixArk/Qwen4-35B-A3B-Dflash2`** on **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`)**: **246 → 236 tok/s** code decode from 1.7k to 130k context, **0.05–0.07 s** cached TTFT at 140k tokens, **12/12** tool calling, **6/6** coding-agent patch termination, **14/16** coding `pass@1` at `reasoning_effort="none"` (`2.29 s/solved`), and **4/4** retrieval at 36k & 140k tokens — with **`--thinking-token-budget 2048`** eliminating thinking truncations when `reasoning_effort="high"` is used. Retained secondary profiles: **`mlx-serve 26.12.2`** (fastest cold prefill past 14k, coolest at `90.3 °C`) and **`llama.cpp 2ed8d09`** (`8/8` exact greedy reference oracle, `20 W` median GPU). Validated up to **1,006,108 real tokens** (full `1024K` / `1,048,576` native window) at **140.1 tok/s** decode, **0.11–0.18 s** cached TTFT, **4/4** retrieval, and **0 B** SSD spill (`100.8 GB` peak RAM). Start here: **[Daily Driver Runbook](runbooks/daily-driver-splash-qwen4.md)** · [1M Context Test](benchmarks/2026-12-06-splash-1m-max-context.md) · [6-Bit Quality](benchmarks/2026-12-06-6bit-quality-eval.md) · [Phase 2 Speed](benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md) · [Phase 1 Speed](benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md).

## Runner Landscape (refreshed 2026-12-06)

Synthesized from the [2026-12-04 baseline](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md), the [2026-12-06 web cross-check](sources/2026-12-06-web-macos-runners-landscape.md), the [2026-12-06 Spock's Research Desk update](sources/2026-12-06-spocks-research-desk-qwen4-update.md), and our [CodeGraph engine analysis](architecture/qwen4-engine-codegraph-analysis.md) for **`Qwen4-35B-A3B`** (35B total / ~3.8B active MoE, ~20B n-gram embedding table, ~2B MTP head, 1M native context, native multimodal, Apache 2.0):

- **Why it fits this Mac:** Small active set makes decode bandwidth-friendly; hybrid architecture (30 Gated DeltaNet + 10 Qwen Sparse Attention layers) keeps 16-bit KV cache growth tiny (~8 GB from 1k to 195k tokens); built-in MTP head enables speculative decoding; 128 GB unified memory holds even 8-bit (`oQ8e-mtp`, 62 GB) or `TFQ-Ultra-4.50bpw` (62.7 GB) completely in RAM.
- **Shortlisted Tier 1 macOS runners (Ollama dropped):**
  1. **`oMLX` 0.8.5+** (`oQ8e-mtp` / `oQ6e-mtp` / `oQ4e-mtp`, Lightning MTP, tiered RAM+SSD KV cache) — measured 147 tok/s decode & 5,620 tok/s prefill on M5 Max 128 GB (`gitmlxbench`), but hit reasoning-budget runaway in some coding agents (`Aider`/`hart`).
  2. **`mlx-serve` v26.12.2+** (`oQ` packs + `--mlx-gguf`, M5 **NAX kernels**, `--ple-gpu`, MTP) — beat `oMLX 0.8.5` on M5 Ultra prefill (+12%), TTFT, warm cache turn (3.3x), and 8-user concurrency (+31%) while tying solo decode.
  3. **`Splash` 1.7.7+** (Unsloth GGUF / MLX + automatic **RadixArk DFlash2** drafter + end-of-reply multi-turn agent cache) — highest claimed M5 Max decode ceiling (232–326 tok/s, unverified independently).
  4. **`TensorFold` v1.3.10+** (native Apple Silicon Metal + `mlx_tf`) — shipped Dec 5 serving `TensorFold/Qwen4-35B-A3B-TFQ-Ultra-4.50bpw` (`62.69 GiB` total, vendor KL `0.0233` / Top-1 `95.59%`, Q8-tier fidelity at 4.50 bpw), with `main` (`#6394`) also adding 8-bit MLX affine serving. No public M5 Max tok/s numbers yet.
  5. **`llama.cpp` (`b12969+`, source build)** (Unsloth `UD-Q6_K_XL` / `UD-Q4_K_XL` / `Q8_0`, `draft-mtp` / `draft-dflash2`) — slower raw speed (~98 tok/s), but proved much higher coding-agent reliability (`Aider` 94 / `hart` 91) in `gitmlxbench`.
- **Tier 2 watchlist / excluded:** `nanoattention 0.3.71` (Zig + Metal + DFlash2, 4/8-bit only, CLI/C API only — raw decode-ceiling probe), `Osaurus 1.0.17` (JANG bundles, runtime lock-in), `Kapitsa 0.2.43+` (optional follow-up), `NukeTorch 1.0.5` (no Qwen4 yet), `mlx-lm` (draft PR only), `exo` (unnecessary on 128 GB), **Looped Qwen4 adapters** (`Looped-Qwen4-35B-A3B` / `Loop4-HC v3.0`, unsupported — 40–55% slowdown with gains inside noise), and **`Ollama` (dropped** — ~90 tok/s solo, flat ~92 tok/s at 4-way concurrency, outclassed by Tier 1).

## The core idea

This project's `doc/` tree is maintained as a development-focused LLM Wiki — a
persistent, compounding, interlinked knowledge base that agents keep current.
See [AGENTS.md → Project as an LLM Wiki](../AGENTS.md#project-as-an-llm-wiki).

## Related

- [goals.md](goals.md) · [status.md](status.md) · [index.md](index.md) · [log.md](log.md)
- [considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md)
- [benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md)
- [architecture/qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md)
- [sources/2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md)
- [sources/2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md)
- [sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [../README.md](../README.md) · [../AGENTS.md](../AGENTS.md)
