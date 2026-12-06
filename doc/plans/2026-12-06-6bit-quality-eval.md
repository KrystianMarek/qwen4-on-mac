# Plan: 6-Bit Quality & Coding-Agent Evaluation (`q4m-baseline-quality`)

## Objective

Measure real-world model quality, speculative fidelity, tool calling, coding-agent termination reliability, executable coding accuracy, and 32k/128k long-context retrieval across our four 6-bit M5 Max engines (`Splash 1.7.7 + DFlash2`, `oMLX 0.8.5`, `mlx-serve 26.12.2`, and `llama.cpp 2ed8d09`) so we can construct the empirical Tok/s vs quality Pareto frontier (`q4m-baseline-pareto`) and pick a daily-driver default ADR.

## Scope

### Included (All 6-Bit, Already On Disk)

Because every shortlisted 6-bit engine already exceeds 100 tok/s single-stream on this M5 Max 128 GB (`Splash`: 246 → 236 tok/s, `oMLX`: 171 → 100 tok/s, `mlx-serve`: 135 → 98 tok/s, `llama.cpp`: 107 → 105 tok/s up to 55k), Cycle 1 stays focused on 6-bit weights:

| Candidate ID | Engine | Checkpoint (6-Bit) | Speculative / Precision Mode | Speed Anchor (1.7k → 130k Decode) |
|---|---|---|---|---|
| `splash-default` | `Splash 1.7.7` | `UD-Q6_K_XL` | DFlash2, `kv=int8`, `cached-states=int8`, `verify-rows=auto` | 246.4 → 235.6 tok/s |
| `splash-exact` | `Splash 1.7.7` | `UD-Q6_K_XL` | DFlash2, `kv=bf16`, `cached-states=exact`, `verify-rows=all` | 242.7 / 237.7 tok/s |
| `omlx-mtp` | `oMLX 0.8.5` | `oQ6e-mtp` | Lightning MTP ON (BF16 KV) | 171.2 → 100.1 tok/s |
| `mlx-serve-mtp` | `mlx-serve 26.12.2` | `oQ6e-mtp` | MTP ON, `--ple-gpu --no-pld` (BF16 KV) | 135.3 → 97.5 tok/s |
| `llama-mtp` | `llama.cpp 2ed8d09` | `UD-Q6_K_XL` | `draft-mtp` `n-max 2` (reference reliability oracle) | 106.5 → 69.7 tok/s |

### Excluded / Deferred

- **Sub-6-bit checkpoints (`TensorFold TFQ-4.60` / `TFQ-Ultra`, `UD-Q4_K_XL`, `oQ4e-mtp`):** Deferred to ticket `q4m-sub6bit-tensorfold` because 6-bit already clears the >= 100 tok/s single-stream target with higher weight fidelity.
- **`mlx-serve --mlx-gguf`:** Already verified non-competitive (`mtp_loaded: false`, 80.9 tok/s).
- **LLM-as-a-judge subjective scoring:** All suites use deterministic programmatic verification (exact match, schema checks, real test execution, exact needle extraction).

## Evaluation Harness Design (`bench/quality-eval.py`)

A single standard-library-only Python 3 script (`bench/quality-eval.py`) targeting any OpenAI-compatible `/v1/chat/completions` server, emitting JSON artifacts and a Markdown summary report.

### Suite 1 — Greedy Speculative Equivalence & Precision Drift (`greedy_equiv`)

- **Purpose:** Verify speculative decoding (DFlash2, MTP) and Splash's default INT8 KV/cached-states do not silently alter greedy output.
- **Prompts:** 8 deterministic non-thinking prompts (`temperature=0`, `reasoning_effort="none"`, `max_tokens=256`) spanning code completion, JSON generation, arithmetic, and structured extraction.
- **Comparisons:**
  - `splash-exact` (DFlash2 ON) vs `splash-exact` (DFlash2 OFF)
  - `splash-default` (INT8 KV/states) vs `splash-exact` (BF16 KV/exact states)
  - `omlx-mtp` (MTP ON) vs `omlx-mtp` (MTP OFF)
  - `mlx-serve-mtp` (MTP ON) vs `mlx-serve` (plain)
  - `llama-mtp` (`draft-mtp`) vs `llama` (plain)
- **Metric:** Exact-match rate (8/8) and first-diverging-character index.

### Suite 2 — Structured Tool Calling & Abstention (`tool_calling`)

- **Purpose:** Verify reliable OpenAI function calling and zero leaked XML/tool markup across engines.
- **Cases:** 12 deterministic tasks run at `reasoning_effort="none"` and `reasoning_effort="low"` (`temp=0.7, top_p=0.8, top_k=20` for `none`; `temp=1.0, top_p=0.95, top_k=20` for `low`):
  - Single tool call with typed primitives (4 cases)
  - Tool disambiguation across 5 registered tools (3 cases)
  - Parallel multi-tool call + nested object arguments (2 cases)
  - Abstention when no tool applies or required parameter is missing (2 cases)
  - Multi-turn tool-response synthesis (1 case)
- **Metrics:** Pass rate (12/12), schema validity, leaked-markup count, abstention accuracy.

### Suite 3 — Coding-Agent Reasoning Termination & Budget Safety (`agent_termination`)

