# Self-hosting LLMs on a Mac (Apple Silicon): the most performant setup, with Qwen4-35B-A3B on a MacBook Pro M5 Max 128 GB

- Slug: `self-hosting-llms-on-mac`
- Status: active
- Verdict: mostly true (the Qwen4 announcement holds; every speed number below is community, vendor or Unsloth self-reported, except one independent Ollama run and one same-harness M4 Max run; day 0 and moving fast). TensorFold on Metal: **not yet**.
- Last updated: 2026-12-04 (Europe/Warsaw)

## Claim

Bookmarked post ([@Alibaba_Qwen, 2026-12-04 02:06 UTC](https://x.com/Alibaba_Qwen/status/2128672205282435077)): "Qwen4-35B-A3B is open-weight under Apache 2.0": a native multimodal MoE (35B total, 3B activated), 1M-token native context, outperforms dense Qwen3.8-27B, matches Qwen3.8-Flash-Next at about a third of the size, runs on a single GPU when quantized.

Research questions (Krystian, 2026-12-04): which runners are optimised for macOS; what is the **most performant** way to self-serve a model on a MacBook Pro M5 Max 128 GB, with the latest Qwen as the worked example; and (follow-up t62u) dig deeper into self-serving Qwen4 and cross-check the TensorFold recipe for Mac and Metal compatibility. This document replaces the earlier `qwen-on-apple-silicon` topic.

## Verdict and answer first

**Release claim: `mostly true`.** Facts match the [model card](https://huggingface.co/Qwen/Qwen4-35B-A3B), `config.json` and the [HF launch blog](https://huggingface.co/blog/qwen4). The "matches Flash-Next" comparison is mixed (see [Worked example](#worked-example-qwen4-35b-a3b)); all benchmark scores are vendor-reported.

**Most performant setup on a 128 GB M5 Max (evidence-weighted): oMLX 0.8.5+ with `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (or `oQ4e-mtp` for maximum speed), Lightning MTP on, macOS 26.2 or later.** It is the only stack with several reproducible-looking Qwen4 runs on this chip: about 120-150 tok/s decode and 4-5k tok/s prefill with oQ6e at 1k-32k context, about 95 tok/s decode and 4.0-4.2k tok/s prefill at 128k-195k, and 1.8-2.8x aggregate throughput at 8 concurrent requests. A 128K prompt is read in about 31 s. Runner-up and the scriptable fallback is llama.cpp with `--spec-type draft-mtp` and an Unsloth dynamic GGUF (about 118 tok/s on this chip per Unsloth, about half the long-context prefill speed of MLX per a Qwen3.6 proxy test). The easiest route, Ollama 0.40.21 with the explicit `qwen4:35b-a3b-nvfp4` tag, now has an independent M5 Max 128 GB run (MLX runner, MTP on, 75-102 tok/s with thinking off), which is slower than the oMLX community rows but needs no setup. Splash 1.7.6 (with the RadixArk DFlash2 drafter) and Kapitsa make bigger claims, but I found no verifiable Qwen4 numbers for a 40-core M5 Max, so treat them as "benchmark it yourself" ([plan below](#benchmark-plan-on-your-machine)).

**TensorFold does not run Qwen4 on a Mac yet** (verdict: not yet; details in [TensorFold on Metal](#tensorfold-on-metal-and-the-spark-recipe)). The day-0 alias that routes `qwen4_moe` to its Flash Next engine is on `main` but not in the 1.3.8 release, and that Metal engine still hardcodes the 125B model's shapes, so none of the published MLX checkpoints load; the one Metal PR that serves Qwen4 on an M5 Max is a draft for a single third-party checkpoint with no speed number. The DGX Spark recipe (NVFP4 + DFlash2) is CUDA-only; only its drafter weights and method are portable.

**Quality note.** A plain uniform 4-bit conversion is not the same thing as a well-made 4-bit. Unsloth measured (self-reported) mean KL divergence against BF16 of 0.0375 for its UD-Q4_K_XL GGUF and 0.0432 for its dynamic MLX 4-bit, but 0.336 for a standard `mlx_lm.convert -q` 4-bit; their UD-Q4_K_XL scored 95.0% against 95.3% for BF16 on a four-benchmark mix. So pick oQ/Unsloth dynamic quants, not the plain `mlx-community/Qwen4-35B-A3B-4bit`; with 128 GB, 6-bit is cheap insurance but 4-bit is not a large quality sacrifice (no published evaluation of oQ yet).

| Use case | Pick | Why (evidence class) |
|---|---|---|
| Interactive chat, maximum speed | oMLX + `oQ4e-mtp` | 130-193 tok/s decode, 3.4-6.7k tok/s prefill (community, self-submitted, 40-core M5 Max) |
| Interactive chat / quality first (default) | oMLX + `oQ6e-mtp` | 119-149 tok/s at 1k-64k, 94 at 128k+; extra fidelity over 4-bit is small but measurable in KL terms for GGUF (UD-Q6_K_XL 0.0247 vs UD-Q4_K_XL 0.0375, Unsloth); 128 GB makes memory a non-issue (47-54 GB peak) |
| Coding agent, long context (100k+) | oMLX + `oQ6e-mtp`, SSD KV cache on, Affine8 KV off unless needed | MLX read a 131k prompt 2.2x faster than llama.cpp in the only independent long-context test I found (Qwen3.6, [GeekByte](https://geekbyte.com/post/m5-max-128k-prompt-mlx-llama-cpp-qwen3-6/)); oMLX adds a tiered hot/SSD prefix cache so agent turns do not re-prefill |
| 1M-token context | oMLX + `oQ4e-mtp` (or oQ6e with SSD n-gram offload), wired limit raised | my linear extrapolation: about 75-88 GB peak at 1M; nobody has run it ([see below](#the-hardware-maths)) |
| Batch / multi-user throughput | oMLX + `oQ6e-mtp`, `--max-concurrent-requests 8+` | 124.9 tok/s single, 353 tok/s aggregate at 8x (community); no vLLM on Metal |
| Scripting, reproducibility, no GUI | llama.cpp `llama-server` + Unsloth UD GGUF + MTP | Unsloth M5 Max 128 GB numbers: 91.2 plain, 118.5 with MTP; mainline builds, `llama-bench`, context checkpoints for hybrid layers |
| Zero-effort | Ollama 0.40.21, `ollama run qwen4:35b-a3b-nvfp4` | independent M5 Max 128 GB run: 75-102 tok/s, thinking off, MLX runner with MTP (YoMotherboard); default `qwen4` tag's runner unverified |
| Image input | oMLX, Splash, llama.cpp (mmproj) or mlx-vlm 0.8.3 | all four list Qwen4 vision; only Splash states a verified-format list |
| TensorFold | not yet | no released Metal path for Qwen4-35B-A3B ([details](#tensorfold-on-metal-and-the-spark-recipe)) |
| Models bigger than 128 GB | exo (RDMA over Thunderbolt 5) | Not needed for Qwen4. See [exo](../exo/README.md) |

## The hardware maths

All figures are my arithmetic from public specs unless cited; treat them as order-of-magnitude.

- **Which M5 Max you have.** Apple lists the 32-core-GPU M5 Max at 460 GB/s with 36 GB, and the 40-core-GPU M5 Max at 614 GB/s with 48, 64 or 128 GB ([Apple tech specs](https://support.apple.com/en-us/148301)). A 128 GB MacBook Pro is therefore the 40-core, 614 GB/s part. Community rows say "M5 Max (40c)". In the oMLX community table, 32-core 36 GB rows for oQ4e MTP read about 127 tok/s at 1k (versus 141-152 on 40-core, roughly 10-15% lower) and 78 / 85 tok/s at 32k / 128k (versus 157-181 / 99-108); the long-context gap is inflated by MTP acceptance varying between runs, but the direction matches the 25% bandwidth gap plus fewer cores for prefill. Do not mix the two when comparing.
- **Decode is bandwidth-bound.** Each token reads the active weights once: about 3.8B active parameters (HF blog) is about 2.3 GB at 4-bit-ish, 2.9 GB at 6-bit, 3.8 GB at 8-bit. Ceiling at 614 GB/s: about 265 / 215 / 160 tok/s. Plain (no MTP) engines reach 70-124 tok/s, i.e. 25-45% of the ceiling, because MoE routing, 40 layers of small kernels and the attention/DeltaNet state add overhead. MTP and draft models lift the effective rate above what a one-token-per-pass loop could do (see below).
- **Prefill is compute-bound.** About 2 x 3.8e9 = 7.6 GFLOP per token, so 4,000 tok/s is about 30 TFLOPS effective. This is where the M5 GPU Neural Accelerators matter: Apple measured 3.3-4.1x faster time-to-first-token but only 19-27% faster decode versus M4 on a base M5 ([Apple ML Research](https://machinelearning.apple.com/research/exploring-llms-mlx-m5)); MLX uses them automatically on macOS 26.2+. Apple did not benchmark the Max.
- **Memory budget.** The checkpoint stores about 56B parameters (35B main, about 20B n-gram embedding table, about 2B MTP head). Weights resident in memory, per the model cards (table in memory / table left on SSD): oQ4e-mtp 35.2 / 22.4 GB, oQ6e-mtp 48.7 / 30.8 GB, oQ8e-mtp 62.1 / 39.0 GB; GGUF (ggml-org) Q4_K_M 21.9 GB, Q6_K 29.2 GB, Q8_0 37.6 GB resident because llama.cpp leaves the table on disk by default. KV cache and buffers come on top. Peak at 195k context in the oMLX runs: 41.6 GB (oQ4e) and 54.2 GB (oQ6e); KV grows only about 8 GB from 1k to 195k, because only 10 of 40 layers hold a KV cache and the rest keep fixed-size DeltaNet state. BF16 is not an option on 128 GB: the mlx-lm PR author's BF16 run peaked at 134.8 GB (machine not stated).
- **Wired limit.** macOS caps GPU-wired memory at roughly 75-80% of RAM by default (about 96-102 GB on 128 GB; from a 64 GB machine write-up, not verified on 128 GB). Every sensible quant at up to about 200k context fits well inside it. Only a 1M-token context with oQ6e/oQ8e, or running two large models at once, would push towards it; then `sudo sysctl iogpu.wired_limit_mb=114688` (112 GB, leaves 16 GB for macOS; resets on reboot) is the lever.
- **1M context on 128 GB.** Linear extrapolation of the oMLX oQ6e peak-memory rows (46.6 GB at 1k to 54.2 GB at 195k, so about 39 KB per token): about +41 GB at 1M, i.e. roughly 88 GB peak for oQ6e, 75 GB for oQ4e, and about 18 GB less with SSD n-gram offload. It assumes a 16-bit KV cache and no extra scratch growth. Prefill speed was only measured to 195k (flat at 3.4-5.4k tok/s); if it held, reading 1M tokens once takes about 4 minutes, but that is an extrapolation, not a measurement. Splash's release notes report a decode rise from 59 to 74 tok/s and cached follow-up TTFT from 1.2 to 0.4 s at 489K context with KV spilled to SSD on an M5 Max (vendor, not reproduced). I found no independent 1M-token run on any Mac. Qwen suggests budgeting up to 262,144 tokens of reasoning and 131,072 of final answer inside the 1M window for agentic tasks.

## Worked example: Qwen4-35B-A3B

Verified against the model card, `config.json` and HF blog (4 Dec 2026):

| Fact | Value |
|---|---|
| Release | 3-4 Dec 2026 (X post 4 Dec 03:06 Warsaw; HF blog 4 Dec; trackers say 3 Dec, likely US time) |
| Licence | Apache 2.0 |
| Type | Native multimodal (text, image, video in; text out) MoE, `Qwen4MoeForConditionalGeneration` |
| Parameters | 35B main, "3B activated" (card) / about 3.8B (HF blog); plus about 20B per-layer n-gram embedding table and about 2B MTP head, about 56B stored |
| Experts | 256 routed, 8 routed + 1 shared active per token, expert dim 512 |
| Layers | 40 = 10 x (3 x Gated DeltaNet + MoE, 1 x Qwen Sparse Attention + MoE); 4-branch gated residual |
| Context | 1,048,576 tokens native |
| Thinking | `reasoning_effort`: xhigh / high (default) / low / off; `enable_thinking=false` equals off; `preserve_thinking` on by default |
| Checkpoints | BF16 (about 114 GB), FP8; GGUF (ggml-org, Unsloth), MLX (mlx-community uniform 3/4/6/8-bit, Unsloth 4-bit, oQ4e/oQ6e/oQ8e-mtp), Ollama tags incl. NVFP4, RadixArk NVFP4 (CUDA) |
| Sampling (thinking) | temp 1.0, top_p 0.95, top_k 20, min_p 0, presence_penalty 0, repetition_penalty 1.0 |
| Sampling (non-thinking) | temp 0.7, top_p 0.80, top_k 20, min_p 0, presence_penalty 1.5, repetition_penalty 1.0 |
| Output budget (agentic) | Qwen suggests up to 262,144 reasoning tokens and 131,072 final-answer tokens inside the 1M window |

The post's claims against numbers Unsloth copied from Qwen's table (the card shows it only as an image, so I did not read it directly):

- "Outperforms dense Qwen3.8-27B": mostly yes (DeepSWE 61.8 vs 42.2, Terminal Bench 4.1 21.2 vs 5.6, APEX Agents 59.0 vs 47.5), but GPQA is lower (86.9 vs 89.2).
- "Matches Qwen3.8-Flash-Next at about 1/3 the size": mixed. Ahead on DeepSWE (61.8 vs 58.7) and NL2Repo (51.7 vs 48.1); behind on FrontierCode-AA (16.1 vs 27.1), GPQA (86.9 vs 91.7), AA-Briefcase Elo (1486 vs 1567), Terminal Bench (21.2 vs 24.2).
- "About 1/3 the size" counts main parameters only; Flash-Next is 125B parameters with 6B active plus a 51B n-gram table (exo PR #2513), so by stored size (about 56B vs about 176B) the ratio is about 1/3, and by active parameters (about 3.8B vs 6B) about 1/1.6.
- All scores are vendor-reported; no independent replication yet.

Why this model suits a Mac: tiny active set (bandwidth-friendly decode), a hybrid architecture whose KV cache barely grows with context, and a built-in MTP head that makes speculative decoding nearly free to set up.

## Engine landscape (as of 2026-12-04 evening, day 0)

| Engine | Qwen4 | Formats | Spec-decoding | Server and tool calling | Notes |
|---|---|---|---|---|---|
| [oMLX](https://github.com/jundot/omlx) 0.8.5 (4 Dec) | yes, native, custom QSA / residual Metal kernels; image input; oQ builder | MLX oQ 3-8 bit | Lightning MTP; INT8 Activation Prefill and Prefill Accelerator work with it; Splash + DFlash2 as an external engine was merged ([#5928](https://github.com/jundot/omlx/pull/5928)) after the 0.8.5 release, so it needs `main` or the next release | OpenAI + Anthropic compatible; tiered KV; continuous batching | Needs Trust Remote Code (tokenizer ships as code) and MTP enabled per model; SSD N-gram Offload setting |
| llama.cpp (mainline, release b12969+) | yes (PR #33626; Ollama bumped to b12973) | GGUF: ggml-org Q4_K_M / Q6_K / Q8_0, Unsloth UD (22 quants) | `--spec-type draft-mtp` (MTP head is inside every GGUF); `draft-dflash2` exists | `llama-server`; vision via mmproj | n-gram table lazy-loaded from SSD by default; context checkpoints for the hybrid layers |
| Ollama 0.40.21 (4 Dec) | yes; tags `qwen4` / `35b-a3b` (36-37 GB, text + image), `q4_K_M`, `bf16`, `gguf-bf16`, `mlx-bf16`, `nvfp4` | GGUF, MLX bf16, NVFP4 | `nvfp4` tag: MTP drafting confirmed in an independent run's logs | Ollama / OpenAI API; `ollama launch claude` or `opencode` | `nvfp4` ran on the MLX runner; which runner the default tag uses is not stated |
| [Splash](https://github.com/incoai/splash) 1.7.6 (4 Dec) | yes, with vision and 1M context | GGUF (all 22 Unsloth quants, ggml-org) and MLX (mlx-community 3/4/6-bit, a third-party 8-bit) | RadixArk DFlash2 draft, picked automatically | OpenAI-compatible; SSD KV cache | vendor numbers only; MLX `-text` variants and Unsloth MLX are text-only; MLX checkpoints need a root `tokenizer.json` (oQ4e-mtp has none, so oMLX's Splash path stops there) |
| [Kapitsa](https://github.com/nace-ai/kapitsa) 0.2.43 | yes since 0.2.42 (4 Dec) | MLX 4-bit, KQuant packs | KFlash tree drafter | OpenAI + Anthropic; `--disk-cache` | vendor benchmarks on Qwen3.6, none yet for Qwen4 |
| mlx-vlm 0.8.3 (4 Dec) | yes, in the release (PRs #2897, #2901) | MLX | MTP / DFlash2 code exists for `qwen4_exp` since 0.8.2; not verified for this model | `mlx_vlm.generate`, server | image input; `ple_storage` (experimental) reads the n-gram table from disk |
| mlx-lm | not in a release; draft PR [#2140](https://github.com/ml-explore/mlx-lm/pull/2140) (text only, needs `--trust-remote-code --ignore-chat-template` and a hand-written prompt) and [#2141](https://github.com/ml-explore/mlx-lm/pull/2141) (image input) | MLX | no | `mlx_lm.server`; **failed an OpenAI tool-call probe** (Weschera, M4 Max) | slowest; PR author's own BF16 run: 46.3 tok/s decode, 134.8 GB peak |
| Unsloth Studio / Desktop | yes | GGUF, MLX 4-bit (text only, needs their `mlx_qwen4_moe` patch) | MTP depth 2 | yes | places the n-gram table automatically |
| LM Studio | not yet, as far as I can tell: its 3-4 Dec changelog lists llama.cpp 2.84.0, Splash 1.7.4 and oMLX 0.7.0 engine packs, while Qwen4 needs oMLX 0.8.5+ or Splash 1.7.6+; the llama.cpp pack's build number is not stated | | | | on Qwen3.6 its MLX engine measured 124.5 tok/s vs oMLX 145.8 (RigBase, M5 Max 36 GB) |
| [TensorFold](https://github.com/ashhart/TensorFold) 1.3.8 | no release; `main` has the day-0 alias, Metal serving is in open PRs ([details](#tensorfold-on-metal-and-the-spark-recipe)) | MLX affine, own TFQ/TFP formats | DFlash2 on other models | own server | not usable for Qwen4 on a Mac today |
| [exo](https://github.com/exo-explore/exo) | architecture implemented (`qwen4_exp`), no Qwen4-35B card yet | MLX | no | OpenAI / Ollama / Claude APIs | cluster tool, see [exo](../exo/README.md) |
| mistral.rs, vllm-mlx, NukeTorch | no Qwen4 support found (NukeTorch 1.0.5 lists Qwen3.6-35B and Qwen3.8-27B only) | | | | |

## Benchmarks

Provenance matters more than the numbers. Classes: **[U]** Unsloth lab runs on an M5 Max 128 GB (greedy, thinking off, a vendor-ish but documented source); **[C]** community, self-submitted to the oMLX table (not audited, thermals vary; the table also holds absurd rows such as an M4 Max at 6.6 tok/s); **[I]** an independent write-up with stated versions; **[V]** vendor-written. Nothing here is mine; I have not run any of it. Reproduce with the [script below](#benchmark-plan-on-your-machine).

### Qwen4-35B-A3B decode, single request, short context

| Engine and quant | Machine | Decode tok/s | Class |
|---|---|---:|---|
| oMLX 0.8.5, oQ4e-mtp, MTP on | M5 Max 40c 128 GB, 1k-32k | 130-193 (140.6 / 129.8 / 163.5 / 184.5 / 181.3 at 1k / 4k / 8k / 16k / 32k in one run) | C |
| oMLX 0.8.5, oQ6e-mtp, MTP on | M5 Max 40c 128 GB, 1k-32k | 119-149 (124.9 / 123.1 / 139.1 / 149.3 / 119.1) | C |
| oMLX 0.8.5, oQ4e-mtp, MTP on, Mac Studio M4 Max 128 GB | 131k ctx server, thinking on / off | 173.8 / 170.7; oQ6e-mtp 158.4 / 159.3 | I ([Weschera](https://github.com/Weschera/Qwen4-35B-A3B-Mac-and-DGX-Spark)) |
| llama.cpp, Q4_K_M + MTP Q4, M4 Max 128 GB | same harness | 102.9 / 105.9 | I (Weschera) |
| llama.cpp, Q4_K_M, no MTP, M4 Max 128 GB | same harness | 80.5 / 84.3 | I (Weschera) |
| llama.cpp mainline UD-Q4_K_XL, no MTP | M5 Max 128 GB | 91.2 | U |
| llama.cpp mainline UD-Q4_K_XL, MTP n=1 / n=3 | M5 Max 128 GB | 118.5 (code) 111.1 (prose) / 118.8 (code) 95.9 (prose); `--spec-draft-n-max 2` recommended (1.40x code) | U |
| mlx-lm PR #2140, oQ4e / oQ6e, no MTP | M4 Max 128 GB | 67.5 / 59.6 (tool probe FAIL) | I (Weschera) |
| mlx-lm MLX 4-bit | M5 Max 128 GB, 512 / 4,096 prompt | 75 / 69 (prefill 2,711 / 3,977) | U |
| Ollama 0.40.21, `qwen4:35b-a3b-nvfp4`, MLX runner with MTP drafting, thinking off | M5 Max 40c 128 GB, macOS 26.7.3 | median 102 over 35 production-style replies; 75 / 90 / 88 at about 2.3k / 13.3k / 37.1k prompt tokens (256-token cap) | I ([YoMotherboard](https://yomotherboard.com/qwen-4-35b-a3b-benchmark-on-an-m5-max-macbook-pro/), 4 Dec) |
| Splash 1.7.6, UD-Q4_K_M + RadixArk DFlash2, 1024K context, vision on | M4 Max 128 GB, macOS 26.7.3 | 226 (44 tokens out) / 128 (200 tokens out); TTFT 0.05 / 0.17 s; two requests only | C (oMLX [PR #5928](https://github.com/jundot/omlx/pull/5928) validation) |
| Splash 1.7.6, UD-Q4_K_M + DFlash2 | M5 Pro 64 GB (not Max) | up to 246 at 4K, prefill 2,706; served average 149 (coding) / 94 (chat) | V ([Splash release notes](https://github.com/incoai/splash/releases/tag/1.7.6)) |
| mlx-vlm, `mlx-community/...-8bit`, n-gram table read from disk | 64 GB Mac (chip not stated), greedy | 37.6 text / 34.9 image; peak 39.6 GB | V (model card smoke test) |
| Splash (DFlash2), vendor X post | "32-core M5 Max" per the post | "up to 232" | V |

Reading: on equal hardware, MTP on oMLX beats MTP on llama.cpp by about 1.7x in the same-harness M4 Max comparison (173.8 vs 102.9), and plain llama.cpp beats plain mlx-lm for this model. The M4 Max (546 GB/s) numbers are in the same range as M5 Max community numbers, which says decode here is not purely bandwidth-bound; M5's gain is mostly prefill.

### Context scaling (oMLX 0.8.5, M5 Max 40c 128 GB, MTP on, code prompt) [C]

| Context | oQ4e: prefill / decode / peak mem ([run](https://omlx.ai/benchmarks/performance/vunnm5zs), macOS 26.5.2, thermal "Heavy") | oQ6e: prefill / decode / peak mem ([run](https://omlx.ai/benchmarks/performance/e4bccc4z), macOS 27.0.1, thermal "Nominal") |
|---|---|---|
| 1k | 4,234 / 140.6 / 33.9 GB | 3,793 / 124.9 / 46.6 GB |
| 4k | 3,428 / 129.8 / 34.4 GB | 5,077 / 123.1 / 47.0 GB |
| 8k | 3,816 / 163.5 / 35.0 GB | 5,370 / 139.1 / 47.8 GB |
| 16k | 3,722 / 184.5 / 35.8 GB | 5,266 / 149.3 / 48.6 GB |
| 32k | 4,112 / 181.3 / 36.3 GB | 4,606 / 119.1 / 49.1 GB |
| 64k | 4,076 / 132.4 / 37.2 GB | 4,676 / 124.5 / 50.0 GB |
| 128k | 3,866 / 108.4 / 39.4 GB | 4,218 / 94.4 / 52.0 GB (TTFT 31.1 s) |
| 195k | 3,606 / 99.9 / 41.6 GB | 4,022 / 94.7 / 54.2 GB |

Prefill is flat at 3.4-5.4k tok/s from 1k to 195k, decode degrades gently (about -35% from 16k to 128k), and memory grows slowly. Decode wobble between rows (for example 129.8 at 4k vs 184.5 at 16k) is MTP acceptance varying with the prompt, not noise you can average away; a single "tok/s" is not meaningful for MTP, always quote the prompt type. Another submitted run with "INT8 Activation Prefill" on reports 6,726 tok/s prefill at 4k (609 ms TTFT) vs 3,428-5,077 without ([run](https://omlx.ai/benchmarks/performance/1huk8u67)); treat it as a setting worth testing, not as a result (it may change outputs slightly; no quality evidence).

### Batching (aggregate decode tok/s, oMLX) [C]

| Run | 1x | 2x | 4x | 8x |
|---|---:|---:|---:|---:|
| oQ6e-mtp ([e4bccc4z](https://omlx.ai/benchmarks/performance/e4bccc4z)) | 124.9 | 125.3 | 168.2 | 353.0 |
| oQ4e-mtp ([vunnm5zs](https://omlx.ai/benchmarks/performance/vunnm5zs)) | 140.6 | 196.2 | 263.6 | 249.6 |
| oQ4e-mtp + INT8 prefill ([1huk8u67](https://omlx.ai/benchmarks/performance/1huk8u67)) | 149.4 | 195.0 | 241.5 | n/a |

Scaling is inconsistent between runs (the oQ4e run peaks at 4x, the oQ6e run keeps scaling to 8x), so expect 1.6-2.8x at 4-8 concurrent requests and measure your own agent mix.

### Quantisation quality (Unsloth, self-reported, GGUF and MLX; not an oQ evaluation)

[Unsloth's guide](https://unsloth.ai/docs/models/qwen4) (4 Dec): mean KL divergence over 11 evaluation sets, top-1 agreement with BF16, and a thinking-on accuracy mix (GSM8K, MATH-500, CRUXEval-O, MMLU-Pro; 300 questions, 4 samples each). Accuracy differences below about 1 point are within the noise of that sample.

| Quant | Size | Mean KLD | Top-1 vs BF16 | Accuracy (BF16 = 95.3%) |
|---|---:|---:|---:|---:|
| UD-IQ1_S | | 0.3008 | 80.1% | 89.6% |
| UD-IQ2_XS | | 0.1616 | 85.4% | 93.8% |
| UD-Q3_K_XL | | 0.0569 | 91.4% | 94.0% |
| UD-IQ4_XS | 32.0 GB | 0.0532 | 91.8% | 95.2% |
| UD-Q4_K_XL | 35.6 GB | 0.0375 | 93.2% | 95.0% |
| UD-Q6_K_XL | | 0.0247 | 94.5% | 94.9% |
| UD-Q8_K_XL | | 0.0171 | 95.5% | 94.8% |
| Unsloth MLX 4-bit | 34.0 GB | 0.0432 | 92.8% | not reported |
| standard `mlx_lm.convert -q` 4-bit | 31.3 GB | 0.3356 | 79.4% | not reported |

Reading: a dynamic 4-bit is close to BF16 on these tests; a uniform 4-bit conversion is roughly as bad as Unsloth's 1-bit GGUF in KL terms. mlx-community's `-4bit/-6bit/-8bit` repos are uniform conversions (TensorFold issue #6323 describes the 4-bit as uniform `mlx-q4g64`), so they are probably in the second group; I did not test that. ggml-org's own table (no imatrix) gives KLD 0.125 for Q4_K_M and 0.048 for Q6_K on a different evaluation set, so it is not comparable with Unsloth's numbers. Tool calling (BFCL v3 AST) and 32K-128K needle retrieval showed no significant loss at UD-Q3_K_XL and above; vision (ChartQA, DocVQA, TextVQA) was within noise across 4-bit to 8-bit. The n-gram table matters at the margin: a Q8_0 table lowered mean KLD by about 6% at UD-Q4_K_XL, and dropping UD-Q8_K_XL's table to IQ4_NL raised it by 33%. The oQ4e/oQ6e/oQ8e checkpoints have no published equivalent evaluation.

### Long-context prefill, MLX vs llama.cpp (proxy: Qwen3.6-35B-A3B, same family and size class) [I]

[GeekByte, 20 Nov 2026](https://geekbyte.com/post/m5-max-128k-prompt-mlx-llama-cpp-qwen3-6/): Mac Studio M5 Max 128 GB, macOS 27.2.1, MLX 0.32.4, mlx-lm 0.32.2, llama.cpp b12403, 4-bit MLX vs Q4_K GGUF, defaults, mean of 5, 131,072-token code prompt: prefill **52.5 s vs 113.8 s** (2.2x), decode afterwards **85.1 vs 59.5 tok/s** (1.4x); full-attention Qwen3-Coder: 146.9 s vs 364.2 s. Qwen4 has not been tested this way; the Qwen4 llama.cpp long-context numbers I found are decode-only. Expect the same direction, flagged as an inference.

### Predecessor baselines and vendor multi-engine tables (Qwen3.6, not Qwen4)

- llama.cpp b11146, Q4_K_M, Qwen3.6-35B-A3B, M5 Max 48 GB, `llama-bench` tg128 / pp512: 124.3 / 3,343 tok/s ([llamaperf](https://llamaperf.com/gpu/m5-max-48gb), user-submitted [C]). Qwen4 plain llama.cpp is slower in decode (91 [U]), plausibly from the extra n-gram embedding and gated-residual work; I did not verify why.
- [NukeTorch N1.0.3 report](https://nuketorch.ai/reports/qwen36_35b_four_engines_M5.pdf) [V, vendor's own engine]: Qwen3.6-35B-A3B 4-bit, M5 Max 48 GB (macOS 26.7.2), single request: NukeTorch 483-597 tok/s, oMLX 0.8.0rc1 with Splash+DFlash2 368-505, mlx-lm 0.32.2 120-128, llama.cpp 12359 106-108. Shows how much draft-model speculative decoding can add on code prompts, and that plain mlx-lm and llama.cpp are in the same 100-130 class; it says nothing about Qwen4 (NukeTorch does not support it).
- [Kapitsa benchmarks](https://github.com/nace-ai/kapitsa/blob/main/docs/benchmarks.md) [V]: claims decode leads over Splash (1.25x on 35B-A3B at M5 Max 128 GB), mlx-serve, oMLX, Ollama, mlx-lm, llama.cpp and LM Studio on Qwen3.6-era models; Qwen4 support landed 4 Dec, no Qwen4 table yet.
- Ollama MLX runner on Qwen3.5-35B-A3B NVFP4, M5 Max: about 1,810 tok/s prefill and 112 tok/s decode ([Ollama blog](https://ollama.com/blog/mlx), search summary of the post, not re-read) [V].

### What I could not find

An independent, same-harness Qwen4 comparison on a 40-core M5 Max across oMLX, llama.cpp, Splash, Kapitsa, Ollama and LM Studio with prefill and decode at several context lengths. The closest are the Weschera M4 Max run (decode only), the YoMotherboard Ollama run (Ollama only, thinking off) and the oMLX community table (oMLX only). Also missing: any independent measurement of DFlash2 on a Mac for Qwen4, any quality evaluation of oQ, any run at 489K-1M context, and the speed cost of the SSD n-gram offload on M5 Max. Re-check in about a week.

## Techniques that matter

### Quantisation formats

- **MLX oQ (oMLX):** mixed-precision affine quants. Per the cards, `oQ4e`, `oQ6e` and `oQ8e` allocate bits by measured layer sensitivity, round each group with an importance matrix (1,024 x 512-token samples) plus a weighted least-squares refit, keep scales and the vision encoder in BF16, and quantise the n-gram table separately (at least 4-bit; 6-bit group 32 in oQ6e, 8-bit group 32 in oQ8e). Ready-made: `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` (35.2 GB), `-oQ6e-mtp` (48.7 GB), `-oQ8e-mtp` (62.1 GB; the repo name is `oQ8e-mtp`, not `oQ8-mtp`). They include the vision encoder and the MTP head and need Trust Remote Code.
- **Plain mlx-community conversions:** uniform `-3bit/-4bit/-6bit` (made with mlx-lm, [#2141](https://github.com/ml-explore/mlx-lm/pull/2141)), `-8bit` (made with mlx-vlm, 60 GB, group 64) and `-4bit-text`. Cheapest to load but, per Unsloth's measurement of standard conversions, noticeably less faithful (see the quality table). The 8-bit card says the MTP head is not included, while TensorFold issue #6323 says the repo ships `mtp.*`; I could not resolve that, so check `model.safetensors.index.json` before relying on MTP with it.
- **Unsloth MLX 4-bit:** 34.0 GB, text only, no MTP head, loads through Unsloth's `mlx_qwen4_moe` patch; 75 / 69 tok/s at 512 / 4,096-token prompts on an M5 Max 128 GB.
- **GGUF:** ggml-org Q4_K_M / Q6_K / Q8_0 (no imatrix; n-gram table at IQ4_NL) and Unsloth UD dynamic quants (21-22 sizes; IQ4_XS 32.0 GB, Q4_K_XL 35.6 GB). Prefer UD-Q4_K_XL or UD-Q6_K_XL for quality per byte; MTP head is included in every Unsloth quant.
- **Bigger n-gram table on 128 GB:** Unsloth publishes the table at BF16, Q8_0, Q5_1 and IQ4_NL (`--ple` swaps it in llama.cpp); Q8_0 is indistinguishable from BF16 in their KLD test and 21.8 GB, which a 128 GB Mac can hold.
- **NVFP4 / MLX bf16:** Ollama tags `qwen4:35b-a3b-nvfp4` (36 GB) and `qwen4:35b-a3b-mlx-bf16` (114 GB). The nvfp4 tag runs on Ollama's MLX runner (independent run above). RadixArk's `Qwen4-35B-A3B-NVFP4` is the ModelOpt checkpoint the Spark recipes use and is a different, CUDA-oriented artefact.
- **Rule of thumb:** with 128 GB, oQ6e (or UD-Q6_K_XL) by default and oQ4e (or UD-Q4_K_XL) when you want the speed; avoid uniform conversions.

### MTP and speculative decoding

- Qwen4 ships a 1-layer MTP head (about 2B). oMLX "Lightning MTP" and llama.cpp `--spec-type draft-mtp` use it. Unsloth (M5 Max 128 GB, greedy, thinking off): 1.30x on code and 1.22x on prose at one draft token, code 1.40x and prose 1.21x at two; depth 3 and 4 were slower than 2. Acceptance rate about 0.89 at one draft, 0.68 at two, 0.48-0.51 at three, so `--spec-draft-n-max 2` is the recommended default. The oMLX-versus-llama.cpp gap above suggests oMLX's implementation gains more.
- **DFlash2 (RadixArk drafter, `RadixArk/Qwen4-35B-A3B-Dflash2`, 5 layers, about 395M parameters, 0.75 GiB):** Splash 1.7.6 loads it automatically for GGUF and MLX; llama.cpp has `draft-dflash2`; oMLX gets it through Splash as an external engine from `main` (not in 0.8.5); Ollama's MLX runner has supported DFlash2 draft models since 0.40.12 but I found no Qwen4 evidence. The only drafter measurement for this model is the DGX Spark recipe (CUDA): 86-95 tok/s greedy code with DFlash2 vs 72 with the MTP head vs 33 plain, and 68-73 on prose vs 64 vs 33. That is a 273 GB/s box; no independent Mac number exists. Treat DFlash2 on the M5 Max as "try after measuring MTP".
- MTP and drafters change speed, not the output distribution (when verification is exact); quantisation changes quality. Do not conflate them in comparisons.
- With several concurrent users the benefit of speculation shrinks because the GPU is already busy; measure at your concurrency.

### The n-gram embedding table (SSD offload)

The roughly 20B-parameter table is only read by token-ID gather (16 rows per token per Qwen's/HF's description), so it can stay on disk. Behaviour by engine:

- **llama.cpp:** default `--lazy-mode auto` leaves it on disk (ggml-org card); Unsloth's explicit form is `--load-mode mmap --lazy-mode on -ot per_layer_token_embd=CPU`. Unsloth says its own app moves the table into RAM when there is room, "a little faster".
- **oMLX:** per-model setting SSD N-gram Offload (`qwen4_ple_ssd_offload`); resident weights fall by 17.9-23.0 GB (oQ6e 48.7 to 30.8 GB, oQ8e 62.1 to 39.0 GB).
- **mlx-vlm:** experimental `ple_storage` mmap path (peak 39.6 GB for the 60 GB 8-bit checkpoint in the card's smoke test).
- **Splash:** streams about 11 GB from SSD; oMLX's memory sizing does not subtract it, so it over-estimates on small Macs.
- On 128 GB there is no need to offload: leave it on and keep the table in RAM, and use the offload only for 1M-token contexts or for running several models. I found no measured speed cost of the offload on an M5 Max.
- **Naming.** Qwen calls it "n-gram embedding" (layer 2, 10M bigram/trigram rows). Unsloth and the community call it the "Engram", after DeepSeek's [Engram paper](https://arxiv.org/abs/2601.07372), which introduced hashed n-gram lookup as conditional memory and noted that its deterministic addressing allows prefetching from host memory. The two names refer to the same table.

### Small Macs (16-24 GB)

The table offload is what makes Qwen4 viable below 32 GB. Unsloth's guide lists 12-16 GB of memory for 2-bit, 17-19 GB for 3-bit, and `UD-IQ4_XS` as the start point on 24 GB. The only measured 16 GB run I found is [AtomicChat's](https://huggingface.co/AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF): Linux, CPU only, a 16 GB cgroup without swap, non-table weights locked in RAM, a 4K context and three short prompts. It peaked at 12.8-13.9 GB for 23-24 GB IQ2 files. There is no Mac run and no speed figure. 2-bit costs a lot of fidelity: AtomicChat's IQ2_XS keeps 79.6% top-1 agreement with BF16 (mean KLD 0.33), against 90.5% for its Q4_K_M. On a 16 GB Mac, expect short context and noticeably worse answers; 24 GB with a 4-bit dynamic quant is the realistic floor. Uncensored (abliterated) builds and the X claim around them: [model-steering-abliteration](../model-steering-abliteration/README.md) and the [2026-12-04 digest](../../inbox/x-bookmarks/2026-12-04.md).

### KV cache quantisation

Qwen4's KV cache is small (10 attention layers, sparse), so KV quantisation buys little: about 8 GB growth over 195k tokens at 16-bit. oMLX offers TurboQuant 4-bit and Affine4 / Affine8 KV (`turboquant_kv_enabled`, off in all runs above); Splash defaults to INT8 KV; llama.cpp has `-ctk` / `-ctv` (not verified for Qwen4's DeltaNet state). On 128 GB leave it off; it matters at 1M tokens (about +41 GB by my extrapolation) or for many parallel sessions.

### Long context and prompt caching

- Hybrid models need cached recurrent (DeltaNet) state in addition to KV blocks. oMLX persists both in a hot RAM tier plus an SSD tier (`--paged-ssd-cache-dir`, `--hot-cache-max-size`), including "GDN sidecars"; Splash and Kapitsa (`--disk-cache`) have SSD caches too. This is what makes coding agents usable: a 100k-token system prompt plus repo context is prefilled once (about 25 s at 4k tok/s) and then reused.
- **llama.cpp:** `--cache-reuse` (KV shifting) does nothing for recurrent layers (Georgi Gerganov in [issue #18497](https://github.com/ggml-org/llama.cpp/issues/18497), on Qwen3-Next). What works is context checkpoints: `-ctxcp/--ctx-checkpoints N` (default 32 per slot; alias `--swa-checkpoints`) and `-cms/--checkpoint-min-step N` (default 8192 tokens) ([server README](https://github.com/ggml-org/llama.cpp/blob/HEAD/tools/server/README.md)); [PR #16382](https://github.com/ggml-org/llama.cpp/pull/16382) generalised them to hybrid models, and [PR #20428](https://github.com/ggml-org/llama.cpp/pull/20428) fixed multi-turn reuse on Qwen3.5-35B-A3B on macOS. A third-party write-up of the server code ([7minai](https://7minai.com/llama-server-context-checkpoints-hybrid-swa-models/)) says checkpoints are taken at user-message boundaries and near the end of the prompt, and suggests `--ctx-checkpoints 64 --checkpoint-min-step 2048` for agents. Nobody I found has measured this on Qwen4, or with MTP drafting on at the same time, so verify with the server log (a "forcing full prompt re-processing" line means a miss). Use one slot (`-np 1`) so the checkpoints are not split across slots.
- **Preserved thinking:** Qwen4 defaults to `preserve_thinking` on, i.e. earlier reasoning stays in the history. A client that strips reasoning from past turns changes the prefix every turn and defeats every prefix cache above (my inference; test with `--reuse` in the benchmark script).
- Splash release notes claim 59-74 tok/s decode at 489K context with KV spilled to SSD on an M5 Max [V]; see the 1M-token estimate in the hardware section.

### Vision and video

Qwen4-35B-A3B is natively multimodal. oMLX 0.8.5 supports image input with it; Splash 1.7.6 lists vision as verified for the GGUF quants and for mlx-community 3/4/6-bit and a third-party 8-bit (not the `-text` variants or Unsloth's MLX 4-bit); llama.cpp needs the `mmproj` file (ggml-org ships a Q8_0 one, Unsloth BF16/F16/F32; `-hf` fetches it); mlx-vlm 0.8.3 runs images at about 35 tok/s in its card's smoke test (64 GB Mac, 8-bit, not tuned). Unsloth's vision test (ChartQA, DocVQA, TextVQA, A100, greedy) found Q4 to Q8 quants within noise of each other (0.87-0.89). Video: Qwen's card says frame sampling with `fps` is supported only in vLLM, so treat video input on a Mac as unsupported until an engine documents it.

### OpenAI-compatible serving and tool calling

- oMLX: OpenAI and Anthropic-compatible endpoints, streaming usage stats, MCP, JSON-schema validation. Its README lists the auto-detected tool formats; Qwen4 is not in that list, but the Weschera probe passed tool calling on oMLX 0.8.5 for both oQ4e-mtp and oQ6e-mtp. mlx-lm PR #2140 failed the same probe.
- llama.cpp: `llama-server` passed the same probe in Weschera's run (flags not stated); vision through the mmproj file.
- Ollama: `ollama launch claude --model qwen4` or `opencode`; Ollama's guides ask for 64k tokens of context or more for coding agents, so set `OLLAMA_CONTEXT_LENGTH` explicitly.
- Coding-agent integrations in oMLX: OpenCode, Codex, Mistral Vibe (`omlx launch vibe`) and others, plus Claude Code support that reports the model's real context window so the agent auto-compacts correctly (oMLX README).

### Thermals and power

- The oQ4e run that logged thermal state "Heavy" (macOS 26.5.2) shows 3.4-4.2k tok/s prefill, while the oQ6e run logged "Nominal" (macOS 27.0.1) shows 3.8-5.4k; the quants and macOS versions differ, so this is suggestive, not proof, and community rows do not control for it. Sustained generation on a MacBook Pro will throttle sooner than a Mac Studio (my expectation, not measured here).
- Settings to try: plugged in, lid open, macOS Energy Mode "High Power" if System Settings offers it for your model (Kapitsa and GeekByte both treat the power mode as a measurement variable; I found no independent Qwen4 number for it), a stand for airflow. oMLX documents a GPU power limit for the opposite case, capping heat and fan noise; not measured.
- Do not mix runs from different power modes.

### macOS version

- MLX Neural Accelerator prefill: macOS 26.2 or later. The Qwen4 runs used macOS 26.5.2, 26.7.3, 27.0.1 and 27.2.1; oMLX needs 0.8.5+, Splash needs a recent macOS 26 (its docs say 26.4+ for some paths; not re-verified).
- RDMA over Thunderbolt 5 (exo, MLX JACCL): macOS 26.2+.

## TensorFold on Metal and the Spark recipe

Question (Krystian, t62u): is the TensorFold recipe for Qwen4-35B-A3B compatible with a Mac and Metal? Checked 4 Dec 2026 (evening, Europe/Warsaw) against the [TensorFold repo](https://github.com/ashhart/TensorFold) (release 1.3.8 of 2 Dec, `CHANGELOG.md`, `docs/supported-models.md`, `docs/recipes/README.md`), its pull requests and issues, the Hugging Face checkpoint cards and the [recipe repo](https://github.com/drowzeys/keys-TF-Qwen4-35B-NVFP4-DFlash2-DGX-Spark). I did not install or run anything.

**Verdict: not yet.** There is no released or merged TensorFold build that serves Qwen4-35B-A3B on a Mac. "Partly" applies only to unmerged work.

### Evidence

- **Release state.** The latest release I could read is 1.3.8 (2 Dec); GitHub release pages can lag, so "latest" is unconfirmed. Its changelog has no Qwen4-35B-A3B entry. The `Unreleased` section lists the day-0 change [#6263](https://github.com/ashhart/TensorFold/pull/6263), which serves checkpoints with transformers' `qwen4_moe` model type "as Flash Next, which they are under a new name", and [#6262](https://github.com/ashhart/TensorFold/pull/6262) for Qwen4 dense. So the alias is on `main`, not in 1.3.8. `docs/supported-models.md` lists "Qwen4 dense" as native preparation with device qualification pending.
- **The alias does not make it work on Metal.** In [issue #6323](https://github.com/ashhart/TensorFold/issues/6323) a contributor documents that the Metal Flash Next runtime, memory planner and kernels hardcode the 125B model's dimensions (48 layers, hidden 2,560, 512 experts, top-10, 24 attention and 48 value heads, hyper-connection rank 320). Qwen4-35B-A3B is 40 layers, hidden 2,048, 256 experts, top-8, 16 and 32 heads, rank 256, 1,048,576 context. So routing `qwen4_moe` there today fails at load; the PR [#6287](https://github.com/ashhart/TensorFold/pull/6287) description says the pristine merge base exited with `MissingAffineConfig` before generating a token. The maintainer bot (Synthena) replied on 4 Dec that Slice 1 (a second explicit shape set in the Flash Next Metal family, keeping the 125B kernels bit-identical) may proceed, starting with `mlx-community/Qwen4-35B-A3B-8bit` at a pinned revision, plain text only; MLX 4-bit layout and built-in MTP drafting follow later. That slice explicitly does not activate 35B serving; the kernel slice comes after it.
- **The one Metal path that exists is a draft for one third-party checkpoint.** [#6287](https://github.com/ashhart/TensorFold/pull/6287) (open, labels `kind:perf` and `synthena:needs-changes`) adds native text generation on an M5 Max for `aakaashj/Qwen4-35B-A3B-TFQ-Ultra` (BF16 backbone, TFQ5 experts, FP8 n-gram tables). Its receipts: 438/438 host tests, kernel-contract gates passing with planted controls detected, 12 greedy and seeded cases matching their controls at a configured 1,048,576 context, and the eager-Transformers next token matching on 7 of 8 prompts (one mismatch: 48017 vs 198). It reports no tokens per second, and its CI is blocked because the required perf comparison has no supported baseline. It is a separate owner from the MLX-affine work in #6323, and its companion CUDA PR #6286 is also open.
- **The official `TensorFold/Qwen4-35B-A3B-TFQ-{Pro,Ultra,Micro}` checkpoints** use `.tffp6` (TFP6); [#6308](https://github.com/ashhart/TensorFold/issues/6308) reports no build can read them yet. Metal serving of the published MLX affine checkpoints (`mlx-community` 4/8-bit, oQ4e/oQ6e-mtp) is not implemented anywhere.
- **Other backends are ahead of Metal:** CUDA shape set ([#6281](https://github.com/ashhart/TensorFold/issues/6281), open) and HIP gfx1151 with `mlx-q4g64` ([#6299](https://github.com/ashhart/TensorFold/issues/6299), PRs #6303 and #6307).

### What the Spark recipe is made of, and what ports

The recipe ([drowzeys/keys-TF-Qwen4-35B-NVFP4-DFlash2-DGX-Spark](https://github.com/drowzeys/keys-TF-Qwen4-35B-NVFP4-DFlash2-DGX-Spark)) states that upstream TensorFold at commit `c05d9ff3` does not load the checkpoint: its Flash Next CUDA engine is built for one shape, so the repo carries four patches that add the 35B shape as a build option (`-Dflashnext-shape=a3b`) and wire the DFlash2 drafter into that engine, plus a prebuilt aarch64 binary. Measured (single Spark, CUDA 13.0, 65,536-token context, prompt cache off, self-reported): plain 33, MTP head 55-76, DFlash2 64-106 tok/s; prefill 4.1-4.5k tok/s; drafted output token-identical to plain on seven greedy prompts; 94.0% top-1 agreement with an MLX 6-bit reference run of mlx-lm.

| Part | Mac / Metal? |
|---|---|
| NVFP4 (ModelOpt) checkpoint `RadixArk/Qwen4-35B-A3B-NVFP4` | CUDA-oriented format; no MLX or Metal loader for it. Ollama's `nvfp4` tag is a different, MLX-runner artefact |
| sm_121 / CUDA kernels, the four patches, the `-Dflashnext-shape=a3b` build flag, the prebuilt binary | CUDA-only. The patches cannot be applied to Metal; a Metal port would be new work by TensorFold's maintainers (it is what #6323 slice 2 proposes) |
| DFlash2 drafter `RadixArk/Qwen4-35B-A3B-Dflash2` (weights and algorithm) | Portable: Splash 1.7.6 uses it on Apple Silicon today, llama.cpp has `draft-dflash2`, TensorFold has DFlash2 on Metal for Qwen3.8-27B |
| Model geometry (2,048 wide, 40 layers, 256 experts, top-8), the validation method (greedy equality with and without drafts; top-1 against an mlx-lm reference) | Portable knowledge; reusable for checking any Mac engine |
| Checkpoint format Metal will need | MLX affine (`mlx-q4g64`, `q8g64`, mixed 4/6/8-bit with group 32/64/128 as in oQ4e/oQ6e), which the Flash Next Metal family already admits as widths; or TFQ5. Not NVFP4, not FP8 |

### What to do instead, and when to look again

Run Qwen4 on oMLX, llama.cpp, Ollama or Splash now. Watch [#6323](https://github.com/ashhart/TensorFold/issues/6323) (slice 1 then 2), [#6287](https://github.com/ashhart/TensorFold/pull/6287) and the 1.3.9 or later release notes; TensorFold is worth benchmarking on the M5 Max once a release lists Qwen4-35B-A3B on Metal with an MLX affine checkpoint. The DGX Spark side of the recipe is covered in [spark-serving-landscape](../spark-serving-landscape/README.md).

## Recommended configuration for the M5 Max 128 GB

1. **System.** macOS 26.2 or later (the Qwen4 community runs used 26.5-27.2), plugged in, lid open, Energy Mode "High Power" if offered. Leave the wired limit at its default unless you run a 1M-token context with oQ6e/oQ8e (then `sudo sysctl iogpu.wired_limit_mb=114688`, resets on reboot).
2. **Engine and weights.** oMLX 0.8.5 with `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (default) or `-oQ4e-mtp` (speed). Do not use the plain `-4bit` / `-8bit` conversions unless you need a specific engine.
3. **Per-model switches in oMLX.** Trust Remote Code on, MTP on, SSD KV cache on, SSD N-gram Offload off (128 GB), TurboQuant/Affine KV off, INT8 Activation Prefill only after you have compared outputs.
4. **Sampling (Qwen's recommendations).** Thinking: `temperature=1.0, top_p=0.95, top_k=20, min_p=0.0, presence_penalty=0.0, repetition_penalty=1.0`. Non-thinking: `temperature=0.7, top_p=0.80, top_k=20, min_p=0.0, presence_penalty=1.5, repetition_penalty=1.0`. Qwen says presence penalty can be raised between 0 and 2 against endless repetition, at some risk of language mixing. Only the smallest Unsloth quants (UD-IQ1_S/IQ1_M/IQ2_XXS) need `min_p=0.01` and `presence_penalty=1.5`.
5. **Effort.** `reasoning_effort` `high` (default); `xhigh` for hard tasks; `low` or `off` for chat. Qwen warns that in multi-turn agentic loops a lower effort can raise total latency and token use through retries, so do not default agents to `low`. `enable_thinking=false` equals `off`.
6. **Output budget.** Set a generous `max_tokens`. Qwen suggests up to 262,144 tokens of reasoning and 131,072 of final answer for agentic tasks within the 1M window.
7. **Client.** Keep prior reasoning in the history (`preserve_thinking` is on by default) so the prefix stays stable and the prompt cache hits.

## Recipes

### A. oMLX (default recommendation)

```bash
# 1. Install (Homebrew, with native kernels; needs full Xcode. Without Xcode: drop --with-custom-kernel)
brew tap jundot/omlx https://github.com/jundot/omlx
brew install jundot/omlx/omlx --with-custom-kernel
# Day-0 fix reported by Weschera if the tokenizer import fails: the Qwen4 tokenizer code imports xgrammar (and tiktoken)
/opt/homebrew/opt/omlx/libexec/bin/pip install xgrammar tiktoken

# 2. Get the weights (about 49 GB for oQ6e, 35 GB for oQ4e)
hf download mlx-community/Qwen4-35B-A3B-oQ6e-mtp --local-dir ~/.omlx/models/Qwen4-35B-A3B-oQ6e-mtp

# 3. Serve (managed: omlx start; foreground below). SSD KV cache on, 4 concurrent requests, LAN key
omlx serve --model-dir ~/.omlx/models \
  --paged-ssd-cache-dir ~/.omlx/cache --hot-cache-max-size 20% \
  --max-concurrent-requests 4 --api-key "$(openssl rand -hex 16)"
```

In the admin UI (`http://localhost:8000/admin`, Model Settings for the Qwen4 model): enable **Trust Remote Code** and **MTP** (Weschera: both must be `true` per model in `~/.omlx/model_settings.json` as `"trust_remote_code"` and `"mtp_enabled"`, otherwise requests return HTTP 409). Client: `http://localhost:8000/v1`, model id as listed by `GET /v1/models`. Per request, thinking effort goes in the body, for example `"reasoning_effort": "low"` (Qwen's API form; I did not verify oMLX passes it through, so test it and fall back to a chat-template kwarg).

### B. llama.cpp (scriptable fallback)

```bash
# build current master (Metal is on by default) or use a recent release binary (b12969 or later)
llama-server -hf unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL \
  --spec-type draft-mtp --spec-draft-n-max 2 \
  --load-mode mmap --lazy-mode on -ot per_layer_token_embd=CPU \
  -c 131072 -np 1 --ctx-checkpoints 64 --checkpoint-min-step 2048 \
  --temp 1.0 --top-p 0.95 --top-k 20 --min-p 0.0 \
  --host 127.0.0.1 --port 8080
# Non-thinking variant (Unsloth): add --reasoning off and use --temp 0.7 --top-p 0.8 --presence-penalty 1.5
# Vision: -hf downloads the projector; or --mmproj mmproj-BF16.gguf with a local file
# Quality swap for the n-gram table: --ple <Qwen4-35B-A3B-engram-Q8_0.gguf_file> (21.8 GB)
# Benchmark without a server: llama-bench -m <model>.gguf -p 512,8192 -n 128 -fa 1
```

Flags taken from [Unsloth's guide](https://unsloth.ai/docs/models/qwen4) and the llama.cpp server README; I have not run this command line. `-hf ggml-org/Qwen4-35B-A3B-GGUF:Q6_K` also works but is a plain no-imatrix quant. `-c 131072` is a choice, not a limit: the model supports 1,048,576 and the KV cost is small. Weschera's separate-MTP-file variant on Spark used `--spec-draft-model mtp-Qwen4-35B-A3B-Q8_0.gguf --spec-draft-n-max 3`; on Mac Unsloth recommends n-max 2 and the MTP head is already inside every Unsloth GGUF.

### C. Ollama (easiest)

```bash
# Ollama 0.40.21 or later
OLLAMA_CONTEXT_LENGTH=65536 ollama serve        # coding agents need 64k+; the default is lower
ollama run qwen4:35b-a3b-nvfp4                  # 36 GB; the tag measured on an M5 Max 128 GB (MLX runner, MTP)
ollama launch claude --model qwen4:35b-a3b-nvfp4   # or opencode
# ollama ps and the server log show which runner and whether speculative decoding is on
```

The default `qwen4` tag is 36-37 GB; Ollama does not say which runner it picks, so use the explicit `nvfp4` tag if you want the measured configuration.

### D. Splash and other engines (after measuring)

Splash 1.7.6 (`brew install incoai/tap/splash`; `splash serve --model unsloth/Qwen4-35B-A3B-GGUF:UD-Q4_K_M`, or `--model mlx-community/Qwen4-35B-A3B-4bit` with `--draft-model /path/to/RadixArk-Qwen4-35B-A3B-Dflash2` for a local drafter). The vendor reports PPL 6.5715 vs 6.5466 for llama.cpp on the same GGUF (+0.38%), so the output is close to llama.cpp's. Kapitsa (`kapitsa serve` with the Qwen4 MLX 4-bit model) and mlx-serve (Ivan Fioravanti showed it on M5 Max and M3 Ultra) claim higher decode than oMLX on earlier models; none has a verified Qwen4 M5 Max table. mlx-lm and mlx-vlm are for scripting or vision experiments, not serving (mlx-lm has no Qwen4 release yet).

## Benchmark plan on your machine

[`bench/openai-bench.py`](bench/openai-bench.py) is a standard-library script for any OpenAI-compatible server. It defeats prefix caches with a random nonce per prompt, reports real prompt tokens from the server's `usage`, and prints a Markdown table: TTFT, prefill tok/s, decode tok/s, cached-prompt TTFT (`--reuse`) and aggregate throughput (`--concurrency`). I tested it only against a mock server, not against a real engine, so run it once with `--runs 1` on a small length before trusting a table. It sends `temperature` 0.6 unless `--extra` overrides it, as in the examples below.

Protocol: one engine at a time, nothing else on the GPU, plugged in, same Energy Mode, record macOS and engine versions, 3 runs and the median, identical sampling (Qwen's thinking set above), model loaded and warmed before the run, and report prefill and decode separately and say whether MTP was on.

```bash
B=bench/openai-bench.py
# 1. Speed sweep per candidate (1k to 131k prompt, thinking off so it measures the engine, then cached re-send)
python3 $B --url http://localhost:8000/v1 --model <id> --lengths 1024,8192,32768,131072 \
  --max-tokens 256 --runs 3 --reuse --extra '{"reasoning_effort":"off","temperature":0.7,"top_p":0.8,"top_k":20,"presence_penalty":1.5}'
# 2. The same with thinking on (what an agent will see)
python3 $B --url http://localhost:8000/v1 --model <id> --lengths 4096,32768 \
  --max-tokens 1024 --runs 3 --extra '{"reasoning_effort":"high","temperature":1.0,"top_p":0.95,"top_k":20}'
# 3. Concurrency
python3 $B --url http://localhost:8000/v1 --model <id> --lengths 4096 --concurrency 1,2,4,8
```

Candidates, in order: (1) oMLX oQ6e-mtp, (2) oMLX oQ4e-mtp, (3) llama.cpp UD-Q6_K_XL with MTP, (4) llama.cpp UD-Q4_K_XL with MTP, (5) Ollama `nvfp4`, then (6) Splash with DFlash2 and (7) oMLX with MTP off as the control. Run each candidate with a code prompt (the script's default filler, or a file from your repo via `--filler-file`) and a prose prompt (`--filler-file essay.txt --task "Summarise the text above in 300 words."`), because MTP acceptance differs. Also check: first-request cold-load time, `reasoning_effort` pass-through, and the prefix-cache hit on a second turn that resends the full history with and without the reasoning (this tests the `preserve_thinking` inference). Optional: `sudo powermetrics --samplers gpu_power,thermal -i 5000` in another terminal to log power and thermal pressure during a 10-minute sustained run. Quality is out of scope for the script: run 20 of your own coding tasks on the two finalists (oQ6e vs oQ4e) before trading precision for speed.

## Exo and clustering

Short version: not needed for Qwen4 on a single 128 GB Mac; relevant only for models that do not fit one machine. Details, EXO Labs' other projects and the assessment for Krystian's other machines are in [exo](../exo/README.md).

## Sources

- Qwen4: [model card and config](https://huggingface.co/Qwen/Qwen4-35B-A3B) (sampling, thinking control, output budget, architecture), [HF launch blog](https://huggingface.co/blog/qwen4), [announcement post](https://x.com/Alibaba_Qwen/status/2128672205282435077) (read via the X API; x.com pages blocked fetches).
- Weights and engines: [ggml-org GGUF](https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF), [Unsloth guide](https://unsloth.ai/docs/models/qwen4) (M5 Max 128 GB measurements, quantisation quality tables, llama.cpp flags), [oQ4e-mtp](https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ4e-mtp), [oQ6e-mtp](https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ6e-mtp), [oQ8e-mtp](https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ8e-mtp), [mlx-community 8-bit](https://huggingface.co/mlx-community/Qwen4-35B-A3B-8bit), [oMLX 0.8.5 release](https://github.com/jundot/omlx/releases) and [community benchmarks](https://omlx.ai/benchmarks/performance), [oMLX PR #5928](https://github.com/jundot/omlx/pull/5928) (Splash external engine), [Ollama qwen4](https://ollama.com/library/qwen4) and [0.40.21 release](https://github.com/ollama/ollama/releases), [Splash 1.7.6](https://github.com/incoai/splash/releases/tag/1.7.6), [Kapitsa releases](https://github.com/nace-ai/kapitsa/releases), [mlx-lm #2140](https://github.com/ml-explore/mlx-lm/pull/2140), [#2141](https://github.com/ml-explore/mlx-lm/pull/2141), [mlx-vlm releases](https://github.com/Blaizzy/mlx-vlm/releases), [LM Studio changelog](https://lmstudio.ai/changelog), [enjoy.dev summary of day-0 options](https://enjoy.dev/blog/qwen4-35b-a3b/) (secondary).
- llama.cpp caching: [server README](https://github.com/ggml-org/llama.cpp/blob/HEAD/tools/server/README.md), [PR #16382](https://github.com/ggml-org/llama.cpp/pull/16382), [PR #20428](https://github.com/ggml-org/llama.cpp/pull/20428), [issue #18497](https://github.com/ggml-org/llama.cpp/issues/18497), [7minai write-up](https://7minai.com/llama-server-context-checkpoints-hybrid-swa-models/) (secondary).
- TensorFold: [repo](https://github.com/ashhart/TensorFold), [1.3.8 release](https://github.com/ashhart/TensorFold/releases), [issue #6323](https://github.com/ashhart/TensorFold/issues/6323), [PR #6287](https://github.com/ashhart/TensorFold/pull/6287), [#6263](https://github.com/ashhart/TensorFold/pull/6263), [#6308](https://github.com/ashhart/TensorFold/issues/6308), [#6281](https://github.com/ashhart/TensorFold/issues/6281), [#6299](https://github.com/ashhart/TensorFold/issues/6299); [Spark recipe](https://github.com/drowzeys/keys-TF-Qwen4-35B-NVFP4-DFlash2-DGX-Spark).
- Benchmarks: [YoMotherboard Ollama M5 Max](https://yomotherboard.com/qwen-4-35b-a3b-benchmark-on-an-m5-max-macbook-pro/) (4 Dec, independent), [Weschera Qwen4 M4 Max / DGX Spark recipes](https://github.com/Weschera/Qwen4-35B-A3B-Mac-and-DGX-Spark) (3 Dec), [GeekByte MLX vs llama.cpp 131k](https://geekbyte.com/post/m5-max-128k-prompt-mlx-llama-cpp-qwen3-6/), [NukeTorch four-engine report](https://nuketorch.ai/reports/qwen36_35b_four_engines_M5.pdf), [Kapitsa benchmarks](https://github.com/nace-ai/kapitsa/blob/main/docs/benchmarks.md), [llamaperf M5 Max 48 GB](https://llamaperf.com/gpu/m5-max-48gb), oMLX runs [vunnm5zs](https://omlx.ai/benchmarks/performance/vunnm5zs), [1huk8u67](https://omlx.ai/benchmarks/performance/1huk8u67), [e4bccc4z](https://omlx.ai/benchmarks/performance/e4bccc4z).
- Hardware: [Apple MacBook Pro M5 Pro / M5 Max tech specs](https://support.apple.com/en-us/148301) (bandwidth and memory options, read through a search summary, not the page itself), [Apple ML Research: MLX and M5](https://machinelearning.apple.com/research/exploring-llms-mlx-m5), [wired-limit write-up](https://mehmetbaykar.com/posts/increase-vram-apple-silicon-local-llm/).
- Small-memory builds: [AtomicChat uncensored GGUF card](https://huggingface.co/AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF) (16 GB Linux CPU test, per-quant KLD; [metrics](https://huggingface.co/datasets/AtomicChat/Qwen4-35B-A3B-Uncensored-GGUF-public-metrics)), [DeepSeek Engram paper](https://arxiv.org/abs/2601.07372).
- X day-0 reports (unaudited): [@LocalInference](https://x.com/LocalInference/status/2128699571543171386), [@13scoobie](https://x.com/13scoobie/status/2128699292235743715), [@emilyst](https://x.com/emilyst/status/2128754583384306083), [@inco_ai Splash 232 tok/s](https://x.com/inco_ai/status/2128743253319291340), [@WescheNex1q](https://x.com/WescheNex1q/status/2128735803744629109), [@ivanfioravanti mlx-serve](https://x.com/ivanfioravanti/status/2128745560027070500).

## Similar projects

- [exo](../exo/README.md): Mac clustering; MLX distributed.
- [TensorFold](https://github.com/ashhart/TensorFold): Zig engine with a Metal backend; Qwen4-35B-A3B on Metal is in progress (see above); the CUDA side is in [spark-serving-landscape](../spark-serving-landscape/README.md).
- [Kapitsa](https://github.com/nace-ai/kapitsa), [Splash](https://github.com/incoai/splash), [mlx-serve](https://github.com/ddalcu/mlx-serve), [NukeTorch](https://github.com/NukeTorch/nuketorch), [MTPLX](https://github.com/youssofal/mtplx), [lablup/mlxcel](https://github.com/lablup/mlxcel/issues/3767): newer Apple Silicon engines, mostly vendor-benchmarked.
- [vllm-mlx](https://github.com/waybarrios/vllm-mlx): the codebase oMLX started from.

## Notes

- Everything is day 0 (4 Dec 2026). Re-check in about a week: an mlx-lm release with Qwen4, LM Studio engine packs (oMLX 0.8.5+ or Splash 1.7.6+), an independent same-harness M5 Max comparison, an exo Qwen4 card, TensorFold slices of #6323, oQ evaluations, a 1M-token run, and whether oMLX's next release ships DFlash2.
- Unverified: whether Ollama's default `qwen4` tag runs on the MLX runner on Mac; whether llama.cpp's Metal backend uses the M5 Neural Accelerators; llama.cpp KV-cache quantisation with Qwen4's DeltaNet state; context-checkpoint behaviour with MTP drafting on; whether the `mlx-community/Qwen4-35B-A3B-8bit` repo ships an MTP head (card says no, TensorFold issue says yes); the default wired limit on 128 GB; whether oMLX passes `reasoning_effort` through; the exact macOS version for each engine's fast path.
- Decode speed is not answer quality. Thinking mode generates many tokens, so wall-clock answer time is longer than tok/s suggests; `reasoning_effort` low or off is a bigger speed lever than any engine choice, though Qwen warns it can cost more in multi-turn agent loops. The one independent tool-quality note so far is mixed: YoMotherboard's Ollama run returned valid JSON on 21 of 21 checks but empty discovery results on 4 of 6 excerpts (thinking off).
- Related desk topics: [local-llm-inference](../local-llm-inference/README.md), [python-free-inference-kernels](../python-free-inference-kernels/README.md), [open-weight-models](../open-weight-models/README.md), [llm-inference-engines](../llm-inference-engines/README.md), [spark-serving-landscape](../spark-serving-landscape/README.md).
