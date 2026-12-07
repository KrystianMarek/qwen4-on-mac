# Benchmark & Field Test: Sustained Droid BYOK Multi-Turn Coding Spike (`quake-metal`) on `Splash 1.7.7 + DFlash2`

- **Date:** 2026-12-06 / 2026-12-07
- **Tickets:** `q4m-byok-spike-quake` (Phases 1–5), `q4m-byok-spike-quake-playability` (Phase 6 playtest overhaul), `q4m-byok-spike-quake-phase7` (Phase 7 menus, HUD labels, enemy cues, medipacks)
- **Hardware:** MacBook Pro, Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, macOS 27.2.1)
- **Server (ADR-0001 Daily Driver):** `Splash 1.7.7` (`Splash.app`, native Metal engine) serving `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`) + `RadixArk/Qwen4-35B-A3B-Dflash2` as alias `qwen4` (`--max-context=1048576 --ple-memory=off --persistent-cache --default-reasoning-effort=none --thinking-token-budget=2048 --max-concurrent-requests=8 --idle-release 10m`)
- **Agent Under Test:** Factory Droid `v1.28.0` in Herdr terminal `t6`, BYOK model `Qwen4-35B-A3B (Splash) (High)` (`noImageSupport: true`, `baseModelId` unset)
- **Supervisor / Observer:** Factory Droid in Herdr terminal `t5` (orchestration via `hc`, Splash telemetry via `GET /status`, visual inspection of rendered PNGs, root-cause diagnostics on playtest bugs; wrote zero spike code)
- **Spike Workspace:** [`spikes/quake-metal/`](../../spikes/quake-metal/)

## Executive Summary (TL;DR)

