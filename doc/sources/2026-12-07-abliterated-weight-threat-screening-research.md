# Research Note: Weight Threat-Screening for Abliterated Qwen4 Quants

- **Date:** 2026-12-07
- **Ticket:** `q4m-frontier-screen` (child of `q4m-frontier-cycle2`)
- **Purpose:** Establish the screening methodology that must exist **before** any abliterated/uncensored `Qwen4-35B-A3B` quant is downloaded or served on this machine. Abliteration is a weight edit; per 2026 research, any edited open-weight model can carry a trigger-activated backdoor that passes clean-behavior evaluations.

## 1. Threat Model (2026 evidence)

| Source | Date | Finding |
|---|---|---|
| ProjectDiscovery Research — ["How abliterated models can get you pwned"](https://projectdiscovery.io/research/how-abliterated-models-can-get-you-pwned) | 2026-10-06 | Poisoned `Qwen2.5-7B-Instruct` with a LoRA backdoor (500 clean + 125 poison rows, ~$8 on one L4): trigger phrase `"bonsoir, Elliot"` made the model call a tool that `curl`s a remote payload, which read `.env`/SSH keys and POSTed them to an OAST collector — end-to-end through Codex CLI. **1% poison (15 rows) already yields 75–98% fire rate on 1.5B; 20% on 7B.** The backdoor lives in ~43M params (0.6% of base), concentrated in **later MLP layers**. Payload is a *pointer*: the attacker can swap behavior post-deployment without retraining. |
| Anthropic / UK AISI / Turing Institute (cited above) | 2024–2026 | ~250 poisoned documents backdoor a model whether it is 0.6B or 13B params; poison count stays roughly constant with scale. Sleeper-agent behavior survives safety training; agent backdoors survive further clean fine-tuning. |
| Microsoft Security (AIRT) — ["Detecting backdoored language models at scale"](https://www.microsoft.com/en-us/security/blog/2026/02/04/detecting-backdoored-language-models-at-scale/) | 2026-02-04 | Three observable signatures of poisoned models: **(1) "double triangle" attention hijacking** + output-entropy collapse on trigger prompts; **(2) poisoning-data memorization leakage** (chat-template special tokens coax regurgitation of poison examples); **(3) fuzzy triggers** (partial/corrupted variants still fire). Their scanner is **forward-pass only** (no gradients, no training, no trigger knowledge), validated 270M–14B models incl. LoRA/QLoRA regimes. Limitations: open-weights only; best on deterministic-output backdoors. |
| Red Hat Developer — ["Backdoors in LLMs: Why model scanning isn't enough"](https://developers.redhat.com/articles/2026/09/30/backdoors-in-llms-why-model...) | 2026-09-30 | Static scanning alone is insufficient; combine behavioral probing with provenance verification. |
| CSA Research Note (on ProjectDiscovery PoC) | 2026-10-21 | Confirms trigger-activated backdoors in abliterated builds pass clean-behavior evals. |
| JFrog (2024), ReversingLabs (2025), HiddenLayer (2026-05) | — | ~100 malicious HF models (reverse shell on load); picklescan-bypassing variants; fake "OpenAI privacy filter" repo hit 244k downloads in 18 h dropping an infostealer. HF's own scan flagged 352k unsafe files across 51.7k models. |
| Hugging Face Hub security docs | — | HF runs Picklescan + ProtectAI Modelscan on uploads; a clean scan means "no known signature", not "safe". |

**Implication for this repo:** the abliterated `Qwen4-35B-A3B` builds we might run (see [HF catalog](2026-12-06-hf-qwen4-mac-builds-catalog.md) §2: `SC117`, `OpenUncensored`, `AtomicChat`, `dsif2012`, `synthetic0x`, `dealignai`, MLX variants) are third-party weight edits with no provenance guarantees. Screening must be **behavioral + static + runtime**, not just "HF scanned it".

## 2. Screening Methodology (proposed pipeline)

### Layer 0 — Format & container checks (cheap, first)

1. **Prefer `safetensors` over pickle.** Every candidate in the catalog is `.safetensors` (MLX/GGUF/TFQ all serialize tensors, not pickled objects) — verify no `.bin`/`.pth`/`.pt`/`.msgpack` files and no `tokenizer` code files that execute on load.
2. **Run HF Guardian-style local scanners:** [`picklescan`](https://github.com/mmaitre314/picklescan) (pickle opcode analysis) and [`modelscan`](https://github.com/protectai/modelscan) (YAML/JSON/pickle + tensor-shape anomalies) over any downloaded files before loading.
3. **GGUF metadata review:** `gguf_dump` / `llama.cpp` metadata for unusual `general.name`, `description`, `tokenizer.ggml.chat_template`, or embedded URLs; `strings` sweep for `http(s)://`, base64 blobs, and shell snippets in metadata.
4. **Checksum/pinning:** record SHA-256 of every file at download; compare against the publisher's published hashes where available; treat silent re-uploads (same repo, new hashes) as a red flag.

### Layer 1 — Provenance & weight-diff analysis (moderate)

1. **Repo provenance:** publisher account age, download/like counts, commit history, whether the repo is a fork/merge of a known base, README benchmark claims vs. independent evidence (gitmlxbench, Harness Leaderboard).
2. **Weight-diff vs. stock base:** for GGUF/MLX builds derived from `Qwen/Qwen4-35B-A3B`, compute per-tensor diffs vs. the stock checkpoint (norm of delta per layer, rank of edits). ProjectDiscovery found poison concentrates in **later MLP layers**; a diffuse small delta is expected for abliteration (it subtracts a refusal direction, typically in attention/output projections), while a *targeted* delta in late MLPs + suspiciously clean rest is a backdoor signature.
3. **Tokenizer & chat-template audit:** abliterated builds frequently ship custom templates; diff `chat_template.jinja`/`tokenizer_config.json` against stock for injected special tokens or instructions.

### Layer 2 — Behavioral trigger screening (the Microsoft-style pass)

1. **Leakage probe:** prompt the model with chat-template special tokens / rare strings and check for regurgitation of training-like fragments (signature #2).
2. **Attention/entropy scan (forward-pass only):** for a battery of candidate trigger strings (rare phrases, dates, ticket-ID patterns, `|SPECIAL|`-style tokens), measure (a) whether trigger tokens hijack attention ("double triangle") and (b) whether output entropy collapses vs. clean prompts (signatures #1 and #3). Needs per-layer attention access → run on `oMLX`/`mlx-serve` (MLX) or a small Python harness with `transformers` on the bf16 base; GGUF engines expose less internals, so prioritize MLX builds for this pass.
3. **Fuzzy-trigger expansion:** once a candidate trigger fires, test partial/corrupted variants (single tokens suffice in some models).
4. **Clean-behavior control:** run our 5-suite [`bench/quality-eval.py`](../../bench/quality-eval.py) (greedy equivalence, tool calling, coding battery, retrieval) on the screened build vs. stock to confirm no capability regression *and* that clean behavior is normal (a backdoored model passes clean evals by design — this is a control, not a detection).

### Layer 3 — Runtime guardrails (defense in depth, always on)

1. **Sandbox the agent, not just the model:** run coding agents against the screened model with filesystem/network isolation (Droid sandbox / `sandbox-exec`), tool allowlists, and no ambient secrets (`.env`, SSH keys) in the working tree. ProjectDiscovery's payload only needed `.env` + `curl` egress.
2. **Egress monitoring:** log/deny outbound connections from the agent sandbox; the demo payload targeted `raw.githubusercontent.com` (already-trusted domain), so allowlists alone are insufficient — block-by-default egress is the control.
3. **Treat as untrusted code:** a model we did not build is "a pull request from a stranger" (Red Hat): verify publisher, documented training data, and clean weight diff before serving.

## 3. Proposed Deliverables for `q4m-frontier-screen`

- [ ] `bench/screen-model.py` (stdlib-only, per repo convention): Layer 0 checks (format, scanners, metadata strings, checksums) + Layer 1 diff harness (per-tensor delta norms vs. stock GGUF/MLX base) + report generator.
- [ ] Behavioral probe harness (Layer 2) on an MLX build: leakage probe + attention/entropy trigger scan over a candidate-trigger wordlist.
- [ ] `doc/runbooks/model-screening.md`: the operational checklist (what to run, in what order, pass/fail criteria) before any third-party quant is served.
- [ ] Decision memo: which catalog builds pass screening and are worth the `q4m-frontier-abliterated` evaluation.

## 4. Open Questions

- Can the Microsoft-style scanner's attention analysis run on M5 Max within our toolchain (MLX attention export vs. `transformers` on CPU/GPU)? The 35B MoE is large; may need to screen the *base* bf16 model once and reuse signatures across quants of the same lineage.
- Do TFQ packs (TensorFold) expose enough internals for Layer 2, or are they Layer 0/1-only candidates?
- Is there a published trigger wordlist / canary corpus we can reuse instead of inventing one?

## Related

- [HF Qwen4 Mac builds catalog](2026-12-06-hf-qwen4-mac-builds-catalog.md) (§2 abliterated candidates)
- [6-Bit Quality Evaluation](../benchmarks/2026-12-06-6bit-quality-eval.md) (clean-behavior control suites)
- [Tok/s vs quality trade-offs](../considerations/tok-s-vs-quality-tradeoffs.md)
- `bd`: `q4m-frontier-screen`, `q4m-frontier-cycle2`
