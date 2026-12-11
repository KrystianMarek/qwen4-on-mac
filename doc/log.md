# Wiki Log

Append-only chronological record of wiki activity. **Newest entries at the top.**

Each entry starts with a consistent prefix so the log is greppable:

```
## [YYYY-MM-DD] <type> | <title>
```

Types: `ingest`, `decision`, `progress`, `lint`.
Timeline: `grep "^## \[" doc/log.md | head`.

---

## [2026-12-11] decision | Completed 8-bit Cloudroom GGUF & hletrd MLX evaluation (`q4m-eval-8bit`); ADR-0001 retained on Splash 1.8.0

- Built [`bench/gguf-forensic-diff.py`](../bench/gguf-forensic-diff.py) and ran a full 882-tensor dequantized + SVD forensic diff of `Cloudroom-8bit.gguf` vs stock `UD-Q6_K_XL`: proved `blk.40.*` (MTP) stripped, embeddings/routers/norms/layers `0–9` untouched, and layers `10–33` carry surgical **rank-4 Heretic orthogonalization** (`98.1%–98.8%` top-4 SVD energy) on `attn_output`, `ssm_out`, and `ffn_down_exps`.
- Benchmarked `Cloudroom-8bit` on `Splash 1.8.0 + DFlash2` (`163–220 tok/s` `--weights original`, `252.6 tok/s` `--weights auto`, `41.30%` DFlash2 acceptance, `12/12` tool `none`, `11/12` tool `low`, `6/6` agent patches, `12/16` `none` / `14/16` `low` / `9/16` `high` coding, `4/4` 153k retrieval, `0/6` refusals) and `llama.cpp 2ed8d09` (`65.9 tok/s`), alongside a `Splash 1.8.0` stock `UD-Q6_K_XL` control (`308.3 tok/s` at 1.7k, +25% over `1.7.7`, `44.25%` acceptance).
- Confirmed `TensorFold 1.4.2` refuses `.gguf` (`GGUF serving is coming`) and rejects `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit` with `MissingTensor: model.layers.0.attn_hyper_connection.input_mix_weight_down.scales` (`weights.zig:116` requires quantized hyper-connections); evaluated Gate-1-clean `hletrd-mlx-8bit` (`modelaudit 187/187`) on `mlx-serve 26.12.2 --mtp` (`97–118 tok/s`, `12/12` tool calling `none`/`low`, `6/6` agent patches, `13/16` coding `none`/`low`, `4/4` 140k retrieval, `0/6` refusals).
- Published [doc/benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md](benchmarks/2026-12-10-8bit-cloudroom-gguf-eval.md); retained ADR-0001 stock `UD-Q6_K_XL` on upgraded `Splash 1.8.0 + DFlash2` as trusted daily driver and closed `q4m-eval-8bit-engines`, `q4m-eval-8bit-bench`, `q4m-eval-8bit-verdict`, and `q4m-eval-8bit`.

## [2026-12-10] progress | Completed Gate 1 model screening (`q4m-frontier-screen`) & 8-bit pre-flight (`q4m-eval-8bit-preflight`)

- Installed `gguf-radar 0.1.9` and `modelaudit 0.2.61` via `uv tool` (Python 3.12), baseline-scanned cached `UD-Q6_K_XL` and `oQ6e-mtp`, and remote-prescanned shortlisted Cycle 2 abliterated GGUF & MLX repos ([2026-12-10-model-screening-cli-tooling.md](sources/2026-12-10-model-screening-cli-tooling.md)).
- Published Gate 1 operational runbook in [doc/runbooks/model-screening.md](runbooks/model-screening.md) (exact commands, `.incomplete` cache gotcha, localhost-only containment).
- Verified `Cloudroom-8bit.gguf` remote header: `CLEAN` on `gguf-radar`, benign 9-line `{%- generation -%}` `chat_template` delta vs stock `UD-Q6_K_XL`, all 80 MoE routers `F32` (100% Splash-compatible).
- Upgraded **Splash `1.7.7 -> 1.8.0`** and **TensorFold `1.3.10 -> 1.4.2`**; verified TensorFold `1.4.2` admits 8-bit & 6-bit MLX `qwen4_exp` checkpoints natively, selecting `hletrd/Qwen4-35B-A3B-Uncensored-MLX-8bit` (0 `.py` files, Full-Hessian Block-OBS 8-bit + 90-tensor SVD abliteration) as the TensorFold 8-bit MLX comparison path.
- Closed `q4m-frontier-screen` and `q4m-eval-8bit-preflight`; started `q4m-eval-8bit-engines`.

