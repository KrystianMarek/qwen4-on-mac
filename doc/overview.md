# Overview

The synthesis front page of this wiki — the high-level idea, kept current as the
project evolves. Start here, then follow the links.

## What this is

**qwen4-on-mac** is an empirical engineering and benchmarking project focused on running the latest **Qwen4** open-weight models locally on Apple Silicon — specifically finding the **sweet spot between throughput (`tok/s`, TTFT, cache reuse, concurrency) and model quality** (quantization fidelity, reasoning effort, tool calling, and real coding performance).

**Target hardware:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, Metal 4), 128 GB unified memory (~614 GB/s), macOS 27.2.1.
**Primary language / runtime:** Python 3 (`uv`), Bash, Markdown (`doc/` LLM Wiki).
**Package manager:** `uv` (Python), Homebrew (`brew` for inference engines).
**Issue tracker:** `bd` with prefix `q4m`.

## Baseline Landscape (as of 2026-12-04 research import)

Early research imported from [`spocks-research-desk`](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) established the day-0 picture for **`Qwen4-35B-A3B`** (35B total / ~3.8B active MoE, ~20B n-gram embedding table, ~2B MTP head, 1M native context, native multimodal, Apache 2.0):

- **Why it fits this Mac:** Small active parameter set makes decode bandwidth-friendly; hybrid architecture (30 Gated DeltaNet + 10 Qwen Sparse Attention layers) keeps 16-bit KV cache growth tiny (~8 GB from 1k to 195k tokens); built-in MTP head enables low-friction speculative decoding; 128 GB unified memory holds 4-bit to 8-bit weights plus the full n-gram table in RAM with generous headroom.
- **Leading unverified baseline:** `oMLX 0.8.5+` with `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (quality-first default, ~119–149 tok/s community decode) or `oQ4e-mtp` (speed-first, ~130–193 tok/s), Lightning MTP on, SSD KV prefix cache on.
- **Runner-up / scriptable fallback:** `llama.cpp` (`b12969+`) with Unsloth dynamic GGUFs (`UD-Q6_K_XL` / `UD-Q4_K_XL`) and `--spec-type draft-mtp --spec-draft-n-max 2` (~118 tok/s decode per Unsloth; slower long-context prefill than MLX).
- **Other candidates to measure locally:** Ollama `0.40.21+` (`qwen4:35b-a3b-nvfp4`, MLX runner + MTP, 75–102 tok/s independent M5 Max run), Splash `1.7.6+` (with RadixArk DFlash2 drafter), and Kapitsa (`0.2.43+`).
- **Not ready yet:** TensorFold Metal (`1.3.8` lacks Qwen4-35B-A3B shapes; track `#6323` / `#6287`), `mlx-lm` (draft PR only), and `exo` clustering (unnecessary while models fit comfortably in 128 GB).
- **The main gap we are here to close:** There is no independent, same-harness M5 Max 128 GB comparison that pairs **Tok/s** (prefill, decode, cache reuse, concurrency, code vs prose) with **actual model quality** (`oQ6e` vs `oQ4e` vs `oQ8e` vs `UD-Q6_K_XL` vs `UD-Q4_K_XL`, `reasoning_effort` levels, and tool calling).

## The core idea

This project's `doc/` tree is maintained as a development-focused LLM Wiki — a
persistent, compounding, interlinked knowledge base that agents keep current.
See [AGENTS.md → Project as an LLM Wiki](../AGENTS.md#project-as-an-llm-wiki).

## Related

- [goals.md](goals.md) · [status.md](status.md) · [index.md](index.md) · [log.md](log.md)
- [considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md)
- [benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md)
- [sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [../README.md](../README.md) · [../AGENTS.md](../AGENTS.md)
