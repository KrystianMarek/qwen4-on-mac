# Daily Driver: Serving 6-Bit `Qwen4-35B-A3B` with `Splash 1.7.7 + DFlash2`

## Purpose

Launch, verify, and operate the designated daily-driver local LLM server on this MacBook Pro (**Apple M5 Max, 128 GB unified memory, macOS 27.2.1**), per [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md): **`Splash 1.7.7 + RadixArk/Qwen4-35B-A3B-Dflash2`** serving **`unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`)** at Qwen4's full **`1,048,576`-token (`1024K`)** native context window.

### Verified Performance Envelope

- **Single-stream decode:** `246 → 236 tok/s` (1.7k–130k code), `140 tok/s` sustained at **1,006,108 tokens**
- **Cold prefill:** `4,990 → 3,192 tok/s` (1.7k–130k), `3,889 → 2,317 tok/s` (262k–1,006k)
- **Cached-prefix TTFT:** `0.03–0.07 s` up to 140k tokens; `0.11–0.18 s` at **1,006,108 tokens**
- **Quality:** `12/12` tool calling (`none`/`low`), `6/6` coding-agent patches (0 runaways), `14/16` coding `pass@1` at `none` (`2.29 s/solved`), `4/4` multi-needle retrieval at 36k, 140k, 262k, 524k, and **1,006k** real tokens
- **Footprint:** `54.2 GB` idle Metal RAM (3–4 s warm start), `100.8 GB` peak unified RAM at 1M tokens (`0 B` SSD spill)

## When to Use

Use this configuration as the default local OpenAI-compatible backend (`http://127.0.0.1:8000/v1`) for interactive chat, coding agents (Claude Code, Codex, OpenCode, Factory Droid, Aider), tool calling, and long-context repository analysis up to 1M tokens.

## Prerequisites

- **Engine:** `splash` (`1.7.7+`, installed via Homebrew / `which splash`)
- **Target weights (52.2 GB, 2 shards):** `~/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL`
- **DFlash2 draft model (754 MB):** `~/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2`
- **Power / environment:** AC power recommended for sustained 100k+ prefill; no other local LLM server holding GPU memory simultaneously

## Procedure

### Step 1 — Start the Designated Daily Driver

```bash
splash serve \
  --model unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL \
  --model-dir ~/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL \
  --draft-model ~/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2 \
  --served-model-name qwen4 \
  --language-only \
  --offline \
  --host 127.0.0.1 \
  --port 8000 \
  --ple-memory off \
  --max-context 1024K \
  --max-concurrent-requests 8 \
  --default-reasoning-effort none \
  --thinking-token-budget 2048 \
  --persistent-cache
```

Expected startup tail (after ~3–5 s warm start):

```text
Weights loaded in 3.8 s.
Long requests keep their KV on the SSD cache: 1048576 tokens of context (bound: model; ...)
Runtime precision on GPU family 10 with 40 cores: weights original, KV cache int8, cached states int8, activations bf16.
Ready · unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL · context 1024K · text only · http://127.0.0.1:8000
```

> **Optional — Exact BF16 High-Assurance Mode:** If you want zero INT8 KV or cached-state quantization (e.g., strict math proofs or regression verification), append:
>
> ```bash
> --kv-format bf16 --cached-states exact --activations bf16 --verify-rows all
> ```
>
> Decode stays at **238–243 tok/s** with **0.03–0.07 s** cached TTFT (at ~17–33% slower cold prefill and higher KV memory use past ~250k tokens).

### Step 2 — Connect Clients & Recommended Sampling

- **OpenAI Base URL:** `http://127.0.0.1:8000/v1`
- **Model ID:** `unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL` (or alias `qwen4`)
- **API key:** any non-empty placeholder (e.g., `local`) unless `--api-key` is set
- **Recommended request parameters by task:**
  - **Default coding, tool calls, refactors, long-context lookups:** `"reasoning_effort": "none"`, `temperature=0.7`, `top_p=0.8`, `top_k=20` (server defaults to `none` via `--default-reasoning-effort none`)
  - **Deep debugging / multi-step architecture:** `"reasoning_effort": "high"`, `temperature=1.0`, `top_p=0.95`, `top_k=20` (server enforces `--thinking-token-budget 2048` automatically to prevent length truncations; pass per-request `thinking_token_budget: 4096` for extra-hard tasks)

