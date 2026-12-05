# qwen4-on-mac

Benchmarking, tuning, and quality-evaluation workspace for running the latest
**Qwen4** models locally on Apple Silicon — specifically finding the sweet spot
between throughput (`tok/s`, TTFT, prompt-cache reuse, concurrency) and model
quality (quantization fidelity, reasoning effort, tool calling, and real coding
workloads).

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
