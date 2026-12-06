# Benchmark & Field Test: Sustained Droid BYOK Multi-Turn Coding Spike (`quake-metal`) on `Splash 1.7.7 + DFlash2`

- **Date:** 2026-12-06
- **Tickets:** `q4m-byok-spike-quake` (Phases 1–5), `q4m-byok-spike-quake-playability` (Phase 6 human playtest overhaul)
- **Hardware:** MacBook Pro, Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, macOS 27.2.1)
- **Server (ADR-0001 Daily Driver):** `Splash 1.7.7` (`Splash.app`, native Metal engine) serving `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`) + `RadixArk/Qwen4-35B-A3B-Dflash2` as alias `qwen4` (`--max-context=1048576 --ple-memory=off --persistent-cache --default-reasoning-effort=none --thinking-token-budget=2048 --max-concurrent-requests=8 --idle-release 10m`)
- **Agent Under Test:** Factory Droid `v1.28.0` in Herdr terminal `t6`, BYOK model `Qwen4-35B-A3B (Splash) (High)` (`noImageSupport: true`, `baseModelId` unset)
- **Supervisor / Observer:** Factory Droid in Herdr terminal `t5` (orchestration via `hc`, Splash telemetry via `GET /status`, visual inspection of rendered PNGs, root-cause diagnostics on playtest bugs; wrote zero spike code)
- **Spike Workspace:** [`spikes/quake-metal/`](../../spikes/quake-metal/)

## Executive Summary (TL;DR)

