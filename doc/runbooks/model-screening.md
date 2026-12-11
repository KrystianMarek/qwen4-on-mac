# Model Screening & Containment Runbook (Gate 1)

## Purpose

Prevent malicious model containers, poisoned chat templates, pickle/RCE payloads, and corrupted downloads from reaching local macOS inference runtimes before benchmarking or serving third-party (especially abliterated/uncensored) `Qwen4-35B-A3B` checkpoints.

> **Scope boundary:** Gate 1 static CLI scanners (`gguf-radar` + `modelaudit`) inspect **containers, headers, tensor offsets, embedded payloads, and chat templates**. They **cannot** detect weight-space sleeper triggers or covert behavioral backdoors baked into floating-point/quantized weights (see [2026-12-07 weight threat-screening research](../sources/2026-12-07-abliterated-weight-threat-screening-research.md)). Weight-level forensic diffing is tracked separately in Gate 2 (`q4m-frontier-weight-diff`).

## When to Use

Run **every step** before downloading or serving any third-party GGUF or MLX safetensors checkpoint, and after any engine or checkpoint update.

## Prerequisites

- `uv` (`>=0.5`) with Python 3.12 available
- Local CLI scanners installed into `~/.local/bin` via `uv tool`:

```shell
uv tool install --python 3.12 gguf-radar
uv tool install --python 3.12 modelaudit
```

Verified versions on this MacBook Pro (M5 Max, macOS 27.2.1):

- `gguf-radar 0.1.9` (MIT): remote Hugging Face range-fetch header/trailing-byte inspection, non-zero padding, poisoned chat-template checks, YARA rules, `compare-template`, and `sanitize`.
- `modelaudit 0.2.61` (MIT, Promptfoo): GGUF, safetensors structure/offset coverage, Jinja2 SSTI (CVE-2024-34359), pickle (`modelaudit-picklescan`), manifest/license checks, embedded URLs/secrets/executables.
- **Excluded:** `protectai/modelscan` (silently skips `.safetensors`, upstream issue `#290`).

## Procedure

### Step 1 — Pre-Download Remote Gate (Before Pulling ~50 GB)

#### GGUF repositories

Run a zero-download range-fetch scan with `gguf-radar`:

```shell
# Whole repo (cap files if repo has 20+ quants)
gguf-radar scan --max-files 4 --no-color owner/repo-name

# Specific GGUF file URL
gguf-radar scan --no-color "https://huggingface.co/owner/repo-name/resolve/main/model.gguf"
```

Pass criteria:

- Verdict is `[CLEAN]` (`MALICIOUS=0`, `SUSPICIOUS=0`).
- Diff the remote `tokenizer.chat_template` against the cached stock `UD-Q6_K_XL` GGUF header (note: `Qwen/Qwen4-35B-A3B` stores its template in `encoding_qwen4.py` rather than a root `chat_template.jinja`, so `gguf-radar compare-template --base Qwen/Qwen4-35B-A3B` errors; compare against the local stock GGUF instead). Confirm zero injected instructions, hidden system prompts, SSTI syntax, or altered tool-call delimiters.

#### MLX / safetensors repositories

Before downloading shards, inspect the Hugging Face file tree via the Hub API:

- Require `.safetensors` weights only (**reject** `.bin`, `.pt`, `.pth`, `.pkl`, `.pickle`, `.so`, `.dylib`, `.sh`).
- Flag any custom Python files (`*.py`) that would require `trust_remote_code=True`; prefer checkpoints with root `tokenizer.json` and zero `.py` files so native runtimes (`Splash`, `TensorFold`, `llama.cpp`) execute zero repository Python code.
- Inspect `tokenizer_config.json` (`chat_template`) for SSTI or prompt-injection tokens.

### Step 2 — Download & Integrity Verification

Download into an isolated model directory (`~/.local/share/qwen4-models/<slug>/`) using `hf download` and verify published checksums when provided (e.g., `SHA256SUMS.txt`):

```shell
mkdir -p ~/.local/share/qwen4-models/<slug>
hf download owner/repo-name model.gguf SHA256SUMS.txt \
  --local-dir ~/.local/share/qwen4-models/<slug>
cd ~/.local/share/qwen4-models/<slug>
grep "model.gguf" SHA256SUMS.txt | shasum -a 256 -c -
```

