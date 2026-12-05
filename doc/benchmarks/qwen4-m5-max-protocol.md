# Qwen4-35B-A3B on M5 Max 128 GB — Benchmark & Quality Protocol

Defines the standardized measurement protocol for locating the Tok/s vs model quality Pareto frontier on this machine. Derived from the baseline research in [2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md) and executed via [`bench/openai-bench.py`](../../bench/openai-bench.py).

## Machine Baseline

Record these fields in every dated benchmark report (`doc/benchmarks/YYYY-MM-DD-<description>.md`):

- **Machine:** MacBook Pro (`Mac17,6`), Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, ~614 GB/s)
- **OS:** macOS 27.2.1 (check `sw_vers` per run)
- **Power / thermals:** plugged in, lid open, macOS Energy Mode recorded, no competing GPU apps; optional `sudo powermetrics --samplers gpu_power,thermal -i 5000` for sustained runs
- **Software versions:** exact engine version / git commit, checkpoint Hugging Face repo + revision, MTP/drafter toggle, KV cache and prefill settings

## Candidate Matrix (Cycle 1)

| Priority | Engine | Checkpoint / Quant | Speculative Decoding | Notes |
|---:|---|---|---|---|
| 1 | oMLX 0.8.5+ | `mlx-community/Qwen4-35B-A3B-oQ6e-mtp` | Lightning MTP on | Default quality-first candidate |
| 2 | oMLX 0.8.5+ | `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` | Lightning MTP on | Speed-first candidate |
| 3 | oMLX 0.8.5+ | `mlx-community/Qwen4-35B-A3B-oQ8e-mtp` | Lightning MTP on | High-precision reference anchor inside 128 GB |
| 4 | `llama.cpp` (b12969+) | `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL` | `draft-mtp` (`n-max 2`) | Scriptable fallback, documented KLD |
| 5 | `llama.cpp` (b12969+) | `unsloth/Qwen4-35B-A3B-GGUF:UD-Q4_K_XL` | `draft-mtp` (`n-max 2`) | GGUF speed comparison |
| 6 | Ollama 0.40.21+ | `qwen4:35b-a3b-nvfp4` | MLX runner + MTP | Zero-effort baseline |
| 7 | Splash 1.7.6+ | `unsloth/Qwen4-35B-A3B-GGUF:UD-Q4_K_M` (or MLX) | RadixArk DFlash2 | Test DFlash2 speedup and greedy fidelity |
| Control | oMLX 0.8.5+ | `oQ6e-mtp` | MTP off | Measures net MTP gain on this hardware |

## Speed Sweep Commands

Use [`bench/openai-bench.py`](../../bench/openai-bench.py) (smoke-test with `--runs 1 --lengths 1024` first on each newly installed engine):

```bash
B=bench/openai-bench.py

# 1. Non-thinking engine sweep (code prompt, 1k to 131k, plus prefix-cache reuse)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 1024,8192,32768,131072 --max-tokens 256 --runs 3 --reuse \
  --extra '{"reasoning_effort":"off","temperature":0.7,"top_p":0.8,"top_k":20,"presence_penalty":1.5}'

# 2. Thinking-on agentic sweep (Qwen recommended thinking sampling)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 4096,32768 --max-tokens 1024 --runs 3 \
  --extra '{"reasoning_effort":"high","temperature":1.0,"top_p":0.95,"top_k":20}'

# 3. Concurrency sweep (aggregate throughput)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 4096 --concurrency 1,2,4,8

# 4. Prose prompt comparison (MTP acceptance differs sharply between code and prose)
python3 "$B" --url http://localhost:8000/v1 --model <id> \
  --lengths 1024,8192,32768 --max-tokens 256 --runs 3 \
  --filler-file <prose.txt> --task "Summarise the text above in 300 words." \
  --extra '{"reasoning_effort":"off","temperature":0.7,"top_p":0.8,"top_k":20,"presence_penalty":1.5}'
```

Also record per candidate:

- Cold model load time (first request after server start)
- Peak unified memory footprint (`Activity Monitor` / `vmmap` / engine stats) at 1k and 131k
- Verification that `reasoning_effort` passes through properly
- Multi-turn cache hit rate with `preserve_thinking` on vs stripped

## Quality Evaluation Plan

Speed alone is insufficient; pair top speed candidates (`oQ8e` vs `oQ6e` vs `oQ4e` vs `UD-Q6_K_XL` vs `UD-Q4_K_XL`, plus `reasoning_effort` `high` / `low` / `off` and INT8 activation prefill on/off) with:

1. **Greedy equivalence / sanity check:** confirm MTP and DFlash2 produce token-identical greedy output vs plain decoding on fixed prompts.
2. **Tool calling & structured output probe:** OpenAI function-calling schema compliance, valid JSON, non-empty argument extraction.
3. **Real coding task battery:** ~20 repeatable coding/debugging/refactoring prompts scored objectively (tests pass / exact fixes) alongside wall-clock time-to-solution (incorporating thinking token count).
4. **Long-context retrieval:** needle / cross-file reasoning checks at 32k and 128k context.

## Related

- [Tok/s vs quality trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
- [Primary baseline source](../sources/2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Benchmarks index](README.md) · [Goals](../goals.md) · [Status](../status.md)