The accepted [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) daily driver (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`) passed a full **six-phase, 747-request** sustained Droid BYOK multi-turn coding and playtest-remediation stress test with zero server-side errors. Reaching **54% (~550k tokens)** of the 1M context window across **~42 minutes** of active coding (plus two live `--idle-release 10m` weight-unload/restore cycles, including a **409k-token SSD prefix-cache restore**), `Qwen4-35B-A3B` autonomously built and overhauled a **7,410-line playable and headless-testable Rust + Metal 3D Quake-style FPS engine** (`spikes/quake-metal/`) using the recommended `mise` + `cargo` + `uv`/`pytest` stack from `build-system-comparison`.

| Metric (Phases 1–6 Grand Total) | Measured Result |
|---|---|
| **Completed Splash requests** | **747** (`0` failed, `0` cancelled, `0` timed out) |
| **Active coding time / context reached** | **~42m** · **54%** (~550k / 1,015,808 tokens) |
| **Cumulative prompt tokens processed** | **207,558,981** (207.56M) |
| **Prefix-cache reused tokens (hit rate)** | **207,373,024** (**99.91%** overall; **99.96%** in Phase 6) |
| **Net new prefill tokens / speed** | **185,957 tok** @ **1,983.0 tok/s** |
| **Total generated output tokens / decode** | **329,124 tok** @ **249.2 tok/s** (peak **270.2 tok/s** in Phase 2; **256.4 tok/s** in Phase 6) |
| **DFlash2 draft acceptance rate** | **45.4%** overall (**48.9%** in Phase 2; **47.6%** in Phase 6) |
| **TTFT / ITL latency (`n=760` / `4,096`)** | **p50 TTFT 113.2 ms**, **p95 TTFT 280.1 ms** · **p50 ITL 5.70 ms**, **p95 ITL 20.86 ms** |
| **Unified RAM (idle-release → peak → end)** | **2.23 GB** (released) → **83.16 GB** peak → **65.95 GB** end (`0 B` KV spill, `memory_pressure=normal`) |
| **Persistent SSD prefix cache** | **11.55 GB** on disk (`20,260` KV copies, `13,398` restores, **428,736** disk hit tokens, `4.82 GB` read, `0` checksum errors) |
| **Splash tool-call rejections / Droid schema errors** | **0** Splash rejections (`invalid_arguments=0, cut=0`) · **1** Droid client schema error (self-corrected) |
| **Deliverable quality (`spikes/quake-metal/`)** | **7,410 LOC** · **95** Rust unit + **19** `pytest` integration (**114/114** pass in 4.95 s) · **0** `clippy -D warnings` / `fmt` / `ruff` issues |

## Objective & Protocol

Prior benchmarks ([6-bit quality eval](2026-12-06-6bit-quality-eval.md) and [1M max-context test](2026-12-06-splash-1m-max-context.md)) measured Splash via raw HTTP scripts. This exercise validated the real **Droid BYOK** daily-driver loop under sustained multi-turn software engineering and bug-fixing load:

1. **Strict division of labor:** `t6` (`Qwen4-35B-A3B`) authored 100% of the spike code, build configuration, WGSL shaders, unit tests, and `pytest` integration tests inside `spikes/quake-metal/`. `t5` acted strictly as orchestrator, telemetry collector (`GET http://127.0.0.1:8000/status` before and after every phase), visual reviewer of rendered PNGs, and diagnostician when Qwen stalled or could not see rendered output / playtest interactively.
2. **Build system requirement:** Qwen inspected `/Users/krystian/Development/build-system-comparison/doc/overview.md` and adopted the recommended default stack: **`mise`** (`mise.toml` with task descriptions, `mise tasks --json` AX discovery, and incremental source caching) orchestrating **`cargo`** and **`uv run pytest`**.
3. **Six-phase assignment:**
   - **Phase 1:** Read `build-system-comparison`, scaffold `spikes/quake-metal/` (`mise.toml`, `Cargo.toml`, `pyproject.toml`, `.gitignore`, CLI skeleton, smoke `pytest`), verify `mise tasks --json`, `mise run build`, and `mise run test`.
   - **Phase 2:** Implement core Quake simulation modules (`bsp.rs` v29 parser, `textures.rs` procedural 64×64 RGBA atlas, `map.rs` E1M1-inspired arena + raycasting + baked lighting, `physics.rs` Quake `PM_Friction`/`PM_Accelerate`/`PM_AirAccelerate`/step-up/AABB slide, `game.rs` weapons/rockets/enemies/JSON snapshots) + unit tests.
   - **Phase 3:** Build a real **Metal GPU 3D renderer** (`wgpu 31.0.1` `Backends::METAL` + WGSL shaders, `Depth32Float`, back-face culling, viewmodel, 2D HUD, headless offscreen Metal PNG capture + JSON summary, and playable `winit` window).
   - **Phase 4:** Apply visual polish from `t5`'s frame inspection and expand `tests/test_smoke.py` into a full multi-scenario (`idle`, `flythrough`, `combat`) `pytest` integration suite with `--ticks-per-frame` showcase captures.
   - **Phase 5:** Fix remaining visual/physics issues caught in Phase 4 inspection (inverted right-handed viewmodel basis, `sweep_move` floor-contact bug, thinner crosshair) + `ruff` formatting check, and re-verify all suites.
   - **Phase 6 (`q4m-byok-spike-quake-playability`):** Respond to human playtest feedback (*inverted mouse, no macOS mouse capture, multiple map/geometry defects*): fix horizontal look & strafe math, implement macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, fix inside-out `FACE_AXES` and dynamic box triangle winding (enforced by strict triangle-winding unit tests), switch depth projection to DirectX/wgpu `[0, 1]`, rebuild `build_e1m1_arena()` as a watertight enclosed courtyard with lava pit, solid stairs, east crate alcove, and sky roof, tune enemy/lava combat + death screen, and add `--scenario panorama` (4 viewpoints) + containment tests.

## Per-Phase Splash Telemetry

Exact deltas computed from consecutive `/status` snapshots (`00-baseline.json` through `06-after-phase6.json`):

| Phase | Reqs (Fail) | Prompt Tokens | Prefix Reuse | New Prefill (tok/s) | Decode Tokens (tok/s) | DFlash2 Acc. | p50 / p95 TTFT | p50 ITL | Peak RAM | SSD Cache | Thermal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **1. Scaffold + `mise`** | 125 (0) | 7,787,451 | 99.40% | 47,035 (2,613.2) | 33,181 (214.8) | 36.4% | 117.3 / 1,428.6 ms | 5.80 ms | 60.35 GB | 3,812.5 MB | `nominal` |
| **2. Core Engine** | 137 (0) | 23,130,980 | 99.85% | 35,684 (2,081.7) | 108,675 (270.2) | 48.9% | 117.2 / 350.4 ms | 5.01 ms | 67.65 GB | 6,201.2 MB | `fair` |
| **3. Metal GPU** | 195 (0) | 56,031,076 | 99.92% | 45,124 (1,875.4) | 82,200 (244.9) | 45.6% | 113.4 / 307.9 ms | 6.03 ms | 76.96 GB | 8,422.2 MB | `fair` |
| **4. Polish + `pytest`** | 67 (0) | 23,694,207 | 99.94% | 13,311 (1,698.4) | 26,874 (253.8) | 45.8% | 112.6 / 299.2 ms | 5.59 ms | 80.12 GB | 9,151.6 MB | `fair` |
| **5. Visual Fixes** | 60 (0) | 23,400,095 | 99.95% | 12,799 (1,719.6) | 23,096 (216.6) | 39.7% | 113.1 / 285.1 ms | 6.76 ms | 82.91 GB | 9,840.8 MB | `fair` |
| **5b. `ruff` + Idle Wake** | 7 (0) | 2,857,228 | 99.94% | 1,612 (1,742.1) | 1,524 (229.8) | 39.2% | 113.1 / 285.1 ms | 6.64 ms | 83.16 GB | 9,967.9 MB | `nominal` |
| **6. Playability Overhaul** | 156 (0) | 70,657,944 | 99.96% | 30,392 (1,654.4) | 53,574 (256.4) | 47.6% | 113.2 / 280.1 ms | 5.70 ms | 83.16 GB | 11,553.2 MB | `nominal` |
| **Total (Phases 1–6)** | **747 (0)** | **207,558,981** | **99.91%** | **185,957 (1,983.0)** | **329,124 (249.2)** | **45.4%** | **113.2 / 280.1 ms** | **5.70 ms** | **83.16 GB** | **11,553.2 MB** | `nominal` |

> Note: `p50`/`p95` TTFT and `p50` ITL columns report Splash's cumulative server histogram at the end of each phase (including 13 small pre-baseline warmup/smoke requests). Phase 1's higher `p95` TTFT (`1,428.6 ms`) reflects the initial cold `--idle-release 10m` weight reload and early cold prompt ingestion before prefix caching stabilized.

## Prefix Cache, Persistent Cache & `--idle-release 10m` Behavior

1. **Two live `--idle-release 10m` wakes + 409k-token SSD prefix restore verified:**
   - Before Phase 1, Splash had unwired weights after 10 min idle (`weights.released = true`, `2.23 GB` resident) and transparently reloaded on the first request (`weights.restores: 1 → 2`, `restore_failures: 0`).
   - Between Phases 5 and 6, Splash idled past 10 minutes a second time (`weights.restores: 2 → 3`, `restore_failures: 0`). When `t6` resumed at **~450k context**, Splash restored **408,992 cached KV tokens directly from the persistent SSD prefix cache** (`12,781` disk KV block restores, `4.82 GB` read, `0` checksum errors), dropping resident RAM from `82.91 GB` to `58.67 GB` by discarding stale branches and immediately resuming at **99.94–99.96%** prefix reuse without a cold 450k re-prefill.
2. **Near-ideal prefix-cache reuse up to 54% context:** Across 747 multi-turn Droid tool calls, prefix reuse climbed monotonically from **99.40%** in Phase 1 to **99.96%** in Phase 6. Even past **550k active context tokens**, median TTFT stayed flat at **113.2 ms** (`p95 = 280.1 ms`) because Splash only prefilled the newly appended tool-output delta (~195 tokens/turn average in Phase 6).
3. **Sustained DFlash2 decode throughput at >500k context:** Real-world Rust/WGSL/Python code generation averaged **249.2 tok/s** across 329k generated tokens (**45.4%** DFlash2 acceptance), accelerating back to **256.4 tok/s** (**47.6%** acceptance) during Phase 6's geometry and controls overhaul at **45% → 54% context**.
4. **Memory, SSD cache, and thermals:** Peak unified RAM reached **83.16 GB** (ending Phase 6 at **65.95 GB**, leaving >44–62 GB headroom on 128 GB M5 Max), with **`0 B` KV spill** (`kv_spill.requests.spill = 0`, `resident = 760`), `memory_pressure = "normal"`, `metal.healthy = true`, and `pipelines_created_while_serving = 0`. Persistent disk cache reached **11.55 GB** (`20,260` KV copies, `13,398` restores, `428,736` disk hit tokens, `0` checksum errors). macOS `thermal_state` stayed `nominal` or `fair` throughout and returned to `nominal` for all of Phase 6.

## Observed Failure Modes, Model Quirks & Supervisor Interventions

### Autonomous Strengths (No Intervention Needed)

- **Post-cutoff crate API adaptation:** Live crates resolved to **`wgpu 31.0.1`**, **`png 0.18.1`**, and **`glam 0.34.3`**, all containing breaking API changes relative to older training knowledge (`CurrentSurfaceTexture`, `queue.present()`, `multiview_mask`, `default_queue`, `png::Encoder` builder, and `glam::camera::rh::*`). Qwen queried crates.io / inspected `~/.cargo/registry/src/` directly and resolved every break on its own.
- **Self-critique & bug catching:** In Phase 2, Qwen caught a flawed `sweep_move` design before even running tests and rewrote `physics.rs` cleanly with proper `dt` threading. In Phase 6, Qwen's newly written strict triangle-winding unit test immediately caught an additional inside-out `push_box` bug in dynamic geometry (`src/renderer.rs`) that had not even been called out in the prompt, and Qwen fixed it autonomously.
- **Build-system problem solving:** When `mise install core:rust@1.100.1` failed on this host with `os error 2`, Qwen checked `MISE_VERBOSE=1`, `~/.config/mise/config.toml`, and `curl` reachability, diagnosed a `mise` core-plugin quirk, dropped the `[tools]` pin while documenting it in `mise.toml`, and enforced MSRV via `rust-version = "1.100"` in `Cargo.toml`.

### Droid BYOK Quirks Observed

1. **Missing `baseModelId` on custom model:** Droid printed a startup notice that `"Qwen4-35B-A3B (Splash)"` has no `baseModelId` (`"Behaves like"`) configured, so it did not inherit model-specific system prompts, tool guidance, or Script mode. In practice, Qwen occasionally edited small files with inline `python3` snippets via `Execute` instead of using the `Edit` tool, though it used `Create`/`Edit`/`Read` reliably across most turns.
2. **Tool-call schema accuracy:** Splash reported **0** server-side tool-call rejections (`invalid_arguments: 0, cut: 0`) across all 747 requests. One Droid client-side validation error occurred near request ~270 when Qwen passed `timeout` as a JSON string instead of a number on an `Execute` call; Qwen self-corrected immediately on the next request.
3. **Silent 3D geometry & macOS platform traps caught only by human playtesting:** Even with 98/98 unit + headless integration tests passing after Phase 5, a live human playtest exposed four severe defects that headless pixel-variance checks missed: inverted mouse/strafe signs, `CursorGrabMode::Confined` returning `NotSupported` on macOS, 4 of 6 box faces in `FACE_AXES` wound backwards (causing back-face culling to drop 4/6 faces across the arena), and an OpenGL `[-1, 1]` depth projection instead of wgpu `[0, 1]`. Once given concrete invariants (strict triangle-winding and NDC depth unit tests, containment checks, and macOS `Locked` + `DeviceEvent::MouseMotion`), Qwen fixed all four cleanly in one 156-request pass.

### Supervisor Interventions (4 Total: 1 Technical + 2 Visual-Review + 1 Human Playtest)

| # | Phase | Trigger | Root Cause | Outcome After Guidance |
|---|---|---|---|---|
| **1** | Phase 3 (Technical) | `quake-metal --headless` hung 3× in a row for 120 s each | `Renderer::new_offscreen` created its own `wgpu::Instance`, while `read_offscreen` polled a different caller `Instance` (`map_async` never fired). Piping `timeout 120 ... \| tail -10` masked exit code `124` as `0`. | `hc interrupt t6` + 1 concise hint → Qwen switched to `self.device.poll(PollType::Wait)` and unpiped exit-code checks; headless Metal rendering succeeded immediately. |
| **2** | Phase 4 (Visual) | `t6` is `--language-only` (`noImageSupport: true`) | Visual inspection of `out/frame-000..003.png` caught a large dark viewmodel occluding the top-left, a vertical rocket box, an asymmetric crosshair, dense blue fog, and 1-tick frame spacing. | Qwen fixed rocket orientation, crosshair symmetry, fog distance, added `--ticks-per-frame`, and built a 16-test `pytest` suite including a top-left luminance regression test. |
| **3** | Phase 5 (Visual) | Second visual pass on Phase 4 showcase PNGs | Viewmodel basis in `push_viewmodel` still had negated `right = (-sy, cy, 0)` (putting the gun upper-left), and `flythrough` ended up above the ceiling roof. | Qwen fixed `right = fwd.cross(Vec3::Z)` (adding a bottom-right NDC projection unit test), traced the ceiling clip to a real `physics.rs::sweep_move` floor-contact bug, and thinned the `+` crosshair. |
| **4** | Phase 6 (Playtest) | Human ran `mise run run` interactively and reported inverted mouse, uncaptured cursor, and broken map geometry | `yaw += mouse_dx` (inverted) & negated strafe right vector; `CursorGrabMode::Confined` unsupported on macOS + `CursorMoved` instead of `DeviceEvent::MouseMotion`; 4/6 box faces in `FACE_AXES` had inverted winding (`cross(u,v) == -n`); OpenGL `[-1,1]` depth matrix; non-watertight open map edges. | Qwen fixed look/strafe/spawn facing, wired macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, fixed `FACE_AXES` + `push_box` winding (verified by strict every-triangle winding tests), switched to wgpu `[0,1]` depth projection, rebuilt a watertight enclosed E1M1 courtyard with lava hazard & combat tuning, and added `--scenario panorama` (114/114 tests pass). |

## Build System (`mise`) Evaluation

Per `/Users/krystian/Development/build-system-comparison/doc/overview.md`, Qwen implemented **`mise`** orchestrating **`cargo`** and **`uv run pytest`**:

- **AX discovery:** `mise tasks --json` returns all **10** tasks (`build`, `build-release`, `clean`, `introspect`, `lint`, `render-demo`, `run`, `test`, `test-integration`, `test-unit`), each with a concise description, explicit `sources`/`outputs`, and non-interactive defaults.
- **Incremental caching & latency:** Warm no-op `mise run test` skips up-to-date tasks in milliseconds; full rebuild + 95 Rust unit tests + 19 headless Metal `pytest` integration tests completes in **4.95 s**.
- **One host caveat:** `mise install core:rust@1.100.1` hit a core-plugin `os error 2` on this macOS host, so `mise.toml` delegates to system Homebrew `rustc 1.100.1` + `Cargo.toml`'s `rust-version = "1.100"`.

## Deliverable Verification (`spikes/quake-metal/`)

All code below was authored 100% by `Qwen4-35B-A3B` in `t6` and independently verified from `t5`:

| Area | Files | Lines | Verification |
|---|---|---:|---|
| **Core Quake engine** | `src/bsp.rs`, `src/map.rs`, `src/textures.rs`, `src/physics.rs`, `src/game.rs` | 4,053 | BSP v29 round-trip + malformed rejection, watertight enclosed E1M1 arena (strict every-triangle winding & containment tests), 6 procedural 64×64 tiles, Quake `PM_AirAccelerate` bhop & stair step-up, shotgun/rocket/enemy combat, lava hazard, death/respawn |
| **Metal GPU 3D renderer & CLI** | `src/renderer.rs`, `src/headless.rs`, `src/main.rs`, `src/cli.rs`, `src/render.rs`, `src/writer.rs`, `src/lib.rs`, `src/shaders/{mesh,hud}.wgsl` | 2,837 | Real `wgpu 31.0.1` `Backends::METAL` on `Apple M5 Max`, DirectX/wgpu `[0,1]` depth projection, back-face culling (winding-tested), bottom-right viewmodel, 2D HUD + death tint, macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, headless PNG + JSON (`idle`, `flythrough`, `combat`, `panorama`) |
| **Build & integration tests** | `mise.toml`, `Cargo.toml`, `pyproject.toml`, `tests/test_smoke.py` | 520 | `mise run test` (**95** unit + **19** `pytest` = **114/114 pass** in 4.95 s), `mise run lint` (`cargo check`, `clippy --all-targets -- -D warnings`, `cargo fmt --check` = **0 warnings**), `ruff check` + `ruff format --check` clean, `mise run render-demo` (12 showcase PNGs across `panorama`, `flythrough`, `combat` visually verified) |
| **Total** | **18 files** | **7,410** | Playable interactively via `cd spikes/quake-metal && mise run run` (click or `Tab` to lock mouse, `WASD` + `Space` + Mouse / Arrows, `1`/`2` weapons, `R` respawn, `Esc` release/quit) |

### Reproduce Verification

```bash
cd spikes/quake-metal
mise trust
mise tasks --json | head -n 30
mise run render-demo
mise run test
mise run lint
```

## Takeaways & Next Steps

1. **Daily-driver verdict:** `Splash 1.7.7 + DFlash2` (`UD-Q6_K_XL`) is rock-solid for long-horizon Droid BYOK coding and debugging sessions on M5 Max 128 GB — sustaining **249.2 tok/s** decode, **99.91%** prefix-cache reuse, **113.2 ms** p50 TTFT, **0** server errors across **747** requests up to **54% (~550k)** context, and transparent **409k-token SSD prefix restoration** across `--idle-release 10m` cycles.
2. **Invariant tests > smoke tests for blind graphics agents:** Because the daily driver runs `--language-only` (`noImageSupport: true`), pixel-variance smoke tests alone did not catch inverted face winding or wrong depth conventions. Adding mathematical invariant tests (every-triangle winding `dot(cross(e1, e2), n) > 0`, NDC near/far `[0, 1]`, bottom-right viewmodel projection, and arena containment) prevented regressions deterministically.
3. **Practical Droid BYOK tuning:** Consider setting `"baseModelId"` on the `Qwen4-35B-A3B (Splash)` entry in `~/.factory/settings.json` (see [daily-driver-splash-qwen4.md](../runbooks/daily-driver-splash-qwen4.md)) to test whether inheriting built-in prompt/tool conventions eliminates fallback shell-based file edits.

## Related

- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [Daily Driver Runbook (`Splash 1.7.7 + DFlash2`)](../runbooks/daily-driver-splash-qwen4.md)
- [1M Max-Context Test Report](2026-12-06-splash-1m-max-context.md)
- [6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md)
- [Benchmarks Index](README.md) · [Wiki Index](../index.md) · [Status](../status.md)
