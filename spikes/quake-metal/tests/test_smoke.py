"""Comprehensive integration tests for the quake-metal spike (Phase 4).

Validates the whole deliverable end-to-end:
- mise task catalog completeness (machine-readable discovery).
- Real Metal GPU renders across all 3 scenarios with --ticks-per-frame.
- Backend/adapter reporting, PNG dimensions, color/luminance richness.
- Viewmodel regression (top-left quadrant not dominated by dark occlusion).
- Flythrough movement/elevation and combat weapon fire/damage.
- Determinism: identical headless runs produce matching final_state JSON.
"""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import pytest
from PIL import Image, ImageStat

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "debug" / "quake-metal"

REQUIRED_TASKS = {
    "build",
    "test-unit",
    "test-integration",
    "test",
    "render-demo",
    "lint",
    "run",
    "clean",
}


def run_cli(
    *args: str, check: bool = True, timeout: int = 180
) -> subprocess.CompletedProcess[str]:
    """Run the quake-metal binary from the repo root."""
    result = subprocess.run(
        [str(BIN), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    if check and result.returncode != 0:
        raise AssertionError(
            f"command failed ({result.returncode}): quake-metal {' '.join(args)}\n"
            f"stdout: {result.stdout}\nstderr: {result.stderr}"
        )
    return result


def json_line(stdout: str) -> dict:
    """Extract the single-line JSON summary from stdout."""
    for line in stdout.splitlines():
        line = line.strip()
        if line.startswith("{"):
            return json.loads(line)
    raise AssertionError(f"no JSON summary line in stdout:\n{stdout}")


def mean_luminance(img: Image.Image) -> float:
    """Mean luminance (0-255) of an RGB image."""
    stat = ImageStat.Stat(img.convert("L"))
    return stat.mean[0]


def dark_fraction(img: Image.Image, threshold: int = 30) -> float:
    """Fraction of pixels darker than `threshold` luminance."""
    gray = img.convert("L")
    hist = gray.histogram()
    total = gray.size[0] * gray.size[1]
    return sum(hist[:threshold]) / total


# ---------------------------------------------------------------------------
# mise task catalog
# ---------------------------------------------------------------------------


def test_mise_tasks_json_lists_required_tasks() -> None:
    """`mise tasks --json` lists all required tasks for agents/CI."""
    result = subprocess.run(
        ["mise", "tasks", "--json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert result.returncode == 0, f"mise tasks --json failed: {result.stderr}"
    tasks = json.loads(result.stdout)
    names = {t["name"] for t in tasks}
    missing = REQUIRED_TASKS - names
    assert not missing, f"missing mise tasks: {missing}"
    # Every task should have a description (AX convention).
    for t in tasks:
        assert t.get("description"), f"task {t['name']} has no description"


# ---------------------------------------------------------------------------
# Binary / CLI basics
# ---------------------------------------------------------------------------


def test_binary_exists() -> None:
    assert BIN.is_file(), f"missing binary {BIN}; run `mise run build` first"


def test_version_flag() -> None:
    result = run_cli("--version")
    assert "quake-metal" in result.stdout
    assert "0.1.0" in result.stdout


# ---------------------------------------------------------------------------
# Metal GPU renders across scenarios
# ---------------------------------------------------------------------------


@pytest.mark.parametrize("scenario", ["idle", "flythrough", "combat", "panorama", "ui"])
def test_headless_renders_metal_frames_all_scenarios(
    scenario: str, tmp_path: Path
) -> None:
    """Each scenario renders real Metal GPU PNG frames with a JSON summary."""
    result = run_cli(
        "--headless",
        "--scenario",
        scenario,
        "--render-out",
        str(tmp_path),
        "--frames",
        "2",
        "--ticks-per-frame",
        "10",
        "--width",
        "640",
        "--height",
        "360",
    )
    assert result.returncode == 0

    summary = json_line(result.stdout)
    assert summary["backend"] == "Metal", "headless must use the Metal backend"
    assert summary["adapter_name"], "adapter name should be reported"
    assert summary["frames_rendered"] == 2
    assert summary["ticks_per_frame"] == 10
    assert summary["width"] == 640
    assert summary["height"] == 360

    frames = sorted(tmp_path.glob("frame-*.png"))
    assert len(frames) == 2
    for frame in frames:
        with Image.open(frame) as img:
            assert img.format == "PNG"
            assert img.size == (640, 360)


@pytest.mark.parametrize("scenario", ["idle", "flythrough", "combat", "panorama", "ui"])
def test_frames_have_rich_color_content(scenario: str, tmp_path: Path) -> None:
    """Rendered frames contain real 3D content (many distinct colors)."""
    run_cli(
        "--headless",
        "--scenario",
        scenario,
        "--render-out",
        str(tmp_path),
        "--frames",
        "1",
        "--ticks-per-frame",
        "20",
        "--width",
        "320",
        "--height",
        "180",
    )
    with Image.open(tmp_path / "frame-000.png") as img:
        distinct = len(img.getcolors(maxcolors=1_000_000) or [])
    assert distinct > 500, f"{scenario} frame looks blank ({distinct} distinct colors)"


def test_viewmodel_not_blocking_top_left(tmp_path: Path) -> None:
    """Regression: the viewmodel must not occlude the top-left quadrant.

    Before the Phase 4 fix, a huge dark slab blocked the top-left. The fixed
    viewmodel sits bottom-right, so the top-left should show arena/sky with
    only a modest dark-pixel fraction (geometry shadows, not a slab).
    """
    run_cli(
        "--headless",
        "--scenario",
        "idle",
        "--render-out",
        str(tmp_path),
        "--frames",
        "1",
        "--width",
        "640",
        "--height",
        "360",
    )
    with Image.open(tmp_path / "frame-000.png") as img:
        w, h = img.size
        top_left = img.crop((0, 0, w // 2, h // 2))
        lum = mean_luminance(top_left)
        dark = dark_fraction(top_left)
    # A near-black occlusion slab would push mean luminance very low and the
    # dark fraction near 1.0. The arena view keeps mean luminance well above
    # that and the dark fraction modest.
    assert lum > 25, f"top-left too dark (mean luminance {lum:.1f}); viewmodel slab?"
    assert dark < 0.75, f"top-left mostly dark ({dark:.2f}); viewmodel slab?"


def test_flythrough_moves_player_and_climbs(tmp_path: Path) -> None:
    """Flythrough moves the player substantially and gains elevation."""
    result = run_cli(
        "--headless",
        "--scenario",
        "flythrough",
        "--render-out",
        str(tmp_path),
        "--frames",
        "1",
        "--ticks-per-frame",
        "120",
        "--width",
        "320",
        "--height",
        "180",
    )
    summary = json_line(result.stdout)
    fs = summary["final_state"]
    pos = fs["player"]["pos"]
    spawn = [0.0, -200.0, 8.0]
    # Substantial horizontal movement from spawn.
    moved = ((pos[0] - spawn[0]) ** 2 + (pos[1] - spawn[1]) ** 2) ** 0.5
    assert moved > 50, f"flythrough should move the player (moved {moved:.1f})"
    # Elevation gain (climbing the staircase toward the bridge at z=128+).
    assert pos[2] > spawn[2] + 20, f"flythrough should climb (z={pos[2]:.1f})"


def test_combat_fires_and_damages(tmp_path: Path) -> None:
    """Combat fires weapons: ammo decreases and enemies take damage/kills."""
    result = run_cli(
        "--headless",
        "--scenario",
        "combat",
        "--render-out",
        str(tmp_path),
        "--frames",
        "1",
        "--ticks-per-frame",
        "200",
        "--width",
        "320",
        "--height",
        "180",
    )
    summary = json_line(result.stdout)
    fs = summary["final_state"]
    # Ammo should have decreased (weapons fired).
    assert fs["player"]["ammo"] < 100, (
        f"combat should fire (ammo={fs['player']['ammo']})"
    )
    # Either an enemy was damaged/killed, or a projectile/explosion occurred.
    damaged = any(e["health"] < 30.0 or e["dead"] for e in fs["enemies"])
    fired = len(fs["projectiles"]) > 0 or len(fs["explosions"]) > 0 or fs["kills"] > 0
    assert damaged or fired, "combat should damage enemies or fire projectiles"


def test_determinism_identical_runs(tmp_path: Path) -> None:
    """Two identical headless runs produce matching final_state snapshots."""
    args = [
        "--headless",
        "--scenario",
        "combat",
        "--render-out",
        str(tmp_path),
        "--frames",
        "2",
        "--ticks-per-frame",
        "30",
        "--width",
        "320",
        "--height",
        "180",
    ]
    r1 = run_cli(*args)
    r2 = run_cli(*args)
    s1 = json_line(r1.stdout)
    s2 = json_line(r2.stdout)
    assert s1["final_state"] == s2["final_state"], "deterministic runs must match"


def test_panorama_viewpoints_are_distinct(tmp_path: Path) -> None:
    """The panorama scenario renders 4 distinct key viewpoints."""
    result = run_cli(
        "--headless",
        "--scenario",
        "panorama",
        "--render-out",
        str(tmp_path),
        "--frames",
        "4",
        "--ticks-per-frame",
        "1",
        "--width",
        "320",
        "--height",
        "180",
    )
    assert result.returncode == 0
    summary = json_line(result.stdout)
    assert summary["backend"] == "Metal"

    hashes = set()
    for i in range(4):
        frame = tmp_path / f"frame-{i:03}.png"
        assert frame.is_file()
        with Image.open(frame) as img:
            assert img.size == (320, 180)
        hashes.add(frame.read_bytes())
    # All 4 viewpoints must be visually distinct.
    assert len(hashes) == 4, "panorama viewpoints should all be distinct"


def test_ui_showcase_renders_menus_and_hud(tmp_path: Path) -> None:
    """The ui scenario renders 4 distinct frames: main menu, in-game HUD,
    enemy attack cues, and the death menu."""
    result = run_cli(
        "--headless",
        "--scenario",
        "ui",
        "--render-out",
        str(tmp_path),
        "--frames",
        "4",
        "--ticks-per-frame",
        "1",
        "--width",
        "320",
        "--height",
        "180",
    )
    assert result.returncode == 0
    summary = json_line(result.stdout)
    assert summary["backend"] == "Metal"

    frames = []
    for i in range(4):
        frame = tmp_path / f"frame-{i:03}.png"
        assert frame.is_file()
        with Image.open(frame) as img:
            assert img.size == (320, 180)
        frames.append(frame.read_bytes())

    # All 4 UI frames must be visually distinct (menu vs gameplay vs attack vs
    # death menu).
    assert len(set(frames)) == 4, "ui showcase frames should all be distinct"

    # Frame 3 (death menu) is dominated by the red death tint, so it has far
    # fewer distinct colors than the in-game frame 1.
    from io import BytesIO

    def distinct_colors(data: bytes) -> int:
        with Image.open(BytesIO(data)) as img:
            return len(img.getcolors(maxcolors=1_000_000) or [])

    assert distinct_colors(frames[3]) < distinct_colors(frames[1]), (
        "death menu frame should be more uniform (red tint) than in-game frame"
    )


def test_frames_vary_across_index(tmp_path: Path) -> None:
    """Consecutive frames differ (the simulation/render animates)."""
    run_cli(
        "--headless",
        "--scenario",
        "flythrough",
        "--render-out",
        str(tmp_path),
        "--frames",
        "2",
        "--ticks-per-frame",
        "30",
        "--width",
        "320",
        "--height",
        "180",
    )
    f0 = (tmp_path / "frame-000.png").read_bytes()
    f1 = (tmp_path / "frame-001.png").read_bytes()
    assert f0 != f1


def test_render_out_implies_headless(tmp_path: Path) -> None:
    """--render-out alone (no --headless) still renders and exits."""
    result = run_cli(
        "--render-out",
        str(tmp_path),
        "--frames",
        "1",
        "--width",
        "320",
        "--height",
        "180",
    )
    assert result.returncode == 0
    assert (tmp_path / "frame-000.png").is_file()


def test_missing_binary_errors_clearly(tmp_path: Path) -> None:
    """A bogus binary path must fail fast (FileNotFoundError), not hang."""
    bogus = ROOT / "target" / "debug" / "does-not-exist"
    assert not bogus.exists()
    with pytest.raises(FileNotFoundError):
        subprocess.run(
            [str(bogus), "--headless"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
