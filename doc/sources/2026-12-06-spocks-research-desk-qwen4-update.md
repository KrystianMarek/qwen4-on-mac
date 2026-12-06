# Spock's Research Desk — Qwen4-on-Mac Update (2026-12-05 to 2026-12-06)

Captured read-only from `/Users/krystian/Development/spocks-research-desk` commits `5fc08c5d` (2026-12-06 00:09 CET) and `32e2b3df` (2026-12-06 12:09 CET), cross-checked against our existing `qwen4-on-mac` research and plans.

> Provenance: summarized from `spocks-research-desk/inbox/x-bookmarks/2026-12-05.md`, `inbox/x-bookmarks/2026-12-06.md`, `topics/self-hosting-llms-on-mac/README.md`, `topics/looped-transformers/README.md`, and `topics/harness-engineering/README.md`.

## 1. Splash 1.7.7 + DFlash2 vs oMLX 0.8.5 on M5 Pro 64 GB (`mostly true`)

- **Source:** [@RealVicHere](https://x.com/RealVicHere/status/2129419811830821145), [Splash 1.7.7 release](https://github.com/incoai/splash/releases/tag/1.7.7), [RadixArk DFlash2 card](https://huggingface.co/RadixArk/Qwen4-35B-A3B-Dflash2) (395M params, 754 MiB).
- **Finding:** On an M5 Pro 64 GB running a 6-bit MLX Qwen4-35B-A3B checkpoint, Splash 1.7.7 + RadixArk DFlash2 averaged **89.5 tok/s** (91.6 code, 98.4 Chinese prose; 4.7K prefill in 2.1 s; cached TTFT 43 ms) vs oMLX 0.8.5 at **43.2 tok/s** (MTP off) and **56.8 tok/s** (MTP depth 1) — a 1.58x gain over MTP-1 on the same machine.
- **Caveats noted by Spock:** single user, prompts/context/quant repo unspecified, and the oMLX baseline appears low (another M5 Pro 64 GB user reported ~80 tok/s with default oMLX 4-bit; unclear whether `oQ6e` or Lightning MTP was active). Still, this is the first same-machine M5-generation evidence that Splash + DFlash2 can outperform oMLX + MTP.
- **Operational note:** Splash MLX checkpoints require a root `tokenizer.json` (which `oQ4e-mtp` / `oQ6e-mtp` lack); GGUF checkpoints work directly.

## 2. `nanoattention` v0.3.7 / v0.3.71 — Zig + Metal + DFlash2 (`mostly true`)

- **Source:** [justrach/nanoattention](https://github.com/justrach/nanoattention) ([v0.3.7](https://github.com/justrach/nanoattention/releases/tag/v0.3.7), [v0.3.71](https://github.com/justrach/nanoattention/releases/tag/v0.3.71), MIT).
- **Finding:** Single-binary pure Zig + Metal engine running Qwen4-35B-A3B MLX 4-bit + RadixArk DFlash2 with image input (since v0.3.71) and bit-identical greedy parity between drafted and undrafted `nanoattention`.
- **Reported M3 Ultra (60-core, 256 GB) numbers:** peak **362.2 tok/s** (acceptance length 6.40), **286.8 tok/s** on a live coding turn, **210.5 tok/s** at 32K context, **90 tok/s** without drafter, ~2.3k tok/s prefill.
- **Caveats:** author's M3 Ultra numbers only (M3 Ultra has higher memory bandwidth than M5 Max); CLI (`nano run`/`nano chat`) and C API only (no OpenAI-compatible HTTP server); plain uniform MLX 4-bit (quality caveat vs dynamic quants).

## 3. `Osaurus` 1.0.17 + JANG / JANGHT Bundles (`mostly true`)

- **Source:** [osaurus-ai/osaurus](https://github.com/osaurus-ai/osaurus) (MIT), [OsaurusAI/Qwen4-35B-A3B-JANG_6M](https://huggingface.co/OsaurusAI/Qwen4-35B-A3B-JANG_6M), `JANG_4M`, `JANGHT3.0`, `JANGHT2.3`.
- **Finding:** Bundles Qwen4-35B-A3B with SSD-streamed n-gram table (11.9 GiB) and bundled 0.79 GB RadixArk DFlash2 + calibrated MTP proposal head. `JANG_6M` uses **29.0 GiB RAM** with publisher-reported **95.5% top-1 agreement** vs BF16.
- **Caveats:** JANG format is locked to the Osaurus / vMLX runtime; no published speed benchmarks yet; video input unverified.

## 4. Qwen4-35B-A3B Harness Leaderboard (`mostly true`)

- **Source:** [Joel Niklaus post](https://x.com/joelniklaus/status/2129027800955072976), [Harness Leaderboard](https://huggingface.co/spaces/harness-hub/harness-leaderboard), [harness settings doc](https://huggingface.co/spaces/joelniklaus/harness-leaderboard/blob/bc61d980c3f7e07a433a3c43b85eca04098c6742/docs/harness-settings.md).
- **Finding:** Across 20 coding harnesses on 198 Terminal-Bench 2.1 + DeepSWE tasks (FP8 on GPUs, 3 attempts per task), harness choice shifted Qwen4-35B-A3B by **13.8 pp**: **Claude Code #1 (62.1%)** and **OpenHands SDK #2 (62.0%)** vs **Mistral Vibe #20 (48.3%)**.
- **Critical sampling takeaway:** Mistral Vibe dropped to last place because its **fixed `temperature=0.2` induced Qwen4 reasoning loops**. Most top harnesses leave temperature unset (using model/server defaults); 16 of 20 harnesses are within statistical noise of the leader.
- **Rank correlation:** Qwen4's harness rank correlation with other models is only `0.05` (vs `0.29–0.59` among other models), confirming Qwen4 is unusually sensitive to harness prompting, tool formatting, and sampling defaults.

## 5. Looped Qwen4 Adapters (`unsupported`)

- **Adapters reviewed:** [sliderforthewin/Looped-Qwen4-35B-A3B](https://huggingface.co/sliderforthewin/Looped-Qwen4-35B-A3B) (Jason Titus, 22.8 MB, supported via `splash serve --loop-adapter`) and [0xBakeer/Loop4-HC-v3.0-Qwen4-35B-A3B](https://huggingface.co/0xBakeer/Loop4-HC-v3.0-Qwen4-35B-A3B) (34.8 MB).
- **Verdict:** **`unsupported` for both.** Titus's own `d=1` control (mathematically identical to stock) varied by 8.3 pp on LiveCodeBench, and [Bojie Li's independent 3-seed rerun](https://x.com/bojie_li/status/2129159539996148167) found **no gain** (LCB 61.1% stock vs 60.0% looped). Loop4-HC v3.0 scored *below* stock on 60-problem LCB v6 (61.7% / 63.3% vs 66.7%) and only +0.73 pp overall in a single run. Both incur a **40–55% decode speed penalty** at T=3. Excluded from Cycle 1.

## 6. Other Items Noted & Cross-Check Divergences

- **MubitLabs n-gram editing (`unsupported`):** `Mubit-Qwen4-35B-A3B-NGram-Memory-512` is 82% dense layer 36–39 weight deltas (BF16 Transformers only), not usable on Mac without conversion.
- **OBLITERATED MLX ports (`mixed`):** `alexcovo/Qwen4-35B-A3B-OBLITERATED-MLX-6bit` strips all 31 MTP tensors (0 MTP tensors vs 31 in stock) and requires a draft `mlx-lm` PR branch.
- **`TensorFold` status divergence:** `spocks-research-desk` (as of 2026-12-06) still carried its 2026-12-04 "TensorFold on Metal: not yet" note based on `v1.3.8`. Our [2026-12-06 web cross-check](2026-12-06-web-macos-runners-landscape.md) and [CodeGraph analysis](../architecture/qwen4-engine-codegraph-analysis.md) verified that **TensorFold `v1.3.10`** (released 2026-12-05) and `main` (`d7fcc8d4`) now ship a complete native Apple Silicon Metal `qwen4` engine (`TFQ-Ultra-4.50bpw`).
- **`TensorFold` `presence_penalty` gotcha:** `@Tech2Wild`'s Dec 5 Spark review noted HTTP 400 on non-zero `presence_penalty` — confirmed in TensorFold's Zig server source code.

## Related

- [2026-12-06 web macOS runners cross-check](2026-12-06-web-macos-runners-landscape.md)
- [Qwen4 Engine CodeGraph Analysis](../architecture/qwen4-engine-codegraph-analysis.md)
- [Benchmark Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Tok/s vs Quality Trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