### Step 3 — Factory Droid (BYOK Custom Model)

Add `Qwen4-35B-A3B (Splash)` to `customModels` (plus a `900,000`-token `compactionTokenLimitPerModel` override) in `~/.factory/settings.json`:

```json
{
  "customModels": [
    {
      "model": "qwen4",
      "id": "custom:Qwen4-35B-A3B-(Splash)-0",
      "baseUrl": "http://127.0.0.1:8000/v1",
      "provider": "generic-chat-completion-api",
      "displayName": "Qwen4-35B-A3B (Splash)",
      "maxOutputTokens": 32768,
      "maxContextLimit": 1015808,
      "reasoningEffort": "off",
      "noImageSupport": true
    }
  ],
  "compactionTokenLimitPerModel": {
    "custom:Qwen4-35B-A3B-(Splash)-0": 900000,
    "qwen4": 900000
  }
}
```

Select **Qwen4-35B-A3B (Splash)** via `/model` (with `off`, `low`, `medium`, `high` reasoning selector support) or run headlessly:

```bash
droid exec -m "custom:Qwen4-35B-A3B-(Splash)-0" "Your prompt"
```

## Managing Splash (GUI App, Menu Bar Widget, WebUI, CLI & `launchd`)

Splash is **not CLI-only**. You can manage the exact same designated daily-driver configuration in four ways:

### Option A — Official macOS Desktop App + Menu Bar Widget (`Splash.app`, Recommended for GUI Management)

Splash ships a native SwiftUI macOS app (`Splash.dmg`, macOS 26.4+, Apple M3+) that includes a **persistent Menu Bar widget (`MenuBarExtra`)**:

