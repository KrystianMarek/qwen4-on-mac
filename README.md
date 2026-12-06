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
- **Start command:** See [doc/runbooks/daily-driver-splash-qwen4.md](doc/runbooks/daily-driver-splash-qwen4.md).

## Target Machine

- **Hardware:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU cores, 40-core GPU, Metal 4), 128 GB unified memory (~614 GB/s)
- **OS:** macOS 27.2.1 (Darwin 27.2.0)

## Repository Layout

```text
bench/            # Reproducible benchmark & evaluation scripts (starting with openai-bench.py)
doc/              # Development-focused LLM Wiki (overview, goals, status, sources, benchmarks, ADRs)
AGENTS.md         # Canonical agent instructions and workflow conventions (CLAUDE.md -> AGENTS.md)
```

## Where to Start

- [doc/overview.md](doc/overview.md) — synthesis of the current Qwen4-on-Mac landscape and leading configurations
- [doc/goals.md](doc/goals.md) — north star and current cycle targets
- [doc/status.md](doc/status.md) — latest progress snapshot (cross-linked to `bd`)
- [doc/benchmarks/qwen4-m5-max-protocol.md](doc/benchmarks/qwen4-m5-max-protocol.md) — standardized benchmark and quality-eval protocol
- [doc/considerations/tok-s-vs-quality-tradeoffs.md](doc/considerations/tok-s-vs-quality-tradeoffs.md) — open Tok/s vs quality trade-offs
- [AGENTS.md](AGENTS.md) — workflow, wiki schema, `bd` issue tracking, and development conventions

Bootstrapped from [`ai-assisted-development`](https://github.com/krystianmarek/ai-assisted-development)
with baseline research imported from `spocks-research-desk`.
