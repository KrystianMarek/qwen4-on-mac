#!/usr/bin/env python3
"""Self-tests for bench/quality-eval.py: verifies all 16 reference coding
solutions pass their test harnesses, all 6 agent patch fixtures fail before
fix, haystack needle embedding works, and diff/grader helpers behave cleanly.
"""

import importlib.util
import unittest
from pathlib import Path

MOD_PATH = Path(__file__).resolve().parent / "quality-eval.py"
SPEC = importlib.util.spec_from_file_location("quality_eval", MOD_PATH)
QE = importlib.util.module_from_spec(SPEC)
assert SPEC and SPEC.loader
SPEC.loader.exec_module(QE)


class QualityEvalSelfTests(unittest.TestCase):
    def test_all_16_reference_coding_solutions_pass(self):
        self.assertEqual(len(QE.CODING_TASKS), 16)
        for task in QE.CODING_TASKS:
            ok, err = QE.evaluate_coding_solution(task, task["reference"])
            self.assertTrue(ok, f"Reference solution failed for {task['id']}: {err}")

    def test_all_6_agent_buggy_files_fail_before_fix(self):
        self.assertEqual(len(QE.AGENT_CASES), 6)
        for item in QE.AGENT_CASES:
            ok, _ = QE.run_python_snippet_test(item["file_code"], item["test_code"])
            self.assertFalse(ok, f"Buggy starter unexpectedly passed for {item['id']}")

    def test_search_replace_applies_cleanly(self):
        orig = "def f():\n    return 1\n"
        reply = (
            "<<<<<<< SEARCH\n    return 1\n=======\n    return 2\n>>>>>>> REPLACE\n"
            "Fixed return value."
        )
        ok, patched = QE.apply_search_replace(orig, reply)
        self.assertTrue(ok)
        self.assertIn("return 2", patched)

    def test_long_context_haystack_contains_all_needles(self):
        haystack = QE.build_code_haystack(32768)
        self.assertIn("47250", haystack)
        self.assertIn("evict_expired_slots", haystack)
        self.assertIn("derive_partition_checksum", haystack)
        self.assertIn("X-Qwen4-Trace-V3", haystack)
        self.assertGreater(len(haystack), 80_000)

    def test_greedy_comparison_exact_and_diff(self):
        base = [{"id": "g01", "content": "abc"}, {"id": "g02", "content": "hello"}]
        cur = [{"id": "g01", "content": "abc"}, {"id": "g02", "content": "heLlo"}]
        res = QE.compare_greedy_outputs(cur, base)
        self.assertEqual(res["exact_matches"], 1)
        self.assertEqual(res["cases"][1]["first_diff_char"], 2)

    def test_effort_sampling_never_pins_low_temp_for_thinking(self):
        for eff in ("low", "high"):
            s = QE.effort_sampling(eff)
            self.assertGreaterEqual(s["temperature"], 0.9)
        self.assertEqual(QE.effort_sampling("none", greedy=True)["temperature"], 0.0)


if __name__ == "__main__":
    unittest.main()