## [2026-12-10] progress | Problem-space analysis & plan for 8-bit Cloudroom GGUF evaluation (`q4m-eval-8bit`)

- Researched [`davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF`](https://huggingface.co/davidondrej/Qwen4-35B-A3B-Cloudroom-GGUF) (`8bit`: single-file 49.42 GiB, `FP16` trunk with rank-32 distillation LoRA + `Q8_0` MoE + `Q5_0` PLE, stripped MTP layer, Heretic-abliterated) and verified engine compatibility against source code.
- Confirmed **Splash** (`1.7.7` installed, `1.8.0` released 2026-12-09 with +16.5% Qwen4 agent decode & Inco DFlash2) natively supports `Q8_0`, `F16`, and `Q5_0` PLE in `QuantFormat.h`, with one pre-flight header risk (`GgufImage.cpp:88` `routerType()` rejects `kF16` on MoE routers).
- Confirmed **TensorFold** (both installed `1.3.10` and latest `v1.4.2`) hard-refuses `.gguf` files (`zig/src/server/gguf_refusal.zig`) and has no `qwen4` GGUF loader; native Metal Qwen4 requires MLX affine, TFQ, or EXL3 safetensors.
- Saved implementation plan in [doc/plans/2026-12-10-8bit-cloudroom-gguf-eval.md](plans/2026-12-10-8bit-cloudroom-gguf-eval.md) and created `bd` epic `q4m-eval-8bit` with 4 gated tasks linked to `q4m-frontier-screen`.

## [2026-12-07] decision | Cycle 2 frontier: TensorFold sub-6-bit + abliterated quants (gated on weight threat-screening); no autostart

- Closed epic `q4m-baseline` (Cycle 1 complete: ADR-0001 accepted, 1M context validated, 973-request Droid BYOK quake spike passed with 0 failures). User decision: **quake-metal spike concluded — skip its remediation** (5 CodeGraph bugs, 3 cycles, 838 LOC dead code left as-is).
- Opened epic `q4m-frontier-cycle2` with children: `q4m-frontier-screen` (weight threat-screening research — **prerequisite gate**), `q4m-frontier-tf` (TensorFold `1.3.10` TFQ sub-6-bit packs: `TFQ-Ultra-4.50bpw` 63 GiB, `TFQ-4.60`, `TFQ-4.05` on Metal), `q4m-frontier-abliterated` (blocked by screening; candidates in [HF catalog](sources/2026-12-06-hf-qwen4-mac-builds-catalog.md) §2). Legacy `q4m-sub6bit-tensorfold` folded in.
- Recorded user constraint: **no model autostart on this system** — manual `Splash.app`/CLI start only; `launchd` LaunchAgent option in the daily-driver runbook is not adopted.
- Fetched primary sources for the screening prerequisite ([research note](sources/2026-12-07-abliterated-weight-threat-screening-research.md)): ProjectDiscovery's trigger-activated abliterated-backdoor PoC (1% poison → 75–98% fire rate, backdoor in later MLP layers, remote-payload pointer), Microsoft AIRT's forward-pass-only scanner (double-triangle attention hijack, entropy collapse, poisoning-data leakage, fuzzy triggers), Red Hat/CSA/JFrog/ReversingLabs/HiddenLayer supply-chain findings, and HF pickle-scanning docs. Proposed 4-layer pipeline: format/container checks → provenance & weight-diff vs. stock → behavioral trigger scan → runtime guardrails (sandbox + deny-by-default egress).

## [2026-12-07] ingest | CodeGraph architectural audit & Qwen4 guidance conclusions for quake-metal spike

- Indexed [`spikes/quake-metal/`](../spikes/quake-metal/) with **CodeGraph** (`15` files, `509` nodes, `1,811` edges) and documented the full audit and prompting/guidance conclusions in [doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md).
- Key findings: **5** runtime bugs (macOS Retina HiDPI mismatch in `hit_test_menu_button_at`, wall-clipping/floating enemies & feet-level LOS, stuck keys & OOB `menu.selected` across menu transitions, hardcoded `+X` enemy weapon & vertical rocket pole, ProMotion frame-rate-dependent arrow look), **3** UI/renderer module cycles (`font.rs`/`menu.rs` ↔ `renderer.rs`), **838 LOC** of dead/hallucinated code (`bsp.rs`, `render.rs`, `writer.rs`), copy-pasted helpers, and crate-wide `#![allow(unused_imports, unused_crate_dependencies)]` + 0% unit-tested `main.rs`.
- Concluded that **~70–80%** of these defects are preventable with an upfront acyclic module-boundary contract, banning `#![allow(unused_*)]`, keeping `main.rs` thin, budgeting inter-phase cleanup + CodeGraph audits, and setting `baseModelId` in Droid BYOK, while niche binary spec recall (without fixtures) and `--language-only` visual/HiDPI checks remain model/harness ceilings.

## [2026-12-07] progress | Phase 7 menus, HUD labels, enemy cues & medipacks on Droid BYOK Quake-in-Metal spike (973 reqs, 67% ctx)

- Addressed human playtest Round 2 feedback in [`spikes/quake-metal/`](../spikes/quake-metal/) via `t6` (`Qwen4-35B-A3B (Splash)`, `q4m-byok-spike-quake-phase7`): added zero-dependency 5×7 bitmap pixel font (`src/font.rs`), interactive `Main`/`Paused`/`Dead` menus (`src/menu.rs`, keyboard + mouse click, auto-open on death, auto mouse release), dynamic GPU HUD/dynamic vertex buffer growth, labeled HUD (`HEALTH`, `AMMO`, `SHOTGUN`/`ROCKET`, `KILLS`), enemy muzzle flash + visible 3D shot tracers + HUD directional damage indicator (4-dir NDC tested), 1-enemy initial spawn LOS limit, 4 bobbing red-cross medipacks (+25 HP), and `--scenario ui` showcase renders (**9,132 LOC**, **141/141** tests pass: `119` Rust unit + `22` `pytest`, `0` clippy/fmt/ruff warnings).
- Updated [doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md) with Phase 7 and 7-phase cumulative Splash telemetry: **973** requests (**0** failures, **0** tool rejections), **99.93%** prefix reuse across **332.32M** prompt tokens (**99.97%** in Phase 7), **249.0 tok/s** decode (**248.1 tok/s** & **49.5%** DFlash2 acceptance at **67%** context), **114.4 ms** p50 TTFT, **83.16 GB** peak / **70.17 GB** end RAM (`0 B` spill), and **489,056** additional KV tokens restored from SSD on the third `--idle-release 10m` wake (**917,792** total disk hit tokens, `0` checksum errors).

## [2026-12-06] progress | Phase 6 playability & geometry overhaul on Droid BYOK Quake-in-Metal spike (747 reqs, 54% ctx)

- Addressed human playtest feedback in [`spikes/quake-metal/`](../spikes/quake-metal/) via `t6` (`Qwen4-35B-A3B (Splash)`, `q4m-byok-spike-quake-playability`): fixed inverted mouse look and strafe basis, wired macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, fixed 4/6 inside-out box faces in `FACE_AXES` and dynamic `push_box` winding (with strict every-triangle winding tests), switched projection to wgpu `[0, 1]` depth, rebuilt a watertight enclosed E1M1 courtyard with lava hazard and combat tuning, and added `--scenario panorama` (**7,410 LOC**, **114/114** tests pass: `95` Rust unit + `19` `pytest`, `0` clippy/fmt/ruff warnings).
- Updated [doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md) with Phase 6 and 6-phase cumulative Splash telemetry: **747** requests (**0** failures, **0** tool rejections), **99.91%** prefix reuse across **207.56M** prompt tokens (**99.96%** in Phase 6), **249.2 tok/s** decode (**256.4 tok/s** in Phase 6), **113.2 ms** p50 TTFT, **83.16 GB** peak / **65.95 GB** end RAM (`0 B` spill), and a verified **408,992-token SSD prefix-cache restore** on the second `--idle-release 10m` wake.

## [2026-12-06] progress | Validated ADR-0001 Splash daily driver on sustained 584-request Droid BYOK Quake-in-Metal spike

- Supervised `Qwen4-35B-A3B (Splash) (High)` (`t6`) autonomously building a **6,659-LOC Rust + Metal 3D Quake FPS** in [`spikes/quake-metal/`](../spikes/quake-metal/) using the `build-system-comparison` recommended `mise` + `cargo` + `uv`/`pytest` stack (`q4m-byok-spike-quake`).
- Recorded full 5-phase Splash telemetry, `--idle-release 10m` wake behavior, failure modes, and supervisor interventions in [doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](benchmarks/2026-12-06-droid-byok-spike-quake-metal.md): **584** completed requests (**0** failures, **0** Splash tool-call rejections), **99.89%** prefix-cache reuse across **134.04M** prompt tokens, **248.0 tok/s** decode (**45.0%** DFlash2 acceptance), **113.1 ms** p50 TTFT, **82.91 GB** peak RAM (`0 B` KV spill) at **45%** context, and **98/98** passing tests (`82` Rust unit + `16` `pytest` integration, `0` clippy/fmt warnings).

## [2026-12-06] progress | Documented designated daily driver & validated full 1M (1,048,576) context window

- Tested **`Splash 1.7.7 + DFlash2`** (`UD-Q6_K_XL`, `--max-context 1024K`) at **262,423**, **524,493**, and **1,006,095–1,006,108** real tokens ([doc/benchmarks/2026-12-06-splash-1m-max-context.md](benchmarks/2026-12-06-splash-1m-max-context.md)): **4/4** multi-needle retrieval at every tier, cold prefill `3,889 -> 3,139 -> 2,317 tok/s`, cached TTFT `0.054 -> 0.101 -> 0.155 s`, sustained 1M decode **`140.1 tok/s`**, peak unified RAM `100.8 GB` with **`0 B` SSD spill**.
- Published the designated daily-driver operational runbook in [doc/runbooks/daily-driver-splash-qwen4.md](runbooks/daily-driver-splash-qwen4.md), promoted it to `README.md` and `doc/overview.md`, upgraded [ADR-0001](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) to `--max-context 1024K`, and closed `q4m-daily-driver-maxctx`.

## [2026-12-06] decision | Completed 6-bit quality eval & accepted ADR-0001 (Splash 1.7.7 + DFlash2 on UD-Q6_K_XL)

- Implemented [`bench/quality-eval.py`](../bench/quality-eval.py) and [`bench/test_quality_eval.py`](../bench/test_quality_eval.py) (6/6 self-tests, 16/16 reference solutions passing) and ran all 5 suites across `splash-default`, `splash-exact`, `omlx-mtp`, `mlx-serve-mtp`, and `llama-mtp` plus Splash `--thinking-token-budget 2048` control ([doc/benchmarks/2026-12-06-6bit-quality-eval.md](benchmarks/2026-12-06-6bit-quality-eval.md)).
- Accepted [doc/decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md](decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md): **`Splash 1.7.7 + DFlash2`** (`UD-Q6_K_XL`) is the empirical 6-bit Pareto winner (**246 → 236 tok/s** decode, **0.07 s** 140k cached TTFT, **12/12** tool calling, **6/6** agent patches, **14/16** coding `none`, **4/4** 36k & 140k retrieval, zero quality loss vs exact BF16 KV, and 0 thinking truncations with `--thinking-token-budget 2048`). Closed `q4m-baseline-quality` and `q4m-baseline-pareto`.

## [2026-12-06] decision | Scoped Cycle 1 to 6-bit quants (>=100 tok/s achieved) and drafted quality evaluation plan

- User confirmed focusing Cycle 1 on 6-bit quants (`UD-Q6_K_XL` and `oQ6e-mtp`) since all four verified engines already hit 100–246 tok/s single-stream; deferred 4.6-bit `TensorFold 1.3.10` (`TFQ-4.60`) to `q4m-sub6bit-tensorfold`.
- Closed `q4m-baseline-engines` and `q4m-baseline-speed` for the 6-bit scope and saved the 5-suite quality evaluation plan in [doc/plans/2026-12-06-6bit-quality-eval.md](plans/2026-12-06-6bit-quality-eval.md) ahead of `q4m-baseline-quality`.

## [2026-12-06] progress | Completed Phase 2 GGUF sweep: Splash 1.7.7 + DFlash2, llama.cpp, mlx-serve --mlx-gguf

- Downloaded `unsloth/Qwen4-35B-A3B-GGUF` `UD-Q6_K_XL` (52.2 GB) and completed smoke tests + full 4-sweep benchmarks for **`Splash 1.7.7 + DFlash2`** and **`llama.cpp` (`2ed8d09`, `draft-mtp`)**, plus smoke check for **`mlx-serve 26.12.2 --mlx-gguf`** (no MTP yet, 80.9 tok/s) and exact BF16 KV control on `Splash` (**238–243 tok/s**).
- Recorded the 4-engine 6-bit leaderboard in [doc/benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md](benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md): `Splash 1.7.7 + DFlash2` hit **246.4 → 235.6 tok/s** code decode (1.7k–130k, **2.35–2.42×** faster than `oMLX` and `mlx-serve` at 130k), **0.03–0.05 s** cached TTFT, **192.1 / 176.3 tok/s** thinking-on, and **178–207 tok/s** aggregate concurrency.

## [2026-12-06] progress | Completed Phase 1 speed sweep: oMLX 0.8.5 vs mlx-serve 26.12.2 (oQ6e-mtp)

- Recorded full 1.7k–130k + prefix-cache reuse + thinking-on + concurrency (1/2/4/8) + prose + `macmon` telemetry results in [doc/benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md](benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md).
- Key split: `oMLX 0.8.5` led single-user decode (`171.2 → 100.1 tok/s` code, `124.2 tok/s` 32k thinking-on, `130–134 tok/s` prose) via faster MTP verify cycles (`~13.0 ms` vs `~16.6 ms`); `mlx-serve 26.12.2` led 14k–130k cold prefill (`+10–18.5%`), cached-prefix TTFT (`0.06–0.11 s` vs `0.24–1.84 s`, up to **19.7× faster**), `c=2` concurrency (`110` vs `69 tok/s`), peak RAM (`88.1` vs `91.2 GB`), and peak GPU temp (`90.3` vs `96.9 °C`).

## [2026-12-06] progress | Smoke-tested oMLX 0.8.5 & mlx-serve 26.12.2 on Qwen4-35B-A3B-oQ6e-mtp

- Finished downloading `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` (48.7 GB) and ran [`bench/smoke-test.py`](../bench/smoke-test.py) + 3-run 1k throughput checks on `oMLX 0.8.5` (MTP on: 179.8 tok/s decode / 4,009 prefill; MTP off: 121.0 / 4,158) and `mlx-serve 26.12.2` M5 NAX (MTP on `--no-pld`: 165.9 tok/s decode / 4,619 prefill; plain: 113.6 / 4,612).
- Recorded results and 4 operational catches (`trust_remote_code: true` for oMLX, `"reasoning_effort": "none"` cross-engine thinking-off contract, prompt-copy drafting parity, and `mlx-serve` `qwen4_exp` DFlash2 plugin gap) in [doc/benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md](benchmarks/2026-12-06-oQ6e-mtp-smoke-tests.md); updated [`bench/smoke-test.py`](../bench/smoke-test.py) and [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md).

## [2026-12-06] ingest | Cataloged live Hugging Face Qwen4 4-bit & 6-bit Mac builds

- Queried Hugging Face Hub API (229 Qwen4 repos) and documented Mac-runnable 4-bit & 6-bit builds (stock + abliterated/uncensored across MLX, GGUF, TensorFold TFQ, and Osaurus JANG) in [doc/sources/2026-12-06-hf-qwen4-mac-builds-catalog.md](sources/2026-12-06-hf-qwen4-mac-builds-catalog.md).
- Corrected official TensorFold HF repo IDs in [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md) and [doc/status.md](status.md) (`TensorFold/Qwen4-35B-A3B-TFQ-4.60` / `TFQ-4.05`, plus community `aakaashj/Qwen4-35B-A3B-TFQ-Ultra`), and recorded `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` as the staged #1 starting checkpoint.

## [2026-12-06] ingest | Cross-checked Spock's Research Desk Dec 5-6 updates & CodeGraph-analyzed 6 engine repos

- Ingested `spocks-research-desk` commits `5fc08c5d` & `32e2b3df` into [doc/sources/2026-12-06-spocks-research-desk-qwen4-update.md](sources/2026-12-06-spocks-research-desk-qwen4-update.md) (Splash 1.7.7 vs oMLX M5 Pro, `nanoattention` v0.3.71, `Osaurus` JANG, Qwen4 Harness Leaderboard `temperature=0.2` loop trap, Looped Qwen4 `unsupported`).
- Cloned `omlx`, `mlx-serve`, `splash`, `TensorFold`, `nanoattention`, and `llama.cpp` into gitignored `external/`, indexed all 6 with `codegraph`, and captured source-verified architectural findings in [doc/architecture/qwen4-engine-codegraph-analysis.md](architecture/qwen4-engine-codegraph-analysis.md).
- Installed all 5 Tier 1 engines (`oMLX 0.8.5`, `mlx-serve 26.12.2`, `Splash 1.7.7`, `TensorFold 1.3.10`, `llama.cpp 2ed8d09`) + `macmon` + `hf` CLI, added [`bench/smoke-test.py`](../bench/smoke-test.py), and refined [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md) and [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md).

## [2026-12-06] ingest | Refreshed macOS Qwen4 runner shortlist (dropped Ollama, shortlisted TensorFold & mlx-serve)

- Captured 2026-12-06 web cross-check in [doc/sources/2026-12-06-web-macos-runners-landscape.md](sources/2026-12-06-web-macos-runners-landscape.md): TensorFold `v1.3.10` now serves `Qwen4-35B-A3B-TFQ-Ultra-4.50bpw` natively on Metal (released Dec 5), `mlx-serve v26.12.2` added M5 NAX kernels beating `oMLX` on prefill/TTFT/cache/8-user concurrency, `Splash 1.7.7` added end-of-reply agent caching, and `gitmlxbench` uncovered a coding-agent reasoning-runaway divergence between `oMLX` and `llama.cpp`.
- Dropped `Ollama` from Cycle 1 and updated [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md), [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md), [doc/overview.md](overview.md), [doc/goals.md](goals.md), [doc/status.md](status.md), [doc/index.md](index.md), [AGENTS.md](../AGENTS.md), and `bd` tickets `q4m-baseline-{engines,speed,quality}`.

## [2026-12-05] ingest | Baseline Qwen4-on-Mac research imported from spocks-research-desk

- Copied `spocks-research-desk/topics/self-hosting-llms-on-mac/README.md` verbatim into [doc/sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) and captured related topic pointers in [doc/sources/2026-12-04-spocks-research-desk-related-notes.md](sources/2026-12-04-spocks-research-desk-related-notes.md).
- Imported `bench/openai-bench.py` into [`bench/openai-bench.py`](../bench/openai-bench.py) (ruff-clean, standard-library-only).
- Synthesized initial wiki pages: [doc/overview.md](overview.md), [doc/goals.md](goals.md), [doc/status.md](status.md), [doc/considerations/tok-s-vs-quality-tradeoffs.md](considerations/tok-s-vs-quality-tradeoffs.md), and [doc/benchmarks/qwen4-m5-max-protocol.md](benchmarks/qwen4-m5-max-protocol.md), and registered all pages in [doc/index.md](index.md).

## [2026-12-05] progress | Project initialized from ai-assisted-development template

- Ran `adopt.sh` from `ai-assisted-development` into `qwen4-on-mac` on MacBook Pro M5 Max 128 GB (macOS 27.2.1).
- Wired merged `pre-commit` + `bd` hook, pinned `.pre-commit-config.yaml` (incl. `ruff`), renamed `bd` prefix to `q4m`, and created initial epic `q4m-baseline` with tasks `q4m-baseline-engines`, `q4m-baseline-speed`, `q4m-baseline-quality`, and `q4m-baseline-pareto`.
- Completed [AGENTS.md](../AGENTS.md) identity and conventions and removed the temporal initialization checklist.
