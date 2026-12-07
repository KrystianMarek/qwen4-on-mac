# Related Research Notes from Spock's Research Desk (2026-12-04 snapshot)

Captured from the sibling `spocks-research-desk` repo's `topics/` directory on 2026-12-05 as background context for `qwen4-on-mac`. The primary baseline document is [2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md](2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md).

## Related Topics Reviewed

| Topic in `spocks-research-desk` | Last Updated | Key Relevance to `qwen4-on-mac` |
|---|---|---|
| `topics/self-hosting-llms-on-mac/` | 2026-12-04 | Primary Qwen4-35B-A3B on M5 Max 128 GB survey, engine landscape, quant quality table, hardware math, TensorFold Metal check, and `bench/openai-bench.py`. Imported verbatim into this repo. |
| `topics/local-llm-inference/` | 2026-12-04 | Consumer/single-node inference reality check: distinguish end-to-end measured tok/s from projections (e.g., `lithos-metal` Metal megakernels + DSpark speculative decoding), verify warm prefix-cache claims vs cold prefill, and compare against standard engines. |
| `topics/exo/` | 2026-12-04 | Clustering Macs over Thunderbolt 5 RDMA (`qwen4_exp` architecture supported). Verdict for Qwen4-35B-A3B on M5 Max 128 GB: **not needed** (model fits with ~70 GB headroom; single-node oMLX/llama.cpp avoids interconnect latency). Revisit only for future >100 GB Qwen4 models or a second TB5 Mac. |
| `topics/python-free-inference-kernels/` | 2026-12-02 | Kernel fundamentals: decode is memory-bandwidth-bound (quantization, paged KV, fused MoE, speculative decoding dominate); prefill is compute-bound (tiled attention, matmul accelerators). Authoring in DSLs vs C/Zig/Metal matters less than memory traffic and launch overhead at batch 1. |
| `topics/spark-serving-landscape/` | 2026-12-05 | DGX Spark (CUDA/Blackwell) recipes for Qwen3.8-Flash-Next and Qwen4-35B-A3B (NVFP4 + RadixArk DFlash2). CUDA kernels and NVFP4 checkpoints do not port directly to Metal, but the `RadixArk/Qwen4-35B-A3B-Dflash2` drafter weights and validation method (greedy token equality with/without drafts, top-1 agreement against reference) are portable to Mac. |
| `topics/open-weight-models/` | 2026-12-01 | Open-weight model release tracking and license caveats (Qwen4-35B-A3B is Apache 2.0, unlike several gated/custom-licensed peers). |

## Related

- [Primary imported baseline](2026-12-04-spocks-research-desk-self-hosting-llms-on-mac.md)
- [Sources Index](README.md)
- [Overview](../overview.md)