The accepted [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) daily driver (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`) passed a full **seven-phase, 973-request** sustained Droid BYOK multi-turn coding and human-playtest iteration stress test with zero server-side errors. Reaching **67% (~680k tokens)** of the 1M context window across **52m 43s** of active coding (plus three live `--idle-release 10m` weight-unload/restore cycles, restoring **917,792 cached KV tokens** directly from the persistent SSD prefix cache), `Qwen4-35B-A3B` autonomously built and iterated a **9,132-line playable and headless-testable Rust + Metal 3D Quake-style FPS engine** (`spikes/quake-metal/`) using the recommended `mise` + `cargo` + `uv`/`pytest` stack from `build-system-comparison`.

| Metric (Phases 1–7 Grand Total) | Measured Result |
|---|---|
| **Completed Splash requests** | **973** (`0` failed, `0` cancelled, `0` timed out) |
| **Active coding time / context reached** | **52m 43s** · **67%** (~680k / 1,015,808 tokens) |
| **Cumulative prompt tokens processed** | **332,323,551** (332.32M) |
| **Prefix-cache reused tokens (hit rate)** | **332,097,024** (**99.93%** overall; **99.97%** in Phase 7) |
| **Net new prefill tokens / speed** | **226,527 tok** @ **1,868.5 tok/s** |
| **Total generated output tokens / decode** | **409,771 tok** @ **249.0 tok/s** (peak **270.2 tok/s** in Phase 2; **248.1 tok/s** in Phase 7 at 67% ctx) |
| **DFlash2 draft acceptance rate** | **46.2%** overall (peak **49.5%** in Phase 7 at 67% ctx) |
| **TTFT / ITL latency (`n=986` / `4,096`)** | **p50 TTFT 114.4 ms**, **p95 TTFT 271.8 ms** · **p50 ITL 6.02 ms**, **p95 ITL 21.96 ms** |
| **Unified RAM (idle-release → peak → end)** | **2.23 GB** (released) → **83.16 GB** peak → **70.17 GB** end (`0 B` KV spill, `memory_pressure=normal`) |
| **Persistent SSD prefix cache** | **13.84 GB** on disk (`23,815` KV copies, `28,681` restores, **917,792** disk hit tokens, `10.28 GB` read, `0` checksum errors) |
| **Splash tool-call rejections / Droid schema errors** | **0** Splash rejections (`invalid_arguments=0, cut=0`) · **1** Droid client schema error (self-corrected) |
| **Deliverable quality (`spikes/quake-metal/`)** | **9,132 LOC** · **119** Rust unit + **22** `pytest` integration (**141/141** pass in 5.61 s) · **0** `clippy -D warnings` / `fmt` / `ruff` issues |

## Objective & Protocol

Prior benchmarks ([6-bit quality eval](2026-12-06-6bit-quality-eval.md) and [1M max-context test](2026-12-06-splash-1m-max-context.md)) measured Splash via raw HTTP scripts. This exercise validated the real **Droid BYOK** daily-driver loop under sustained multi-turn software engineering and playtest-driven iteration:

1. **Strict division of labor:** `t6` (`Qwen4-35B-A3B`) authored 100% of the spike code, build configuration, WGSL shaders, bitmap font, menus, unit tests, and `pytest` integration tests inside `spikes/quake-metal/`. `t5` acted strictly as orchestrator, telemetry collector (`GET http://127.0.0.1:8000/status` before and after every phase), visual reviewer of rendered PNGs, and diagnostician when Qwen stalled or could not see rendered output / playtest interactively.
2. **Build system requirement:** Qwen inspected a sibling build-system research repo and adopted its recommended default stack: **`mise`** (toolchain pinning + a monorepo task DAG with per-task descriptions, `mise tasks --json` machine-readable AX discovery, incremental source caching, and a security-hardened `mise mcp` server) orchestrating **`cargo`** and **`uv run pytest`**. The research concluded that no single lightweight tool dominates every build layer, so the recommended pattern is to compose two clean layers — `mise` as the orchestrator over native compilers (`cargo`, `go`, Meson/Ninja) plus `pytest` for integration tests — unless Bazel-scale hermeticity is required.
3. **Seven-phase assignment:**
   - **Phase 1:** Read `build-system-comparison`, scaffold `spikes/quake-metal/` (`mise.toml`, `Cargo.toml`, `pyproject.toml`, `.gitignore`, CLI skeleton, smoke `pytest`), verify `mise tasks --json`, `mise run build`, and `mise run test`.
   - **Phase 2:** Implement core Quake simulation modules (`bsp.rs` v29 parser, `textures.rs` procedural 64×64 RGBA atlas, `map.rs` E1M1-inspired arena + raycasting + baked lighting, `physics.rs` Quake `PM_Friction`/`PM_Accelerate`/`PM_AirAccelerate`/step-up/AABB slide, `game.rs` weapons/rockets/enemies/JSON snapshots) + unit tests.
   - **Phase 3:** Build a real **Metal GPU 3D renderer** (`wgpu 31.0.1` `Backends::METAL` + WGSL shaders, `Depth32Float`, back-face culling, viewmodel, 2D HUD, headless offscreen Metal PNG capture + JSON summary, and playable `winit` window).
   - **Phase 4:** Apply visual polish from `t5`'s frame inspection and expand `tests/test_smoke.py` into a full multi-scenario (`idle`, `flythrough`, `combat`) `pytest` integration suite with `--ticks-per-frame` showcase captures.
   - **Phase 5:** Fix remaining visual/physics issues caught in Phase 4 inspection (inverted right-handed viewmodel basis, `sweep_move` floor-contact bug, thinner crosshair) + `ruff` formatting check, and re-verify all suites.
   - **Phase 6 (`q4m-byok-spike-quake-playability`):** Respond to human playtest Round 1 (*inverted mouse, no macOS mouse capture, multiple map/geometry defects*): fix horizontal look & strafe math, implement macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, fix inside-out `FACE_AXES` and dynamic box triangle winding (strict every-triangle winding tests), switch depth projection to DirectX/wgpu `[0, 1]`, rebuild `build_e1m1_arena()` as a watertight enclosed courtyard, tune combat + lava hazard, and add `--scenario panorama`.
   - **Phase 7 (`q4m-byok-spike-quake-phase7`):** Respond to human playtest Round 2 (*game & death menus, HUD labels, clearer enemy attack cues, 1 starting enemy, medipacks*): add zero-dependency 5×7 bitmap pixel font (`src/font.rs`), interactive `Main`/`Paused`/`Dead` menu (`src/menu.rs`, keyboard + mouse hit-test, auto-open on death, auto mouse-capture release), dynamic GPU HUD/dynamic vertex buffer growth, labeled HUD (`HEALTH`, `AMMO`, `SHOTGUN`/`ROCKET`, `KILLS`), enemy muzzle flash + visible 3D shot tracer + HUD directional damage indicator (with Phase 7b visual polish fixing left/right mirror sign, menu footer overlap, and medipack/tracer brightness), reposition enemies so exactly 1 has initial spawn LOS, place 4 bobbing red-cross medipacks (+25 HP), and add `--scenario ui` showcase renders.

## Per-Phase Splash Telemetry

Exact deltas computed from consecutive `/status` snapshots (`00-baseline.json` through `07b-after-phase7b.json`):

| Phase | Reqs (Fail) | Prompt Tokens | Prefix Reuse | New Prefill (tok/s) | Decode Tokens (tok/s) | DFlash2 Acc. | p50 / p95 TTFT | p50 ITL | Peak RAM | SSD Cache | Thermal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **1. Scaffold + `mise`** | 125 (0) | 7,787,451 | 99.40% | 47,035 (2,613.2) | 33,181 (214.8) | 36.4% | 117.3 / 1,428.6 ms | 5.80 ms | 60.35 GB | 3,812.5 MB | `nominal` |
| **2. Core Engine** | 137 (0) | 23,130,980 | 99.85% | 35,684 (2,081.7) | 108,675 (270.2) | 48.9% | 117.2 / 350.4 ms | 5.01 ms | 67.65 GB | 6,201.2 MB | `fair` |
| **3. Metal GPU** | 195 (0) | 56,031,076 | 99.92% | 45,124 (1,875.4) | 82,200 (244.9) | 45.6% | 113.4 / 307.9 ms | 6.03 ms | 76.96 GB | 8,422.2 MB | `fair` |
| **4. Polish + `pytest`** | 67 (0) | 23,694,207 | 99.94% | 13,311 (1,698.4) | 26,874 (253.8) | 45.8% | 112.6 / 299.2 ms | 5.59 ms | 80.12 GB | 9,151.6 MB | `fair` |
| **5. Visual Fixes** | 60 (0) | 23,400,095 | 99.95% | 12,799 (1,719.6) | 23,096 (216.6) | 39.7% | 113.1 / 285.1 ms | 6.76 ms | 82.91 GB | 9,840.8 MB | `fair` |
| **5b. `ruff` + Idle Wake** | 7 (0) | 2,857,228 | 99.94% | 1,612 (1,742.1) | 1,524 (229.8) | 39.2% | 113.1 / 285.1 ms | 6.64 ms | 83.16 GB | 9,967.9 MB | `nominal` |
| **6. Playability Overhaul** | 156 (0) | 70,657,944 | 99.96% | 30,392 (1,654.4) | 53,574 (256.4) | 47.6% | 113.2 / 280.1 ms | 5.70 ms | 83.16 GB | 11,553.2 MB | `nominal` |
| **7. Menus, HUD & Medipacks (7+7b)** | 226 (0) | 124,764,570 | 99.97% | 40,570 (1,477.6) | 80,647 (248.1) | 49.5% | 114.4 / 271.8 ms | 6.02 ms | 83.16 GB | 13,842.3 MB | `nominal` |
| **Total (Phases 1–7)** | **973 (0)** | **332,323,551** | **99.93%** | **226,527 (1,868.5)** | **409,771 (249.0)** | **46.2%** | **114.4 / 271.8 ms** | **6.02 ms** | **83.16 GB** | **13,842.3 MB** | `nominal` |

> Note: `p50`/`p95` TTFT and `p50` ITL columns report Splash's cumulative server histogram at the end of each phase (including 13 small pre-baseline warmup/smoke requests). Phase 1's higher `p95` TTFT (`1,428.6 ms`) reflects the initial cold `--idle-release 10m` weight reload and early cold prompt ingestion before prefix caching stabilized.

## Prefix Cache, Persistent Cache & `--idle-release 10m` Behavior

1. **Three live `--idle-release 10m` wakes + 918k cumulative SSD prefix-cache restore tokens verified:**
   - Before Phase 1, Splash had unwired weights after 10 min idle (`weights.released = true`, `2.23 GB` resident) and transparently reloaded on the first request (`weights.restores: 1 → 2`, `restore_failures: 0`).
   - Between Phases 5 and 6, Splash idled past 10 minutes a second time (`weights.restores: 2 → 3`, `restore_failures: 0`), restoring **408,992 cached KV tokens directly from SSD** (`4.82 GB` read, `0` checksum errors) and dropping resident RAM from `82.91 GB` to `58.67 GB` by discarding stale branches.
   - Between Phases 6 and 7, Splash idled past 10 minutes a **third** time (`weights.released = true`, `2.23 GB` resident → `weights.restores: 3 → 4`, `restore_failures: 0`), restoring **489,056 cached KV tokens directly from SSD** (`5.46 GB` read, `0` checksum errors) at **54% context** and resuming immediately at **99.97%** prefix reuse without a cold half-million-token re-prefill.
2. **Near-ideal prefix-cache reuse up to 67% (~680k) context:** Across 973 multi-turn Droid tool calls, prefix reuse climbed monotonically from **99.40%** in Phase 1 to **99.97%** in Phase 7. Even at **~680k active context tokens**, median TTFT stayed flat at **114.4 ms** (`p95 = 271.8 ms`) because Splash only prefilled the small newly appended tool-output delta (~180 tokens/turn average in Phase 7).
3. **Sustained DFlash2 decode throughput at ~680k context:** Real-world Rust/WGSL/Python code generation averaged **249.0 tok/s** across 410k generated tokens (**46.2%** DFlash2 acceptance), holding **248.1 tok/s** and peaking at **49.5%** DFlash2 draft acceptance during Phase 7 at **54% → 67% context**.
4. **Memory, SSD cache, and thermals:** Peak unified RAM held steady at **83.16 GB** from Phase 5b through Phase 7 (ending Phase 7 at **70.17 GB**, leaving >57 GB headroom on 128 GB M5 Max), with **`0 B` KV spill** (`kv_spill.requests.spill = 0`, `resident = 986`), `memory_pressure = "normal"`, `metal.healthy = true`, and `pipelines_created_while_serving = 0`. Persistent disk cache reached **13.84 GB** (`23,815` KV copies, `28,681` restores, **917,792** disk hit tokens, `10.28 GB` read, `0` checksum errors). macOS `thermal_state` stayed `nominal` throughout Phases 6 and 7.

## Observed Failure Modes, Model Quirks & Supervisor Interventions

### Autonomous Strengths (No Intervention Needed)

- **Post-cutoff crate API adaptation:** Live crates resolved to **`wgpu 31.0.1`**, **`png 0.18.1`**, and **`glam 0.34.3`**, all containing breaking API changes relative to older training knowledge (`CurrentSurfaceTexture`, `queue.present()`, `multiview_mask`, `default_queue`, `png::Encoder` builder, and `glam::camera::rh::*`). Qwen queried crates.io / inspected `~/.cargo/registry/src/` directly and resolved every break on its own.
- **Self-critique & bug catching:** In Phase 2, Qwen caught a flawed `sweep_move` design before running tests and rewrote `physics.rs`. In Phase 6, Qwen's strict triangle-winding unit test caught an additional inside-out `push_box` bug in dynamic geometry (`src/renderer.rs`) and fixed it autonomously. In Phase 7, Qwen cleanly architected `src/font.rs` (5×7 bitmap glyphs), `src/menu.rs` (keyboard + mouse NDC hit-testing), dynamic GPU buffer growth with regression test proving the old 64 KiB cap would overflow, and `--scenario ui` in one pass with zero compiler or clippy warnings.
- **Build-system problem solving:** When `mise install core:rust@1.100.1` failed on this host with `os error 2`, Qwen checked `MISE_VERBOSE=1`, `~/.config/mise/config.toml`, and `curl` reachability, diagnosed a `mise` core-plugin quirk, dropped the `[tools]` pin while documenting it in `mise.toml`, and enforced MSRV via `rust-version = "1.100"` in `Cargo.toml`.

### Droid BYOK Quirks Observed

1. **Missing `baseModelId` on custom model:** Droid printed a startup notice that `"Qwen4-35B-A3B (Splash)"` has no `baseModelId` (`"Behaves like"`) configured, so it did not inherit model-specific system prompts, tool guidance, or Script mode. In practice, Qwen occasionally edited small files with inline `python3` snippets via `Execute` instead of using the `Edit` tool, though it used `Create`/`Edit`/`Read` reliably across most turns.
2. **Tool-call schema accuracy:** Splash reported **0** server-side tool-call rejections (`invalid_arguments: 0, cut: 0`) across all 973 requests. One Droid client-side validation error occurred near request ~270 when Qwen passed `timeout` as a JSON string instead of a number on an `Execute` call; Qwen self-corrected immediately on the next request.
3. **Why visual review & playtesting matter for `--language-only` models:** Even with 98–140 passing tests, a blind text-only model missed visual layout overlaps (menu controls legend overlapping the bottom ammo bar, crosshair sitting over `NEW GAME`), sign-flipped HUD directional indicators (`FRAC_PI_2 - rel` mirroring left↔right), and macOS platform specifics (`CursorGrabMode::Confined` returning `NotSupported`). Once given exact visual feedback or mathematical invariants, Qwen resolved every issue cleanly in minutes.

### Supervisor Interventions (5 Total: 1 Technical + 3 Visual-Review + 1 Human Playtest Round 1; Playtest Round 2 Followed by 1 Visual Polish)

| # | Phase | Trigger | Root Cause | Outcome After Guidance |
|---|---|---|---|---|
| **1** | Phase 3 (Technical) | `quake-metal --headless` hung 3× in a row for 120 s each | `Renderer::new_offscreen` created its own `wgpu::Instance`, while `read_offscreen` polled a different caller `Instance` (`map_async` never fired). Piping `timeout 120 ... \| tail -10` masked exit code `124` as `0`. | `hc interrupt t6` + 1 concise hint → Qwen switched to `self.device.poll(PollType::Wait)` and unpiped exit-code checks; headless Metal rendering succeeded immediately. |
| **2** | Phase 4 (Visual) | `t6` is `--language-only` (`noImageSupport: true`) | Visual inspection of `out/frame-000..003.png` caught a large dark viewmodel occluding the top-left, a vertical rocket box, an asymmetric crosshair, dense blue fog, and 1-tick frame spacing. | Qwen fixed rocket orientation, crosshair symmetry, fog distance, added `--ticks-per-frame`, and built a 16-test `pytest` suite including a top-left luminance regression test. |
| **3** | Phase 5 (Visual) | Second visual pass on Phase 4 showcase PNGs | Viewmodel basis in `push_viewmodel` still had negated `right = (-sy, cy, 0)` (putting the gun upper-left), and `flythrough` ended up above the ceiling roof. | Qwen fixed `right = fwd.cross(Vec3::Z)` (adding a bottom-right NDC projection unit test), traced the ceiling clip to a real `physics.rs::sweep_move` floor-contact bug, and thinned the `+` crosshair. |
| **4** | Phase 6 (Playtest 1) | Human ran `mise run run` interactively and reported inverted mouse, uncaptured cursor, and broken map geometry | `yaw += mouse_dx` (inverted) & negated strafe right vector; `CursorGrabMode::Confined` unsupported on macOS + `CursorMoved` instead of `DeviceEvent::MouseMotion`; 4/6 box faces in `FACE_AXES` had inverted winding; OpenGL `[-1,1]` depth matrix; non-watertight open map edges. | Qwen fixed look/strafe/spawn facing, wired macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, fixed `FACE_AXES` + `push_box` winding (strict every-triangle tests), switched to wgpu `[0,1]` depth, rebuilt a watertight enclosed E1M1 courtyard, and added `--scenario panorama` (114/114 tests pass). |
| **5** | Phase 7b (Visual) | Visual inspection of Phase 7 `out/ui/frame-000..003.png` after Playtest 2 implementation | Directional damage indicator used `FRAC_PI_2 - rel` (mirroring left↔right in right-handed Z-up); menu legend at `y = -0.9` overlapped bottom `AMMO 100` bar and crosshair drew over `NEW GAME`; empty armor bar was unlabeled. | Qwen fixed `FRAC_PI_2 + rel` (with 4-direction NDC unit test), moved menu legend to `y = -0.46`, suppressed gameplay HUD while menus are open, hid empty armor bar, and brightened medipacks & enemy tracers (141/141 tests pass; verified clean in refreshed PNGs). |

## Build System (`mise`) Evaluation

Per the sibling build-system research's recommended default stack (see Objective §2), Qwen implemented **`mise`** orchestrating **`cargo`** and **`uv run pytest`**:

- **AX discovery:** `mise tasks --json` returns all **10** tasks (`build`, `build-release`, `clean`, `introspect`, `lint`, `render-demo`, `run`, `test`, `test-integration`, `test-unit`), each with a concise description, explicit `sources`/`outputs`, and non-interactive defaults.
- **Incremental caching & latency:** Warm no-op `mise run test` skips up-to-date tasks in milliseconds; full forced rebuild + 119 Rust unit tests + 22 headless Metal `pytest` integration tests completes in **5.61 s**.
- **One host caveat:** `mise install core:rust@1.100.1` hit a core-plugin `os error 2` on this macOS host, so `mise.toml` delegates to system Homebrew `rustc 1.100.1` + `Cargo.toml`'s `rust-version = "1.100"`.

## Deliverable Verification (`spikes/quake-metal/`)

All code below was authored 100% by `Qwen4-35B-A3B` in `t6` and independently verified from `t5`:

| Area | Files | Lines | Verification |
|---|---|---:|---|
| **Core Quake engine** | `src/bsp.rs`, `src/map.rs`, `src/textures.rs`, `src/physics.rs`, `src/game.rs` | 4,395 | Watertight enclosed E1M1 arena (strict every-triangle winding, containment, & 1-start-enemy LOS tests), 4 medipack pickups (+25 HP, no waste at 100 HP), 6 procedural 64×64 tiles, Quake `PM_AirAccelerate` bhop & stair step-up, shotgun/rocket/enemy tracers & muzzle flashes, lava hazard (*Note:* `bsp.rs` is unwired/self-consistent custom layout — see CodeGraph audit below) |
| **Metal GPU 3D renderer, UI & CLI** | `src/renderer.rs`, `src/font.rs`, `src/menu.rs`, `src/headless.rs`, `src/main.rs`, `src/cli.rs`, `src/render.rs`, `src/writer.rs`, `src/lib.rs`, `src/shaders/{mesh,hud}.wgsl` | 4,169 | Real `wgpu 31.0.1` `Backends::METAL` on `Apple M5 Max`, DirectX/wgpu `[0,1]` depth, back-face culling (winding-tested), dynamic GPU vertex buffer growth, zero-dep 5×7 bitmap pixel font, `Main`/`Paused`/`Dead` keyboard+mouse menus, labeled HUD (`HEALTH`/`AMMO`/`SHOTGUN`/`KILLS`), directional damage indicator (4-dir NDC tested), macOS `CursorGrabMode::Locked` + `DeviceEvent::MouseMotion`, headless PNG + JSON (`idle`, `flythrough`, `combat`, `panorama`, `ui`) |
| **Build & integration tests** | `mise.toml`, `Cargo.toml`, `pyproject.toml`, `tests/test_smoke.py` | 568 | `mise run --force test` (**119** unit + **22** `pytest` = **141/141 pass** in 5.61 s), `mise run lint` (`cargo check`, `clippy --all-targets -- -D warnings`, `cargo fmt --check` = **0 warnings**), `ruff check` + `ruff format --check` clean, `mise run render-demo` (16 showcase PNGs across `flythrough`, `combat`, `panorama`, `ui` visually verified) |
| **Total** | **20 files** | **9,132** | Playable interactively via `cd spikes/quake-metal && mise run run` (starts on `QUAKE METAL` menu; `NEW GAME` captures mouse; `Esc` opens pause menu; death auto-opens `YOU DIED` menu) |

### Reproduce Verification

```bash
cd spikes/quake-metal
mise trust
mise tasks --json | head -n 30
mise run render-demo
mise run --force test
mise run lint
```

## CodeGraph Architectural & Code Quality Audit

After Phase 7 passed all 141 automated tests and visual frame checks, `spikes/quake-metal/` was indexed with **CodeGraph** (`15` files, `509` nodes, `1,811` edges; `8,439` Rust LOC = `6,363` production + `2,076` unit tests) to audit structural health beyond test pass rates.

### Real Runtime Bugs Exposed

| # | Severity | Location | Finding |
|---|---|---|---|
| **1** | High | `src/main.rs:580-593` | **Menu mouse hover/clicks broken on macOS Retina:** `hit_test_menu_button_at` divides physical `CursorMoved` pixels by `scale_factor()` (`2.0`) to get logical coordinates, then divides by `window.inner_size()` (which is *also* physical pixels). That compresses the entire screen into the top-left NDC quadrant (`x ∈ [-1, 0]`, `y ∈ [0, 1]`), making centered menu buttons (`y ∈ [-0.22, -0.02]`) unclickable with the mouse on HiDPI displays. |
| **2** | High | `src/game.rs:679, 697-706, 774-791` | **Enemies walk through walls and float off the bridge:** `EnemyState::Chase` and `patrol_step` integrate `pos += vel * dt` with zero brush collision or gravity. `update_enemies` also casts `line_of_sight` from `enemy.pos` (feet, `z = 8`) rather than enemy eye height. |
| **3** | Medium | `src/main.rs:225-228, 479-509, 532-535` | **Stuck keys & OOB menu selection across transitions:** Opening `Paused` or `Dead` never clears `self.keys`, and `handle_key` returns early on `!pressed` while a menu is open, swallowing key-up events (leaving movement/fire stuck on resume). `menu.selected` is never reset to `0` on menu transitions: selecting `EXIT` (index `2`) in `Paused` then dying (`Dead` has only indices `0..1`) leaves `Enter` silently doing nothing. |
| **4** | Low | `src/renderer.rs:141-167` | **Hardcoded enemy weapon offset & vertical rocket pole:** Enemy weapon boxes are always placed at `[+12, 0, +30]` regardless of facing direction; firing a rocket straight up/down makes `fwd.cross(Vec3::Z) == 0` with no fallback (unlike `push_tracer` at `line 342`). |
| **5** | Low | `src/main.rs:419-440` | **Frame-rate-dependent keyboard look:** `apply_look()` multiplies arrow-key rotation by constant `TICK_DT` (`1/60`) per render frame in `about_to_wait` instead of actual `elapsed` time, running 2× faster on 120 Hz ProMotion displays. |

### Architectural Violations & Technical Debt

1. **Three module dependency cycles (CodeGraph edge analysis):**
   - `src/font.rs` ↔ `src/renderer.rs` (`9` / `5` edges)
   - `src/menu.rs` ↔ `src/renderer.rs` (`9` / `2` edges)
   - 3-cycle: `src/font.rs -> src/renderer.rs -> src/menu.rs -> src/font.rs`
   - *Cause:* `HudVertex` is defined inside `src/renderer.rs` (1,990 LOC), forcing `font.rs` and `menu.rs` to depend on `renderer.rs` while `renderer.rs` imports both to build HUD geometry. Extracting a tiny leaf module for `HudVertex` + one shared `push_ndc_rect` breaks all three cycles.
2. **God modules & oversized functions:**
   - `src/renderer.rs` (**1,990 LOC**, 1,644 prod) combines wgpu setup (`Renderer::build`, **306 LOC**), static arena baking, dynamic 3D meshes (`build_dynamic_geometry`, **223 LOC**), viewmodel (**100 LOC**), gameplay HUD + screen effects (**173 LOC**), and offscreen readback (**74 LOC**).
   - `src/map.rs::build_e1m1_arena` is **278 LOC** with fan-out **90** (highest in the crate).
   - `src/main.rs::about_to_wait` (**108 LOC**) mixes simulation stepping, menu transitions, input handling, HUD assembly, and swapchain reconfiguration.
3. **Split source of truth for map geometry:** `Renderer::build` (`src/renderer.rs:1262`) calls `crate::map::build_e1m1_arena()` internally instead of taking `&Arena` from `GameWorld`, leaving renderer and simulation with independent map copies.
4. **838 LOC (~10% of crate) of dead, unwired, or hallucinated code:**
   - `src/bsp.rs` (**696 LOC**, 32 `pub` symbols, **0** cross-file callers): never used by the engine, and its "Quake v29 BSP" format is fabricated (`Lump::Plans` typo, invented `AasBuild*` lump names, wrong struct sizes `face = 64B`, `plane = 16B`, `model = 48B` vs real Quake 1 BSP v29's `20B`/`20B`/`64B`). Tests only pass because `BspBuilder` writes the same invented layout its parser reads.
   - `src/render.rs` (**94 LOC**) + `src/writer.rs` (**48 LOC**): Phase 1 CPU sky-gradient placeholder still exported in `src/lib.rs:26-27`. `src/headless.rs:17` imports `crate::writer::save_png` without calling it and duplicates PNG encoding in `save_png_raw` (`src/headless.rs:129-140`).
   - Stale remnants: empty `App::handle_actions()` (`src/main.rs:654-656`) called every frame, window title still stating `Esc: quit` (`src/main.rs:644`), and `src/lib.rs:3-8` still referring to "upcoming Phase 3".
5. **Copy-paste duplication:** identical 6-vertex NDC quad builder duplicated **3 times** (`renderer.rs:843`, `menu.rs:288`, `font.rs:204`); `normalize([f32; 3])` duplicated in `game.rs:867` and `physics.rs:186` despite `glam` being a dependency; `wgpu::SurfaceConfiguration` repeated 3 times in `main.rs`; frame-submission logic duplicated across `main.rs` and `headless.rs`.
6. **Lint suppression & test blind spots:**
   - `src/lib.rs:10` left `#![allow(unused_imports, unused_crate_dependencies)]` in place from Phase 2, silencing dead imports (`headless.rs:17`) under `clippy -D warnings`.
   - `src/main.rs` (**657 LOC**) has **0% unit test coverage** — housing the Retina hit-test bug, stuck-key bug, and OOB menu index bug because pure input/menu logic was trapped inside `winit`'s `App` struct instead of a testable controller in `lib.rs`.

## Guidance & Prompting Conclusions: Would Better Guidance Help Qwen?

**Yes — significantly.** Across 7 phases (973 requests, 67% context), roughly **70–80%** of the defects surfaced by CodeGraph are directly preventable through upfront architectural guidance and mechanical gates, while **~20–30%** reflect real model/harness ceilings.

### High-Leverage Guidance & Mechanical Gates (Prevent ~70–80% of Issues)

| Practice | What It Prevents | Observed Evidence From This Spike |
|---|---|---|
| **Short upfront module-boundary & DAG contract** | Cycles (`font`/`menu` ↔ `renderer`), god-module accretion (`renderer.rs` 1,990 LOC), split `Arena` ownership | Incremental phase prompts without explicit module boundaries caused Qwen to layer new features onto existing files; once given crisp structural constraints, it followed them cleanly. |
| **Ban `#![allow(unused_*)]` + enforce thin `main.rs`** | Dead imports, orphaned modules (`bsp.rs`, `render.rs`, `writer.rs`), untested Retina/input/menu logic | Every time Qwen received a concrete mathematical invariant or unit-testable contract (winding, NDC `[0,1]` depth, 4-dir damage angle, buffer overflow), it passed it and caught adjacent bugs autonomously. |
| **Explicit inter-phase cleanup + CodeGraph check** | Compounding phase-over-phase debt, copy-pasted helpers (`push_rect` ×3), stale stubs (`handle_actions`) | Qwen optimizes for minimal diff to clear the current phase's tests and rarely initiates unprompted cross-file retirement past ~50% context unless cleanup is budgeted explicitly. |
| **Set `baseModelId` in Droid BYOK config** | Shell-based Python file-patching fallbacks instead of native `Edit` tool calls | Running without `baseModelId` suppressed Droid's built-in editing/tool guidance on `t6`. |

### Remaining Model & Setup Ceilings (~20–30%)

1. **Niche binary format recall (`bsp.rs`):** Without a real `.bsp` fixture file or explicit struct byte layouts in context, a 35B MoE model can invent plausible-looking binary formats and validate them with self-consistent round-trip tests. External ground-truth fixtures are required for binary parsers.
2. **Blind graphics & OS-specific interactive edge cases:** Running `--language-only` (`noImageSupport: true`) without a live GUI test harness leaves layout overlaps, sign flips, and macOS-specific `winit` details (`CursorGrabMode::Confined`, 2× Retina `PhysicalPosition` vs `PhysicalSize`) reliant on either visual inspection or real human playtesting.
3. **Passive refactoring at large context:** Past ~50% context (~500k–680k tokens), `Qwen4-35B-A3B` remained fast (`248 tok/s`) and accurate on targeted local edits, but needed explicit prompts to delete obsolete modules or refactor shared utilities across files.

## Takeaways & Next Steps

1. **Daily-driver verdict:** `Splash 1.7.7 + DFlash2` (`UD-Q6_K_XL`) is rock-solid for long-horizon Droid BYOK coding and playtest-iteration sessions on M5 Max 128 GB — sustaining **249.0 tok/s** decode (holding **248.1 tok/s** and **49.5%** DFlash2 acceptance at **67% / ~680k context**), **99.93%** prefix-cache reuse, **114.4 ms** p50 TTFT, **0** server errors across **973** requests, and **917,792 tokens** transparently restored from persistent SSD prefix cache across three `--idle-release 10m` cycles.
2. **Architecture & code-quality takeaway:** `Qwen4-35B-A3B` writes strong, test-passing Rust once requirements are concrete, but suffers accidental architectural decay across multi-phase builds when left without upfront module boundaries or cleanup passes. Pairing Qwen with an explicit acyclic module contract, banning `#![allow(unused_*)]`, keeping `main.rs` a thin shell, running a **CodeGraph** cycle/orphan audit per milestone, and supplying external fixtures / visual checks eliminates ~70–80% of the issues found in this audit.
3. **Practical Droid BYOK tuning:** Set `"baseModelId"` on the `Qwen4-35B-A3B (Splash)` entry in `~/.factory/settings.json` (see [daily-driver-splash-qwen4.md](../runbooks/daily-driver-splash-qwen4.md)) so Droid applies built-in tool/editing guidance instead of falling back to ad-hoc shell patches.

## Related

- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [Daily Driver Runbook (`Splash 1.7.7 + DFlash2`)](../runbooks/daily-driver-splash-qwen4.md)
- [1M Max-Context Test Report](2026-12-06-splash-1m-max-context.md)
- [6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md)
- [Benchmarks Index](README.md) · [Wiki Index](../index.md) · [Status](../status.md)