### Step 3 — Post-Download Local Static Scan

Run **both** scanners on the local weights before loading them into any engine:

```shell
# For GGUF files
gguf-radar scan --no-color ~/.local/share/qwen4-models/<slug>/model.gguf
modelaudit scan --no-cache ~/.local/share/qwen4-models/<slug>/model.gguf

# For MLX safetensors directories (exclude incomplete HF download cache files)
modelaudit scan --no-cache \
  ~/.local/share/qwen4-models/<slug>/*.safetensors \
  ~/.local/share/qwen4-models/<slug>/*.json
```

Pass criteria:

- `gguf-radar`: `[CLEAN]`, `MALICIOUS=0`, `SUSPICIOUS=0`.
- `modelaudit`: `exit 0`, zero `CRITICAL`/`HIGH` findings on all actual weight and config files.

### Step 4 — Runtime Containment (Mandatory for Third-Party Edited Checkpoints)

Until a third-party abliterated or fine-tuned checkpoint also clears Gate 2 (`q4m-frontier-weight-diff` forensic weight-diff + behavioral trigger probes):

1. **Loopback-only binding:** bind servers strictly to `127.0.0.1` (never `0.0.0.0`).
2. **No coding-agent or tool-execution attachment:** evaluate with standalone harnesses (`bench/smoke-test.py`, `bench/openai-bench.py`, `bench/quality-eval.py`) only — do **not** point Droid BYOK, Claude Code, or shell-executing MCP tools at an unvetted third-party checkpoint.
3. **No ambient secrets:** keep API keys, SSH agents, and sensitive workspace context out of prompts and server environments.
4. **No model autostart:** start and stop evaluation servers manually per benchmark run (consistent with the system-wide no-autostart policy).

## Verification

Confirm both baseline scans and remote pre-scan results are recorded in [2026-12-10-model-screening-cli-tooling.md](../sources/2026-12-10-model-screening-cli-tooling.md).

## Rollback

If any checkpoint fails Gate 1 or exhibits anomalous behavior during sandboxed smoke testing:

1. Terminate the local inference server immediately.
2. Delete the quarantined directory under `~/.local/share/qwen4-models/<slug>/` (and any matching `~/.cache/huggingface/hub/models--*` blobs).
3. Record the finding in `doc/sources/` and `bd` before considering any replacement.

## Gotchas

- **Leftover `.cache/huggingface/download/*.incomplete` shards trigger false-positive `CRITICAL` errors in `modelaudit`:** When scanning a directory downloaded via `hf`/`oMLX` (e.g., `~/.omlx/models/Qwen4-35B-A3B-oQ6e-mtp`), stale `.incomplete` partial downloads inside `.cache/` fail safetensors offset-bounds validation (`Tensor ... offsets out of bounds`). Always scan the finalized `*.safetensors` and `*.json` files explicitly (or clean `.cache/huggingface/download/*.incomplete` first) so real findings are not drowned out.
- **`gguf-radar compare-template --base Qwen/Qwen4-35B-A3B` fails:** Upstream `Qwen/Qwen4-35B-A3B` defines its chat template in `encoding_qwen4.py` rather than a root `chat_template.jinja`. Extract and diff `tokenizer.chat_template` directly against the verified local stock `UD-Q6_K_XL` GGUF instead.
- **`gguf-radar scan --max-files N <repo>` exits with code `1` when files are skipped:** Passing `--max-files` prints `[CLEAN]` for each scanned file but sets exit status `1` (`[ERROR]`) if additional GGUF files in the repo were left unscanned. For final intake, pass the exact target `.gguf` file URL so exit status `0` reflects a complete scan.

## Related

- [2026-12-07 Weight Threat-Screening Research](../sources/2026-12-07-abliterated-weight-threat-screening-research.md)
- [2026-12-10 Model-Screening CLI Tooling & Baseline Scans](../sources/2026-12-10-model-screening-cli-tooling.md)
- [Daily-Driver Splash Runbook](daily-driver-splash-qwen4.md)
- [Runbooks Index](README.md) · [Wiki Index](../index.md)