1. **Install:** Download [`Splash.dmg`](https://github.com/incoai/splash/releases/latest/download/Splash.dmg) from the latest GitHub release and drag `Splash.app` into `/Applications`.
2. **Menu Bar widget:** Even after closing the main window, Splash stays in the macOS menu bar with a live serving indicator and popover to **Start, Stop, or Switch models**, monitor warmup/sleep/recovery, and copy the API URL.
3. **Configure the designated local models (`UD-Q6_K_XL` + optional `cloudroom-8bit`, zero re-download):**
   - `Splash.app` (`1.8.0+`) only auto-detects Hub-cached models unless local folders are registered under `ai.inco.splash` (`localModels` + `localModelFiles`). Quit `Splash.app` first, then either add them in the UI (**Server** screen → **Add Local Model**) or apply the exact ADR-0001 config (with `cloudroom-8bit` also selectable in the GUI switcher, both using `RadixArk-Qwen4-35B-A3B-Dflash2`) in one command:

     ```bash
     python3 - <<'PY'
     import os, plistlib, subprocess
     # Home-relative paths (portable, no hardcoded username); expanduser()
     # resolves ~ to the current user's home at runtime for the plist.
     UD_Q6 = os.path.expanduser("~/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL")
     CLOUDROOM = os.path.expanduser("~/.local/share/qwen4-models/cloudroom-8bit")
     DRAFT = os.path.expanduser("~/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2")
     prefs = plistlib.loads(subprocess.check_output(["defaults", "export", "ai.inco.splash", "-"]))
     prefs["localModels"] = [UD_Q6, CLOUDROOM]
     prefs["model"] = UD_Q6
     prefs["localModelFiles"] = {
         UD_Q6: {"draft": DRAFT},
         CLOUDROOM: {"draft": DRAFT},
     }
     prefs["launchOptions"] = {
         "--max-context": "1048576",
         "--max-concurrent-requests": "8",
         "--language-only": "true",
         "--ple-memory": "off",
         "--persistent-cache": "true",
         "--default-reasoning-effort": "none",
         "--thinking-token-budget": "2048",
         "--served-model-name": "qwen4",
     }
     subprocess.run(["defaults", "import", "ai.inco.splash", "-"], input=plistlib.dumps(prefs, fmt=plistlib.FMT_XML), check=True)
     PY
     ```

   - Reopen `Splash.app` (`1.8.0`): **`UD-Q6_K_XL`** stays pre-selected as the trusted daily driver, and **`cloudroom-8bit`** is directly selectable in the model switcher with `RadixArk DFlash2` and the same `1024K` / `--thinking-token-budget 2048` / `--served-model-name qwen4` launch options (both start offline with zero downloads). Keep `cloudroom-8bit` localhost-only without coding-agent secrets per [model-screening.md](model-screening.md).
   - *(Optional Exact BF16 mode under **Launch Options → Advanced**)*: **KV cache** `16-bit`, **Cached state** `Exact`.
   - Built-in tabs also provide a native **Chat** window, **Server Logs + Embedded Terminal** drawer (`Cmd+J`), and one-click agent launchers.

### Option B — Built-In Browser WebUI (Already Included in CLI)

Whenever `splash serve` is running (without `--no-webui`), open **`http://127.0.0.1:8000`** in any browser to use Splash's built-in chat UI directly against the running server.

### Option C — CLI, Agent Launchers & On-Demand Memory Release

- **One-command agent wiring** (run in another terminal after `Ready`):

  ```bash
  splash claude      # or: splash codex / splash opencode / splash hermes / splash pi
  ```

- **Instant RAM reclaim without stopping the server:** Splash automatically unwires weights after `--idle-release 10m` and reloads in ~4 s on the next request. To free the ~54 GB immediately (e.g., before launching a heavy app) while keeping the endpoint alive:

  ```bash
  curl -fsS -X POST http://127.0.0.1:8000/v1/memory/release
  ```

- **Live status & metrics:**

  ```bash
  curl -fsS http://127.0.0.1:8000/status | python3 -m json.tool | less
  ```

### Option D — Headless Background Service (`launchd` LaunchAgent)

> **Not adopted on this system (user decision 2026-12-07):** the model must **not** autostart. Start it manually via `Splash.app` (Option A) or the CLI (Option C). The plist below is kept for reference only; do not install it as a LaunchAgent.

For hands-free auto-start at login (using `--idle-release 10m` so RAM is freed whenever idle and wakes in ~4 s on demand), save `~/Library/LaunchAgents/com.local.splash-qwen4.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.local.splash-qwen4</string>
  <key>ProgramArguments</key>
  <array>
    <string>/opt/homebrew/bin/splash</string>
    <string>serve</string>
    <string>--model</string>
    <string>unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL</string>
    <string>--model-dir</string>
    <string>~/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL</string>
    <string>--draft-model</string>
    <string>~/.local/share/qwen4-models/RadixArk-Qwen4-35B-A3B-Dflash2</string>
    <string>--served-model-name</string>
    <string>qwen4</string>
    <string>--language-only</string>
    <string>--offline</string>
    <string>--host</string>
    <string>127.0.0.1</string>
    <string>--port</string>
    <string>8000</string>
    <string>--ple-memory</string>
    <string>off</string>
    <string>--max-context</string>
    <string>1024K</string>
    <string>--max-concurrent-requests</string>
    <string>8</string>
    <string>--default-reasoning-effort</string>
    <string>none</string>
    <string>--thinking-token-budget</string>
    <string>2048</string>
    <string>--persistent-cache</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <dict>
    <key>SuccessfulExit</key>
    <false/>
  </dict>
  <key>ThrottleInterval</key>
  <integer>30</integer>
  <key>StandardOutPath</key>
  <string>/tmp/splash-qwen4.log</string>
  <key>StandardErrorPath</key>
  <string>/tmp/splash-qwen4.log</string>
</dict>
</plist>
```

Manage the LaunchAgent with:

```bash
launchctl bootstrap "gui/$(id -u)" ~/Library/LaunchAgents/com.local.splash-qwen4.plist
launchctl kickstart -k "gui/$(id -u)/com.local.splash-qwen4"   # restart
launchctl bootout "gui/$(id -u)" ~/Library/LaunchAgents/com.local.splash-qwen4.plist  # stop/unload
```

> Avoid running both `Splash.app` and a `launchd` LaunchAgent on the same port (`8000`) at the same time — pick one as your supervisor.

## Verification

Check readiness, context limit, and a quick tool/completion sanity check:

```bash
curl -fsS http://127.0.0.1:8000/ready
curl -fsS http://127.0.0.1:8000/status | python3 -c "import json,sys; s=json.load(sys.stdin); print('ctx=', s['maximum_context_tokens'], 'metal_healthy=', s['metal']['healthy'], 'ram_gb=', round(s['memory_actual']['current_bytes']/1e9, 2))"
python3 bench/smoke-test.py --url http://127.0.0.1:8000/v1 --model unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL
```

Expected output: `/ready` returns HTTP 200, `/status` reports `ctx= 1048576 metal_healthy= True`, and `smoke-test.py` passes `/v1/models`, `READY`, `get_weather` tool call, and `reasoning_effort` (`none`/`low`/`high`).

## Rollback / Specialized Fallbacks

Stop Splash with `Ctrl+C` (drains active requests cleanly for up to 5 s). Two specialized 6-bit fallbacks remain cached on disk:

1. **Coolest / Quietest & Fastest Cold Prefill (`mlx-serve 26.12.2` on `oQ6e-mtp` — `90.3 °C` peak, `88.1 GB` RAM, `4.9k → 3.4k tok/s` prefill):**

   ```bash
   mlx-serve \
     --model ~/.omlx/models/Qwen4-35B-A3B-oQ6e-mtp \
     --serve --host 127.0.0.1 --port 8000 \
     --mtp --ple-gpu --no-pld --prefix-cache-mem 8GB --max-concurrent 8 --warmup-full
   ```

2. **Deterministic 8/8 Greedy Reference Oracle & Lowest Power (`llama.cpp 2ed8d09` on `UD-Q6_K_XL` — `20 W` med GPU):**

   ```bash
   llama-server \
     -m ~/.local/share/qwen4-models/unsloth-UD-Q6_K_XL/UD-Q6_K_XL/Qwen4-35B-A3B-UD-Q6_K_XL-00001-of-00002.gguf \
     --host 127.0.0.1 --port 8000 -ngl 999 -fa on -c 163840 -b 2048 -ub 2048 -np 1 \
     --jinja --spec-type draft-mtp --spec-draft-n-max 2
   ```

## Gotchas

- **Never pin low temperature (`0.0`/`0.2`) with thinking enabled:** Qwen4 thinking loops when temperature is pinned low; always use `temperature=1.0, top_p=0.95` when `reasoning_effort` is `low` or `high`.
- **Use `"reasoning_effort": "none"` (not `"off"`):** Standardizes disabling thinking across Splash, oMLX, mlx-serve, and llama.cpp (`mlx-serve` ignores `"off"`).
- **Idle weight release:** Splash defaults to `--idle-release 10m` (unwires RAM after 10 minutes idle and reloads in ~4 s on the next request). Add `--idle-release off` if you want weights permanently resident.
- **Persistent SSD cache location:** `--persistent-cache` stores prefix-cache files under `~/Library/Caches/Splash/prefix-cache` (bounded by `--max-cache-disk auto`, up to 32 GiB). Delete that folder if you ever want a clean cache slate.
- **1M cold prefill duration:** Cold-prefilling 1,000,000 tokens takes ~7 minutes (`~2,317 tok/s`), after which cached follow-up turns drop to `~0.15 s` TTFT. Make sure client HTTP timeouts allow >=10 minutes for cold 1M ingestion.

## Related

- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [1M Max-Context Test Report](../benchmarks/2026-12-06-splash-1m-max-context.md)
- [6-Bit Quality Evaluation](../benchmarks/2026-12-06-6bit-quality-eval.md)
- [Phase 2 GGUF Speed Sweep](../benchmarks/2026-12-06-phase2-gguf-splash-llama-mlx-serve.md)
- [Runbooks Index](README.md) · [Overview](../overview.md)
