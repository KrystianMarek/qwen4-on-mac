# Benchmarks & E2E Verification

End-to-end test scenarios, benchmark results, and performance verification documents.

Each document either defines a **test scenario** (expected pipeline steps, commands, pass/fail criteria) or records a **benchmark run** (measured numbers from a specific date and configuration).

## Naming Convention

- `<component>-<test-type>.md` for test scenarios (e.g., `api-latency-e2e.md`)
- `YYYY-MM-DD-<description>.md` for dated benchmark runs (e.g., `2026-04-17-throughput.md`)

## Index

| Document | Description | Status | Date |
|----------|-------------|--------|------|
| [2026-12-10-8bit-cloudroom-gguf-eval.md](2026-12-10-8bit-cloudroom-gguf-eval.md) | Complete 8-bit evaluation (`Cloudroom-8bit` GGUF on `Splash 1.8.0` & `llama.cpp`, forensic rank-4 SVD weight diff vs stock `UD-Q6_K_XL`, `hletrd` 8-bit MLX on `mlx-serve 26.12.2 --mtp`, and `TensorFold 1.4.2` compatibility; `q4m-eval-8bit`) | Complete | 2026-12-11 |
| [2026-12-06-droid-byok-spike-quake-metal.md](2026-12-06-droid-byok-spike-quake-metal.md) | Sustained 973-request (~53m, 67% ctx) 7-phase Droid BYOK field test, 2 playtest rounds & CodeGraph architectural audit: Qwen4 builds a 9,132-LOC Rust + Metal Quake FPS (`mise` + `cargo` + `pytest`, 141/141 tests, 99.93% prefix reuse, 918k SSD cache restore, 249.0 tok/s, 0 failures, plus guidance/quality lessons) | Complete | 2026-12-07 |
| [2026-12-06-splash-1m-max-context.md](2026-12-06-splash-1m-max-context.md) | Designated daily driver (`Splash 1.7.7 + DFlash2`, `UD-Q6_K_XL`) max-context test up to `1,006,108` real tokens (1M window, 4/4 retrieval, `140 tok/s` decode, `0 B` SSD spill) | Complete | 2026-12-06 |
| [2026-12-06-6bit-quality-eval.md](2026-12-06-6bit-quality-eval.md) | 5-suite 6-bit quality, greedy equivalence, tool calling, coding-agent termination, coding `pass@1`, and 36k/140k retrieval across all 5 configs (`q4m-baseline-quality`) | Complete | 2026-12-06 |
| [2026-12-06-phase2-gguf-splash-llama-mlx-serve.md](2026-12-06-phase2-gguf-splash-llama-mlx-serve.md) | Phase 2 GGUF sweep (`Splash 1.7.7 + DFlash2`, `llama.cpp`, `mlx-serve --mlx-gguf` on `UD-Q6_K_XL`) & 4-engine M5 Max leaderboard | Complete | 2026-12-06 |
| [2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md](2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md) | Full Phase 1 speed sweep (1.7k–130k, prefix reuse, thinking-on, concurrency 1–8, prose, `macmon`) on `oMLX 0.8.5` vs `mlx-serve 26.12.2` (`oQ6e-mtp`) | Complete | 2026-12-06 |
| [2026-12-06-oQ6e-mtp-smoke-tests.md](2026-12-06-oQ6e-mtp-smoke-tests.md) | First live M5 Max 128 GB smoke tests & 1k throughput readings on `oMLX 0.8.5` and `mlx-serve 26.12.2` (`oQ6e-mtp`) | Complete | 2026-12-06 |
| [qwen4-m5-max-protocol.md](qwen4-m5-max-protocol.md) | Standardized Tok/s and quality evaluation protocol for Qwen4-35B-A3B on M5 Max 128 GB | Active | 2026-12-05 |

## Related

- Wiki hub: [Overview](../overview.md) · [Index](../index.md)
- [Implementation Plans](../plans/README.md)
- [Operational Runbooks](../runbooks/README.md)
- [System Architecture](../architecture/README.md)