- **Purpose:** Directly test the `gitmlxbench` Aider/hart failure mode (where `oMLX` burned 65k tokens in reasoning without outputting code).
- **Cases:** 6 multi-turn repository/patch prompts (unified diff edits, search/replace edits, tool-driven bug triage) run at `reasoning_effort="high"` with Qwen-recommended thinking sampling (`temperature=1.0, top_p=0.95, top_k=20`, `max_tokens=8192` — **never** pinned low temperature).
- **Follow-up controls (if any candidate hits runaway):** Re-test with engine-native budget caps (`oMLX` explicit `thinking_budget`, `Splash --thinking-token-budget`).
- **Metrics:** Clean termination rate (closed reasoning + non-empty valid patch/tool output), runaway rate (`finish_reason="length"` with empty content), median reasoning tokens, wall-clock seconds-to-solution.

### Suite 4 — Executable Coding & Debugging Battery (`coding_battery`)

- **Purpose:** Measure real coding correctness (`pass@1`) alongside wall-clock time-to-solution across `reasoning_effort` levels (`none`, `low`, `high`).
- **Cases:** 16 self-contained Python & Bash engineering tasks (bug fixes, edge-case refactors, concurrency/async fixes, parser/regex, graph/DP correctness, JSON/CLI transforms) verified by running hidden `unittest` / shell assertions in an isolated temp directory per task.
- **Matrix:**
  - All 5 candidates at `reasoning_effort="none"` and `reasoning_effort="low"` (16 tasks × 2 effort levels).
  - Top 3 finalists (`splash-default`, `splash-exact`, `omlx-mtp` or `mlx-serve-mtp`) + `llama-mtp` oracle at `reasoning_effort="high"` (16 tasks) to map the full `effort` vs accuracy vs wall-clock Pareto curve.
- **Metrics:** Pass rate (`pass@1` out of 16), total wall-clock seconds across all 16 tasks, mean seconds per solved task, average reasoning vs answer tokens.

### Suite 5 — Long-Context Multi-Needle & Cross-File Retrieval (`long_context`)

- **Purpose:** Stress KV-cache fidelity at long context — especially testing whether `splash-default` (`kv=int8`, `cached-states=int8`) degrades relative to `splash-exact` (`kv=bf16`), `omlx-mtp`, `mlx-serve-mtp`, and `llama-mtp`.
- **Cases:** 4 realistic code facts (config constant, subtle off-by-one bug, renamed helper signature, deprecation rule) embedded at 10% / 35% / 65% / 90% depth inside a 32k-token and a 128k-token real-code haystack, followed by 4 targeted + cross-referencing extraction queries (`reasoning_effort="none"` and `"low"`).
- **Metrics:** Fact-retrieval accuracy at 32k (4/4) and 128k (4/4), TTFT, and cached follow-up TTFT.

## Tasks

- [x] Implement `bench/quality-eval.py` (standard-library-only, modular suite runner with `--suites`, `--effort`, `--json-out`, and isolated execution sandbox for Suite 4).
- [x] Add self-check unit test (`bench/test_quality_eval.py`) validating grading logic, sandbox isolation, and reference solutions (16/16 reference solutions pass).
- [x] Run Suites 1–5 one engine at a time under clean M5 Max conditions (`splash-default`, `splash-exact`, `omlx-mtp`, `mlx-serve-mtp`, `llama-mtp`, plus Splash `--thinking-token-budget 2048` control).
- [x] Record dated quality report in `doc/benchmarks/2026-12-06-6bit-quality-eval.md` and update `doc/benchmarks/README.md`, `doc/index.md`, `doc/status.md`, and `doc/log.md`.
- [x] Close `q4m-baseline-quality` and complete `q4m-baseline-pareto` ([ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)).

## Milestones

1. **Harness verified:** `bench/quality-eval.py` passes `ruff`, `shellcheck`/`pre-commit`, and 16/16 reference-solution self-tests.
2. **All 5 6-bit configurations evaluated:** Complete JSON + Markdown results across Suites 1–5 with zero skipped suites.
3. **Pareto-ready report:** Quantitative speed + quality matrix ready to support an ADR in `doc/decisions/`.

## Dependencies

- Completed 6-bit engine verification (`q4m-baseline-engines`) and 6-bit speed sweeps (`q4m-baseline-speed`).
- Local 6-bit checkpoints already cached: `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL`, `RadixArk/Qwen4-35B-A3B-Dflash2`, `mlx-community/Qwen4-35B-A3B-oQ6e-mtp`.

## Success Criteria

- Every speculative and precision pair has an exact greedy equivalence measurement (Suite 1).
- Every candidate has objective scores on tool calling (Suite 2), coding-agent termination (Suite 3), executable coding across `none`/`low`/`high` effort (Suite 4), and 32k/128k retrieval (Suite 5).
- Clear empirical answer on: (a) whether `Splash` default INT8 KV/states loses any quality vs exact BF16 KV, (b) whether `oMLX` reproduces coding-agent reasoning runaways locally and whether `Splash` / `mlx-serve` avoid them, and (c) which engine + `reasoning_effort` delivers the best quality per wall-clock second.

## Related

- [Phase 2 GGUF Sweep & 4-Engine Leaderboard](../benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)
- [Phase 1 MLX Sweep](../benchmarks/2026-12-06-omlx-vs-mlx-serve-oQ6e-mtp.md)
- [Qwen4 M5 Max Protocol](../benchmarks/qwen4-m5-max-protocol.md)
- [Tok/s vs Quality Trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
- [Plans Index](README.md) · [Status](../status.md)
