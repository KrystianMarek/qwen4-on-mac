# qwen4-on-mac

Benchmarking, tuning, and quality-evaluation workspace for running the latest
**Qwen4** models locally on Apple Silicon — specifically finding the sweet spot
between throughput (`tok/s`, TTFT, prompt-cache reuse, concurrency) and model
quality (quantization fidelity, reasoning effort, tool calling, and real coding
workloads).

## Designated Daily Driver (Cycle 1 Winner)

Per [ADR-0001](doc/decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) and the [Daily Driver Runbook](doc/runbooks/daily-driver-splash-qwen4.md), the designated local setup on this MacBook Pro M5 Max 128 GB is **`Splash 1.7.7 + RadixArk/Qwen4-35B-A3B-Dflash2`** serving 6-bit **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`)** at the full **`1,048,576`-token (`1024K`)** native context window:

- **Throughput:** `246 -> 236 tok/s` decode (1.7k–130k code), `140.1 tok/s` sustained decode at **1,006,108 real tokens**, `0.03–0.07 s` cached TTFT up to 140k (`0.11–0.18 s` at 1M tokens), **100% RAM-resident** (`100.8 GB` peak, `0 B` SSD spill).
- **Quality:** `12/12` tool calling, `6/6` coding-agent patches (0 runaways), `14/16` executable coding at `reasoning_effort="none"` (`2.29 s/solved`), `4/4` multi-needle retrieval at 36k, 140k, 262k, 524k, and **1,006k** real tokens.
- **Start command & Droid BYOK setup:** See [doc/runbooks/daily-driver-splash-qwen4.md](doc/runbooks/daily-driver-splash-qwen4.md).

## Sustained Coding Field Test (`spikes/quake-metal/`)

To validate the daily driver beyond synthetic benchmarks, `Qwen4-35B-A3B` autonomously built and iterated a playable **9,132-LOC Rust + Metal 3D Quake FPS** (`spikes/quake-metal/`, orchestrated via `mise` + `cargo` + `uv`/`pytest`) across **7 phases** and **2 interactive playtest rounds** inside Factory Droid BYOK ([full report & CodeGraph audit](doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md)):

- **Sustained Splash telemetry:** **973 requests** (**0** errors, **0** tool rejections) over **52m 43s** reaching **67% (~680k) context**; **99.93%** prefix-cache reuse (**332.3M** prompt tokens), **249.0 tok/s** decode (holding **248.1 tok/s** and **49.5%** DFlash2 acceptance at 67% context), **114.4 ms** p50 TTFT, **83.16 GB** peak RAM (`0 B` KV spill), and **917,792 cached KV tokens** restored transparently across three `--idle-release 10m` SSD sleep/wake cycles.
- **Deliverable:** Watertight E1M1-inspired 3D arena rendered natively on Apple Metal (`wgpu 31` / `winit 0.30`), interactive `Main`/`Paused`/`Dead` menus, zero-dependency 5×7 bitmap HUD with directional damage cues, medipack pickups, and headless Metal PNG/JSON test scenarios (**119** Rust unit + **22** `pytest` = **141/141 tests pass**, **0** `clippy`/`fmt` warnings).
- **CodeGraph audit & guidance takeaways:** Post-build CodeGraph indexing (`15` files, `509` nodes, `1,811` edges) exposed **5** runtime bugs (including a macOS Retina HiDPI menu hit-test mismatch and wall-clipping enemies), **3** `font`/`menu` ↔ `renderer` dependency cycles, and **838 LOC** of dead/hallucinated code (`bsp.rs`, Phase 1 stubs). Roughly **70–80%** of these defects are preventable with an upfront acyclic module contract, banning `#![allow(unused_*)]`, keeping `main.rs` thin, running periodic CodeGraph checks, and setting `baseModelId` in Droid BYOK.
- **Try it:** `cd spikes/quake-metal && mise trust && mise run test` (or `mise run run` to launch interactively).

## Target Machine

- **Hardware:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU cores, 40-core GPU, Metal 4), 128 GB unified memory (~614 GB/s)
- **OS:** macOS 27.2.1 (Darwin 27.2.0)

## Repository Layout

```text
bench/            # Reproducible benchmark & evaluation scripts (starting with openai-bench.py)
doc/              # Development-focused LLM Wiki (overview, goals, status, sources, benchmarks, ADRs)
scripts/          # Repository guardrails and maintenance scripts (e.g. check-abs-paths.py)
spikes/           # Real-world agentic coding spikes (quake-metal: Rust + Metal 3D FPS built by Qwen4)
AGENTS.md         # Canonical agent instructions and workflow conventions (CLAUDE.md -> AGENTS.md)
```

## Where to Start

- [doc/runbooks/daily-driver-splash-qwen4.md](doc/runbooks/daily-driver-splash-qwen4.md) — start command, tuning flags, and Factory Droid BYOK config for the daily driver
- [doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md](doc/benchmarks/2026-12-06-droid-byok-spike-quake-metal.md) — 973-request Droid BYOK Quake-in-Metal field test, telemetry, and CodeGraph audit
- [doc/overview.md](doc/overview.md) — synthesis of the current Qwen4-on-Mac landscape and leading configurations
- [doc/goals.md](doc/goals.md) — north star and current cycle targets
- [doc/status.md](doc/status.md) — latest progress snapshot (cross-linked to `bd`)
- [doc/benchmarks/qwen4-m5-max-protocol.md](doc/benchmarks/qwen4-m5-max-protocol.md) — standardized benchmark and quality-eval protocol
- [doc/considerations/tok-s-vs-quality-tradeoffs.md](doc/considerations/tok-s-vs-quality-tradeoffs.md) — open Tok/s vs quality trade-offs
- [AGENTS.md](AGENTS.md) — workflow, wiki schema, `bd` issue tracking, and development conventions

Bootstrapped from [`ai-assisted-development`](https://github.com/krystianmarek/ai-assisted-development)
with baseline research imported from `spocks-research-desk`.
