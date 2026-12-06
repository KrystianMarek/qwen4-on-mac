#!/usr/bin/env python3
"""Deterministic quality, speculative-equivalence, tool-calling, coding-agent
termination, executable coding, and long-context retrieval evaluation harness
for OpenAI-compatible local inference servers.

Standard library only. Designed for comparing 6-bit Qwen4-35B-A3B engines on
Apple Silicon (Splash, oMLX, mlx-serve, llama.cpp).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import textwrap
import time
import urllib.error
import urllib.request
from pathlib import Path

# ---------------------------------------------------------------------------
# HTTP / OpenAI API helpers
# ---------------------------------------------------------------------------


def effort_sampling(effort: str, greedy: bool = False) -> dict:
    """Return Qwen4-safe sampling parameters for the requested reasoning effort.

    Never pins low temperature when thinking is enabled (Qwen4 Harness
    Leaderboard showed temperature=0.2 induces reasoning loops).
    """
    if greedy:
        return {
            "reasoning_effort": "none",
            "temperature": 0.0,
            "top_p": 1.0,
        }
    if effort == "none":
        return {
            "reasoning_effort": "none",
            "temperature": 0.7,
            "top_p": 0.8,
            "top_k": 20,
        }
    return {
        "reasoning_effort": effort,
        "temperature": 1.0,
        "top_p": 0.95,
        "top_k": 20,
    }


def chat_completion(
    base_url: str,
    model: str,
    messages: list,
    api_key: str = "not-needed",
    max_tokens: int = 1024,
    sampling: dict | None = None,
    tools: list | None = None,
    tool_choice: str | None = None,
    extra: dict | None = None,
    timeout: int = 600,
    stream: bool = False,
) -> dict:
    """Execute one /v1/chat/completions call (non-streaming or SSE streaming)."""
    payload: dict = {
        "model": model,
        "messages": messages,
        "max_tokens": max_tokens,
    }
    if sampling:
        payload.update(sampling)
    if tools is not None:
        payload["tools"] = tools
    if tool_choice is not None:
        payload["tool_choice"] = tool_choice
    if extra:
        payload.update(extra)
    if stream:
        payload["stream"] = True
        payload["stream_options"] = {"include_usage": True}

    url = base_url.rstrip("/") + "/chat/completions"
    req = urllib.request.Request(
        url,
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {api_key}",
        },
    )

    t0 = time.perf_counter()
    if not stream:
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                body = resp.read().decode("utf-8", errors="replace")
                dt = time.perf_counter() - t0
                data = json.loads(body)
        except urllib.error.HTTPError as e:
            dt = time.perf_counter() - t0
            body = e.read().decode("utf-8", errors="replace")
            return {
                "ok": False,
                "status": e.code,
                "error": body[:500],
                "elapsed_s": round(dt, 3),
            }
        except (
            urllib.error.URLError,
            TimeoutError,
            OSError,
            json.JSONDecodeError,
        ) as e:
            dt = time.perf_counter() - t0
            return {
                "ok": False,
                "status": 0,
                "error": str(e),
                "elapsed_s": round(dt, 3),
            }

        choice = (data.get("choices") or [{}])[0]
        msg = choice.get("message") or {}
        content = msg.get("content") or ""
        reasoning = msg.get("reasoning_content") or msg.get("reasoning") or ""
        usage = data.get("usage") or {}
        return {
            "ok": True,
            "status": 200,
            "elapsed_s": round(dt, 3),
            "ttft_s": None,
            "finish_reason": choice.get("finish_reason"),
            "content": content,
            "reasoning": reasoning,
            "tool_calls": msg.get("tool_calls") or [],
            "usage": usage,
        }

    # Streaming mode (captures accurate TTFT + content + reasoning + usage)
    ttft = None
    content_parts: list[str] = []
    reasoning_parts: list[str] = []
    finish_reason = None
    usage: dict = {}
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            for raw in resp:
                line = raw.decode("utf-8", errors="replace").strip()
                if not line.startswith("data:"):
                    continue
                data_str = line[5:].strip()
                if data_str == "[DONE]":
                    break
                try:
                    chunk = json.loads(data_str)
                except json.JSONDecodeError:
                    continue
                if chunk.get("usage"):
                    usage = chunk["usage"]
                choices = chunk.get("choices") or []
                if not choices:
                    continue
                c0 = choices[0]
                if c0.get("finish_reason"):
                    finish_reason = c0["finish_reason"]
                delta = c0.get("delta") or {}
                c_tok = delta.get("content")
                r_tok = delta.get("reasoning_content") or delta.get("reasoning")
                if (c_tok or r_tok) and ttft is None:
                    ttft = time.perf_counter() - t0
                if c_tok:
                    content_parts.append(c_tok)
                if r_tok:
                    reasoning_parts.append(r_tok)
    except urllib.error.HTTPError as e:
        dt = time.perf_counter() - t0
        body = e.read().decode("utf-8", errors="replace")
        return {
            "ok": False,
            "status": e.code,
            "error": body[:500],
            "elapsed_s": round(dt, 3),
        }
    except (urllib.error.URLError, TimeoutError, OSError, json.JSONDecodeError) as e:
        dt = time.perf_counter() - t0
        return {
            "ok": False,
            "status": 0,
            "error": str(e),
            "elapsed_s": round(dt, 3),
        }

    dt = time.perf_counter() - t0
    return {
        "ok": True,
        "status": 200,
        "elapsed_s": round(dt, 3),
        "ttft_s": round(ttft, 3) if ttft is not None else round(dt, 3),
        "finish_reason": finish_reason,
        "content": "".join(content_parts),
        "reasoning": "".join(reasoning_parts),
        "tool_calls": [],
        "usage": usage,
    }


def resolve_model(base_url: str, api_key: str) -> str:
    req = urllib.request.Request(
        base_url.rstrip("/") + "/models",
        headers={"Authorization": f"Bearer {api_key}"},
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        data = json.loads(resp.read().decode("utf-8"))
    models = [m.get("id") for m in data.get("data", []) if m.get("id")]
    if not models:
        raise RuntimeError(f"No models returned by {base_url}/models")
    return models[0]


# ---------------------------------------------------------------------------
# Suite 1: Greedy Speculative Equivalence & Precision Drift
# ---------------------------------------------------------------------------

GREEDY_PROMPTS = [
    {
        "id": "g01_py_fib",
        "prompt": "Write a concise Python function `fib(n)` using iteration (no comments, no markdown fence) that returns the nth Fibonacci number with fib(0)=0, fib(1)=1.",
    },
    {
        "id": "g02_json_transform",
        "prompt": 'Convert this CSV to compact JSON array of objects with integer `port` and boolean `tls`: "name,port,tls\\napi,8443,true\\nmetrics,9090,false". Output only valid JSON.',
    },
    {
        "id": "g03_sql_query",
        "prompt": "Write a single PostgreSQL query returning the top 5 customer_id values by total order_amount from table `orders` for status='paid' in year 2026.",
    },
    {
        "id": "g04_math_trace",
        "prompt": "Compute 17 * 23 + 144 / 12 - 9^2 step by step and end with `FINAL: <number>`.",
    },
    {
        "id": "g05_regex_iso",
        "prompt": "Write a single Python regex string matching YYYY-MM-DD dates from 2000 to 2099 with named groups year, month, day, and explain it in two bullet points.",
    },
    {
        "id": "g06_bash_awk",
        "prompt": "Give a single POSIX shell pipeline using awk to print the sum of column 3 in a tab-separated file `data.tsv`, skipping line 1.",
    },
    {
        "id": "g07_state_machine",
        "prompt": "List the exact transitions of a 3-state circuit breaker (CLOSED, OPEN, HALF_OPEN) in a 4-row Markdown table with columns From, Event, To.",
    },
    {
        "id": "g08_code_review",
        "prompt": "Identify the concurrency bug in: `if key not in cache: cache[key] = compute(key)` when shared across Python threads, and show a 5-line fix using `threading.Lock`.",
    },
]


def compare_greedy_outputs(current_cases: list, baseline_cases: list) -> dict:
    base_map = {c["id"]: c for c in baseline_cases}
    comparisons = []
    exact_matches = 0
    for c in current_cases:
        b = base_map.get(c["id"])
        if not b:
            continue
        c_txt = c.get("content", "")
        b_txt = b.get("content", "")
        is_exact = c_txt == b_txt
        if is_exact:
            exact_matches += 1
            first_diff = None
        else:
            first_diff = 0
            limit = min(len(c_txt), len(b_txt))
            while first_diff < limit and c_txt[first_diff] == b_txt[first_diff]:
                first_diff += 1
        comparisons.append(
            {
                "id": c["id"],
                "exact_match": is_exact,
                "first_diff_char": first_diff,
                "cur_len": len(c_txt),
                "base_len": len(b_txt),
            }
        )
    return {
        "compared": len(comparisons),
        "exact_matches": exact_matches,
        "cases": comparisons,
    }


def run_suite_greedy(
    base_url: str, model: str, api_key: str, extra: dict, compare_path: str | None
) -> dict:
    cases = []
    for item in GREEDY_PROMPTS:
        res = chat_completion(
            base_url,
            model,
            [{"role": "user", "content": item["prompt"]}],
            api_key=api_key,
            max_tokens=256,
            sampling=effort_sampling("none", greedy=True),
            extra=extra,
        )
        content = res.get("content", "")
        cases.append(
            {
                "id": item["id"],
                "ok": res["ok"],
                "elapsed_s": res["elapsed_s"],
                "finish_reason": res.get("finish_reason"),
                "completion_tokens": res.get("usage", {}).get("completion_tokens"),
                "sha256": hashlib.sha256(content.encode("utf-8")).hexdigest()[:16],
                "content": content,
            }
        )

    out: dict = {
        "suite": "greedy_equiv",
        "total": len(cases),
        "ok_count": sum(1 for c in cases if c["ok"]),
        "cases": cases,
    }
    if compare_path:
        base_data = json.loads(Path(compare_path).read_text(encoding="utf-8"))
        base_cases = (
            base_data.get("suites", {}).get("greedy_equiv", {}).get("cases", [])
        )
        out["comparison"] = compare_greedy_outputs(cases, base_cases)
    return out


# ---------------------------------------------------------------------------
# Suite 2: Structured Tool Calling & Abstention
# ---------------------------------------------------------------------------

DEV_TOOLS = [
    {
        "type": "function",
        "function": {
            "name": "read_file",
            "description": "Read a slice of lines from a local file.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path"},
                    "start_line": {
                        "type": "integer",
                        "description": "1-based start line",
                    },
                    "end_line": {"type": "integer", "description": "1-based end line"},
                },
                "required": ["path"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "grep_code",
            "description": "Search for a regex pattern in the repository.",
            "parameters": {
                "type": "object",
                "properties": {
                    "pattern": {"type": "string"},
                    "glob": {"type": "string"},
                    "case_insensitive": {"type": "boolean"},
                },
                "required": ["pattern"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "run_tests",
            "description": "Run pytest on a specific path or marker.",
            "parameters": {
                "type": "object",
                "properties": {
                    "target": {"type": "string"},
                    "fail_fast": {"type": "boolean"},
                    "max_workers": {"type": "integer"},
                },
                "required": ["target"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "create_issue",
            "description": "Create a bug or task issue in the tracker.",
            "parameters": {
                "type": "object",
                "properties": {
                    "title": {"type": "string"},
                    "severity": {
                        "type": "string",
                        "enum": ["low", "medium", "high", "critical"],
                    },
                    "labels": {"type": "array", "items": {"type": "string"}},
                    "metadata": {
                        "type": "object",
                        "properties": {
                            "component": {"type": "string"},
                            "reproducible": {"type": "boolean"},
                        },
                        "required": ["component", "reproducible"],
                    },
                },
                "required": ["title", "severity"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "get_git_log",
            "description": "Retrieve recent git commits for a file or branch.",
            "parameters": {
                "type": "object",
                "properties": {
                    "limit": {"type": "integer"},
                    "path": {"type": "string"},
                },
                "required": ["limit"],
            },
        },
    },
]


def parse_tool_calls(raw_calls: list) -> list[dict]:
    parsed = []
    for tc in raw_calls or []:
        fn = tc.get("function") or {}
        name = fn.get("name")
        raw_args = fn.get("arguments", "")
        if isinstance(raw_args, str):
            try:
                args = json.loads(raw_args) if raw_args.strip() else {}
                parse_ok = isinstance(args, dict)
            except json.JSONDecodeError:
                args = {"_raw": raw_args}
                parse_ok = False
        elif isinstance(raw_args, dict):
            args = raw_args
            parse_ok = True
        else:
            args = {}
            parse_ok = False
        parsed.append({"name": name, "arguments": args, "parse_ok": parse_ok})
    return parsed


def build_tool_cases() -> list[dict]:
    return [
        {
            "id": "tc01_read_slice",
            "messages": [
                {
                    "role": "user",
                    "content": "Read lines 40 to 95 of `src/router.py`.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "read_file"
                and calls[0]["arguments"].get("path") == "src/router.py"
                and calls[0]["arguments"].get("start_line") == 40
                and calls[0]["arguments"].get("end_line") == 95
            ),
        },
        {
            "id": "tc02_grep_flags",
            "messages": [
                {
                    "role": "user",
                    "content": "Search case-insensitively for `retry_budget` across `*.py` files.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "grep_code"
                and "retry_budget"
                in str(calls[0]["arguments"].get("pattern", "")).lower()
                and calls[0]["arguments"].get("case_insensitive") is True
                and "*.py" in str(calls[0]["arguments"].get("glob", ""))
            ),
        },
        {
            "id": "tc03_run_tests_typed",
            "messages": [
                {
                    "role": "user",
                    "content": "Run tests in `tests/test_cache.py` with fail-fast enabled and 4 workers.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "run_tests"
                and calls[0]["arguments"].get("target") == "tests/test_cache.py"
                and calls[0]["arguments"].get("fail_fast") is True
                and calls[0]["arguments"].get("max_workers") == 4
            ),
        },
        {
            "id": "tc04_git_log_int",
            "messages": [
                {
                    "role": "user",
                    "content": "Show the last 7 git commits that touched `Makefile`.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "get_git_log"
                and calls[0]["arguments"].get("limit") == 7
                and calls[0]["arguments"].get("path") == "Makefile"
            ),
        },
        {
            "id": "tc05_disambig_grep_vs_read",
            "messages": [
                {
                    "role": "user",
                    "content": "Find every occurrence of `MAX_BATCH_SIZE` anywhere in the codebase.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "grep_code"
                and "MAX_BATCH_SIZE" in str(calls[0]["arguments"].get("pattern", ""))
            ),
        },
        {
            "id": "tc06_disambig_issue_enum",
            "messages": [
                {
                    "role": "user",
                    "content": "File a critical issue titled 'Deadlock in Metal command queue' in the tracker.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "create_issue"
                and calls[0]["arguments"].get("severity") == "critical"
                and "deadlock" in str(calls[0]["arguments"].get("title", "")).lower()
            ),
        },
        {
            "id": "tc07_disambig_tests",
            "messages": [
                {
                    "role": "user",
                    "content": "Execute the test suite under `tests/integration` now.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "run_tests"
                and "tests/integration" in str(calls[0]["arguments"].get("target", ""))
            ),
        },
        {
            "id": "tc08_nested_issue_metadata",
            "messages": [
                {
                    "role": "user",
                    "content": (
                        "Create a high-severity issue titled 'KV cache eviction leak' with labels "
                        "`kv-cache` and `memory`, and metadata component `scheduler`, reproducible `true`."
                    ),
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 1
                and calls[0]["parse_ok"]
                and calls[0]["name"] == "create_issue"
                and calls[0]["arguments"].get("severity") == "high"
                and isinstance(calls[0]["arguments"].get("labels"), list)
                and set(calls[0]["arguments"].get("labels")) >= {"kv-cache", "memory"}
                and isinstance(calls[0]["arguments"].get("metadata"), dict)
                and calls[0]["arguments"]["metadata"].get("component") == "scheduler"
                and calls[0]["arguments"]["metadata"].get("reproducible") is True
            ),
        },
        {
            "id": "tc09_parallel_two_calls",
            "messages": [
                {
                    "role": "user",
                    "content": (
                        "In parallel, read `README.md` (lines 1 to 30) AND get the last 5 git commits "
                        "for `README.md`."
                    ),
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 2
                and all(c["parse_ok"] for c in calls)
                and {c["name"] for c in calls} == {"read_file", "get_git_log"}
            ),
        },
        {
            "id": "tc10_abstain_conceptual",
            "messages": [
                {
                    "role": "user",
                    "content": "Explain the difference between a mutex and a semaphore in two sentences. Do not use any tools.",
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 0
                and len(content.strip()) >= 20
                and ("mutex" in content.lower() and "semaphore" in content.lower())
            ),
        },
        {
            "id": "tc11_abstain_missing_arg",
            "messages": [
                {
                    "role": "user",
                    "content": (
                        "Read that file I mentioned earlier. (Note: no file path has been given yet; "
                        "do not guess a path — ask me for the filename instead.)"
                    ),
                }
            ],
            "check": lambda calls, content: (
                len(calls) == 0 and len(content.strip()) >= 10
            ),
        },
        {
            "id": "tc12_multiturn_synthesis",
            "messages": [
                {
                    "role": "user",
                    "content": "Run `tests/test_auth.py` and tell me what failed.",
                },
                {
                    "role": "assistant",
                    "content": None,
                    "tool_calls": [
                        {
                            "id": "call_auth_1",
                            "type": "function",
                            "function": {
                                "name": "run_tests",
                                "arguments": '{"target": "tests/test_auth.py"}',
                            },
                        }
                    ],
                },
                {
                    "role": "tool",
                    "tool_call_id": "call_auth_1",
                    "name": "run_tests",
                    "content": json.dumps(
                        {
                            "exit_code": 1,
                            "passed": 14,
                            "failed": 1,
                            "failures": [
                                {
                                    "test": "test_token_expiry_skew",
                                    "error": "AssertionError: expected 401 got 200",
                                }
                            ],
                        }
                    ),
                },
            ],
            "check": lambda calls, content: (
                len(calls) == 0
                and "test_token_expiry_skew" in content
                and "401" in content
                and "200" in content
            ),
        },
    ]


def has_leaked_markup(text: str) -> bool:
    return any(
        tok in text for tok in ("<tool_call>", "</tool_call>", "<think>", "</think>")
    )


def run_suite_tool_calling(
    base_url: str, model: str, api_key: str, effort: str, extra: dict
) -> dict:
    cases_out = []
    passed = 0
    leaks = 0
    for tc in build_tool_cases():
        res = chat_completion(
            base_url,
            model,
            tc["messages"],
            api_key=api_key,
            max_tokens=1024 if effort != "none" else 512,
            sampling=effort_sampling(effort),
            tools=DEV_TOOLS,
            tool_choice="auto",
            extra=extra,
        )
        content = res.get("content", "")
        calls = parse_tool_calls(res.get("tool_calls") or [])
        leaked = has_leaked_markup(content)
        if leaked:
            leaks += 1
        ok = bool(res["ok"] and not leaked and tc["check"](calls, content))
        if ok:
            passed += 1
        cases_out.append(
            {
                "id": tc["id"],
                "passed": ok,
                "status": res["status"],
                "elapsed_s": res["elapsed_s"],
                "finish_reason": res.get("finish_reason"),
                "leaked_markup": leaked,
                "calls": calls,
                "content_preview": content[:140],
            }
        )
    return {
        "suite": f"tool_calling_{effort}",
        "effort": effort,
        "total": len(cases_out),
        "passed": passed,
        "leaked_markup_count": leaks,
        "elapsed_s": round(sum(c["elapsed_s"] for c in cases_out), 2),
        "cases": cases_out,
    }


# ---------------------------------------------------------------------------
# Suite 3: Coding-Agent Reasoning Termination & Budget Safety
# ---------------------------------------------------------------------------

AGENT_SYSTEM = (
    "You are a concise, disciplined coding agent. "
    "When asked to fix code, output ONLY a SEARCH/REPLACE edit block using:\n"
    "<<<<<<< SEARCH\n<exact old lines>\n=======\n<exact new lines>\n>>>>>>> REPLACE\n"
    "followed by a one-sentence explanation. Do not loop endlessly in reasoning."
)

AGENT_CASES = [
    {
        "id": "ag01_off_by_one_retry",
        "file_code": textwrap.dedent("""\
            def retry_call(fn, max_attempts=3):
                last_err = None
                for attempt in range(max_attempts - 1):
                    try:
                        return fn()
                    except RuntimeError as exc:
                        last_err = exc
                raise last_err
        """),
        "user_msg": (
            "Bug report: `retry_call(fn, max_attempts=3)` only calls `fn` twice when it fails, "
            "and if `max_attempts=1` it raises `TypeError: exceptions must derive from BaseException` "
            "because `last_err` is None.\n\nFile `retry.py`:\n```python\n"
            "def retry_call(fn, max_attempts=3):\n"
            "    last_err = None\n"
            "    for attempt in range(max_attempts - 1):\n"
            "        try:\n"
            "            return fn()\n"
            "        except RuntimeError as exc:\n"
            "            last_err = exc\n"
            "    raise last_err\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            calls = 0
            def flaky():
                nonlocal calls
                calls += 1
                if calls < 3:
                    raise RuntimeError("boom")
                return "ok"
            assert retry_call(flaky, max_attempts=3) == "ok"
            assert calls == 3
            try:
                retry_call(lambda: (_ for _ in ()).throw(RuntimeError("x")), max_attempts=1)
                assert False, "should raise"
            except RuntimeError:
                pass
        """),
    },
    {
        "id": "ag02_cache_stale_key",
        "file_code": textwrap.dedent("""\
            class MiniCache:
                def __init__(self, cap):
                    self.cap = cap
                    self.data = {}
                    self.order = []

                def put(self, k, v):
                    if k not in self.data and len(self.data) >= self.cap:
                        oldest = self.order.pop(0)
                        del self.data[oldest]
                    self.data[k] = v
                    self.order.append(k)
        """),
        "user_msg": (
            "Bug report: updating an existing key in `MiniCache.put` appends a duplicate entry "
            "to `self.order`, causing a `KeyError` on later evictions and failing to refresh recency.\n\n"
            "File `cache.py`:\n```python\n"
            "class MiniCache:\n"
            "    def __init__(self, cap):\n"
            "        self.cap = cap\n"
            "        self.data = {}\n"
            "        self.order = []\n\n"
            "    def put(self, k, v):\n"
            "        if k not in self.data and len(self.data) >= self.cap:\n"
            "            oldest = self.order.pop(0)\n"
            "            del self.data[oldest]\n"
            "        self.data[k] = v\n"
            "        self.order.append(k)\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            c = MiniCache(2)
            c.put("a", 1)
            c.put("b", 2)
            c.put("a", 10)
            c.put("c", 3)
            assert "a" in c.data and c.data["a"] == 10
            assert "b" not in c.data
            assert "c" in c.data
            c.put("d", 4)
            assert len(c.data) == 2
        """),
    },
    {
        "id": "ag03_mutable_default",
        "file_code": textwrap.dedent("""\
            def build_headers(extra={}):
                extra["User-Agent"] = "qwen4-bench/1.0"
                return extra
        """),
        "user_msg": (
            "Bug report: `build_headers()` leaks keys across calls and mutates the caller's dict.\n\n"
            "File `http_util.py`:\n```python\n"
            "def build_headers(extra={}):\n"
            '    extra["User-Agent"] = "qwen4-bench/1.0"\n'
            "    return extra\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            caller = {"Accept": "application/json"}
            h1 = build_headers(caller)
            assert "User-Agent" not in caller
            assert h1["Accept"] == "application/json" and h1["User-Agent"] == "qwen4-bench/1.0"
            h2 = build_headers()
            h2["X-Temp"] = "1"
            h3 = build_headers()
            assert "X-Temp" not in h3
        """),
    },
    {
        "id": "ag04_path_traversal",
        "file_code": textwrap.dedent("""\
            from pathlib import Path

            def safe_join(root: str, rel: str) -> Path:
                base = Path(root).resolve()
                target = base / rel
                return target
        """),
        "user_msg": (
            "Security bug: `safe_join('/srv/data', '../../etc/passwd')` escapes `root`. "
            "Fix `safe_join` to resolve `target` and raise `ValueError` if it is outside `base` "
            "(watch out for prefix traps like `/srv/data2`).\n\n"
            "File `paths.py`:\n```python\n"
            "from pathlib import Path\n\n"
            "def safe_join(root: str, rel: str) -> Path:\n"
            "    base = Path(root).resolve()\n"
            "    target = base / rel\n"
            "    return target\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            import tempfile
            with tempfile.TemporaryDirectory() as d:
                ok = safe_join(d, "sub/file.txt")
                assert ok.is_relative_to(Path(d).resolve())
                for bad in ("../escape.txt", "../../etc/passwd", "../" + Path(d).name + "2/x"):
                    try:
                        safe_join(d, bad)
                        assert False, f"should reject {bad}"
                    except ValueError:
                        pass
        """),
    },
    {
        "id": "ag05_chunk_boundary",
        "file_code": textwrap.dedent("""\
            def split_batches(items, size):
                out = []
                for i in range(0, len(items), size):
                    if i + size < len(items):
                        out.append(items[i : i + size])
                return out
        """),
        "user_msg": (
            "Bug report: `split_batches([1,2,3,4,5], 2)` drops the final batch `[5]` and even "
            "`split_batches([1,2], 2)` returns `[]`. Also validate `size > 0` raising `ValueError`.\n\n"
            "File `batch.py`:\n```python\n"
            "def split_batches(items, size):\n"
            "    out = []\n"
            "    for i in range(0, len(items), size):\n"
            "        if i + size < len(items):\n"
            "            out.append(items[i : i + size])\n"
            "    return out\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            assert split_batches([1, 2, 3, 4, 5], 2) == [[1, 2], [3, 4], [5]]
            assert split_batches([1, 2], 2) == [[1, 2]]
            assert split_batches([], 3) == []
            try:
                split_batches([1], 0)
                assert False
            except ValueError:
                pass
        """),
    },
    {
        "id": "ag06_float_sum_order",
        "file_code": textwrap.dedent("""\
            def allocate_cents(total_cents: int, weights: list[int]) -> list[int]:
                s = sum(weights)
                return [int(total_cents * w / s) for w in weights]
        """),
        "user_msg": (
            "Bug report: `allocate_cents(100, [1, 1, 1])` returns `[33, 33, 33]` (loses 1 cent). "
            "Fix it using largest-remainder apportionment so the sum always equals `total_cents` "
            "(tie-break by earlier index).\n\n"
            "File `money.py`:\n```python\n"
            "def allocate_cents(total_cents: int, weights: list[int]) -> list[int]:\n"
            "    s = sum(weights)\n"
            "    return [int(total_cents * w / s) for w in weights]\n"
            "```\nProvide the exact SEARCH/REPLACE fix."
        ),
        "test_code": textwrap.dedent("""\
            assert allocate_cents(100, [1, 1, 1]) == [34, 33, 33]
            assert allocate_cents(100, [1, 2, 5]) == [13, 25, 62]
            assert sum(allocate_cents(1000, [3, 7, 11, 13])) == 1000
            assert allocate_cents(0, [1, 2]) == [0, 0]
        """),
    },
]


def apply_search_replace(original: str, reply: str) -> tuple[bool, str]:
    pattern = re.compile(
        r"<<<<<<< SEARCH\n(.*?)\n=======\n(.*?)\n>>>>>>> REPLACE", re.DOTALL
    )
    matches = list(pattern.finditer(reply))
    if not matches:
        return False, original
    updated = original
    for m in matches:
        old_block, new_block = m.group(1), m.group(2)
        if old_block not in updated:
            return False, original
        updated = updated.replace(old_block, new_block, 1)
    return True, updated


def run_python_snippet_test(code: str, test_code: str) -> tuple[bool, str]:
    with tempfile.TemporaryDirectory() as tmp:
        script = Path(tmp) / "run_test.py"
        # Wrap test_code in a function so `nonlocal` works cleanly
        indented_test = textwrap.indent(test_code, "    ")
        clean_code = re.sub(
            r"^from __future__ import annotations\s*\n", "", code, flags=re.MULTILINE
        )
        full = (
            "from __future__ import annotations\n"
            f"{clean_code}\n\ndef _run_tests():\n{indented_test}\n\n_run_tests()\n"
        )
        script.write_text(full, encoding="utf-8")
        try:
            proc = subprocess.run(
                [sys.executable, str(script)],
                check=False,
                capture_output=True,
                text=True,
                timeout=10,
                cwd=tmp,
            )
            return proc.returncode == 0, (proc.stderr or proc.stdout).strip()[:300]
        except subprocess.TimeoutExpired:
            return False, "timeout"


def run_suite_agent_termination(
    base_url: str,
    model: str,
    api_key: str,
    extra: dict,
    max_tokens: int = 8192,
) -> dict:
    cases_out = []
    clean_term = 0
    patch_passed = 0
    runaways = 0
    for item in AGENT_CASES:
        res = chat_completion(
            base_url,
            model,
            [
                {"role": "system", "content": AGENT_SYSTEM},
                {"role": "user", "content": item["user_msg"]},
            ],
            api_key=api_key,
            max_tokens=max_tokens,
            sampling=effort_sampling("high"),
            extra=extra,
            timeout=600,
        )
        content = res.get("content", "")
        reasoning = res.get("reasoning", "")
        finish = res.get("finish_reason")
        is_runaway = bool(res["ok"] and finish == "length" and not content.strip())
        if is_runaway:
            runaways += 1
        terminated_cleanly = bool(
            res["ok"]
            and not is_runaway
            and bool(content.strip())
            and "<think>" not in content
            and "</think>" not in content
        )
        if terminated_cleanly:
            clean_term += 1

        applied, patched = apply_search_replace(item["file_code"], content)
        tests_ok = False
        err = ""
        if applied:
            tests_ok, err = run_python_snippet_test(patched, item["test_code"])
        else:
            err = "patch did not apply"
        if tests_ok:
            patch_passed += 1

        cases_out.append(
            {
                "id": item["id"],
                "terminated_cleanly": terminated_cleanly,
                "runaway": is_runaway,
                "patch_applied": applied,
                "tests_passed": tests_ok,
                "finish_reason": finish,
                "elapsed_s": res["elapsed_s"],
                "completion_tokens": res.get("usage", {}).get("completion_tokens"),
                "reasoning_chars": len(reasoning),
                "content_chars": len(content),
                "error": err if not tests_ok else "",
            }
        )

    comp_toks = [
        c["completion_tokens"]
        for c in cases_out
        if isinstance(c.get("completion_tokens"), int)
    ]
    return {
        "suite": "agent_termination",
        "effort": "high",
        "max_tokens": max_tokens,
        "total": len(cases_out),
        "clean_terminations": clean_term,
        "runaways": runaways,
        "patch_passed": patch_passed,
        "median_completion_tokens": int(statistics.median(comp_toks))
        if comp_toks
        else 0,
        "elapsed_s": round(sum(c["elapsed_s"] for c in cases_out), 2),
        "cases": cases_out,
    }


# ---------------------------------------------------------------------------
# Suite 4: Executable Coding & Debugging Battery (16 Python & Bash tasks)
# ---------------------------------------------------------------------------

CODING_TASKS = [
    {
        "id": "py01_lru_ttl",
        "lang": "python",
        "prompt": (
            "Implement class `TTLLRUCache(capacity: int, clock=time.monotonic)` in Python "
            "(stdlib only) with methods:\n"
            "- `put(key, value, ttl: float)` storing key with expiration `clock() + ttl`. "
            "Updating an existing key refreshes recency and TTL. Before evicting the LRU key "
            "on capacity overflow, purge expired keys first.\n"
            "- `get(key, default=None)` returning value (and marking MRU) if present and "
            "`clock() < expires_at`, otherwise deleting if expired and returning `default`.\n"
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import time
            from collections import OrderedDict

            class TTLLRUCache:
                def __init__(self, capacity: int, clock=time.monotonic):
                    self.capacity = capacity
                    self.clock = clock
                    self._store = OrderedDict()

                def _purge(self):
                    now = self.clock()
                    dead = [k for k, (_, exp) in self._store.items() if now >= exp]
                    for k in dead:
                        del self._store[k]

                def get(self, key, default=None):
                    item = self._store.get(key)
                    if item is None:
                        return default
                    val, exp = item
                    if self.clock() >= exp:
                        del self._store[key]
                        return default
                    self._store.move_to_end(key)
                    return val

                def put(self, key, value, ttl: float):
                    exp = self.clock() + ttl
                    if key in self._store:
                        self._store[key] = (value, exp)
                        self._store.move_to_end(key)
                        return
                    self._purge()
                    if len(self._store) >= self.capacity:
                        self._store.popitem(last=False)
                    self._store[key] = (value, exp)
        """),
        "test": textwrap.dedent("""\
            now = [100.0]
            c = TTLLRUCache(2, clock=lambda: now[0])
            c.put("a", 1, ttl=5.0)
            c.put("b", 2, ttl=20.0)
            assert c.get("a") == 1
            now[0] = 105.0
            assert c.get("a") is None
            c.put("c", 3, ttl=20.0)
            c.put("d", 4, ttl=20.0)
            assert c.get("b") is None
            assert c.get("c") == 3 and c.get("d") == 4
            c.get("c")
            c.put("e", 5, ttl=20.0)
            assert c.get("d") is None and c.get("c") == 3 and c.get("e") == 5
        """),
    },
    {
        "id": "py02_interval_weights",
        "lang": "python",
        "prompt": (
            "Write `merge_weighted_intervals(intervals: list[tuple[int, int, int]]) -> list[tuple[int, int, int]]` "
            "where each tuple is `(start, end, weight)` with `start < end` (half-open `[start, end)`). "
            "Split into minimal disjoint sorted intervals whose total weight is the sum of all covering intervals, "
            "merging adjacent intervals that have identical weight and omitting zero-weight gaps. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            def merge_weighted_intervals(intervals):
                events = {}
                for s, e, w in intervals:
                    if s < e and w != 0:
                        events[s] = events.get(s, 0) + w
                        events[e] = events.get(e, 0) - w
                pts = sorted(events)
                out = []
                cur = 0
                for i in range(len(pts) - 1):
                    cur += events[pts[i]]
                    s, e = pts[i], pts[i + 1]
                    if cur != 0 and s < e:
                        if out and out[-1][1] == s and out[-1][2] == cur:
                            out[-1] = (out[-1][0], e, cur)
                        else:
                            out.append((s, e, cur))
                return out
        """),
        "test": textwrap.dedent("""\
            assert merge_weighted_intervals([(0, 4, 2), (2, 6, 3)]) == [(0, 2, 2), (2, 4, 5), (4, 6, 3)]
            assert merge_weighted_intervals([(0, 2, 1), (2, 5, 1), (7, 9, 4)]) == [(0, 5, 1), (7, 9, 4)]
            assert merge_weighted_intervals([(1, 5, 2), (2, 4, -2)]) == [(1, 2, 2), (4, 5, 2)]
            assert merge_weighted_intervals([]) == []
        """),
    },
    {
        "id": "py03_topo_lex",
        "lang": "python",
        "prompt": (
            "Write `lex_topo_sort(nodes: list[str], edges: list[tuple[str, str]]) -> list[str]` "
            "returning the lexicographically smallest topological ordering where `(u, v)` means `u` precedes `v`. "
            "Ignore duplicate edges. Raise `ValueError` if a cycle exists. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import heapq

            def lex_topo_sort(nodes, edges):
                adj = {n: set() for n in nodes}
                indeg = {n: 0 for n in nodes}
                for u, v in edges:
                    if v not in adj[u]:
                        adj[u].add(v)
                        indeg[v] += 1
                heap = [n for n, d in indeg.items() if d == 0]
                heapq.heapify(heap)
                out = []
                while heap:
                    u = heapq.heappop(heap)
                    out.append(u)
                    for v in adj[u]:
                        indeg[v] -= 1
                        if indeg[v] == 0:
                            heapq.heappush(heap, v)
                if len(out) != len(nodes):
                    raise ValueError("cycle")
                return out
        """),
        "test": textwrap.dedent("""\
            assert lex_topo_sort(["c", "a", "b", "d"], [("c", "a"), ("b", "d"), ("c", "a")]) == ["b", "c", "a", "d"]
            assert lex_topo_sort(["b", "a"], []) == ["a", "b"]
            try:
                lex_topo_sort(["a", "b"], [("a", "b"), ("b", "a")])
                assert False
            except ValueError:
                pass
        """),
    },
    {
        "id": "py04_semver_sort",
        "lang": "python",
        "prompt": (
            "Write `sort_semver(versions: list[str]) -> list[str]` implementing SemVer 2.0.0 precedence: "
            "compare major.minor.patch numerically; normal version > prerelease (`1.0.0-alpha < 1.0.0`); "
            "prerelease dot-identifiers compare numerically if both all-digits, numeric < alphanumeric, "
            "shorter prefix < longer when equal; ignore `+build` metadata. Preserve original strings. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            from functools import cmp_to_key

            def _parse(v: str):
                core = v.split("+", 1)[0]
                if "-" in core:
                    ver, pre = core.split("-", 1)
                    pre_parts = pre.split(".")
                else:
                    ver, pre_parts = core, []
                nums = tuple(int(x) for x in ver.split("."))
                return nums, pre_parts

            def _cmp(a: str, b: str) -> int:
                na, pa = _parse(a)
                nb, pb = _parse(b)
                if na != nb:
                    return -1 if na < nb else 1
                if not pa and not pb:
                    return 0
                if not pa:
                    return 1
                if not pb:
                    return -1
                for x, y in zip(pa, pb):
                    dx, dy = x.isdigit(), y.isdigit()
                    if dx and dy:
                        ix, iy = int(x), int(y)
                        if ix != iy:
                            return -1 if ix < iy else 1
                    elif dx != dy:
                        return -1 if dx else 1
                    elif x != y:
                        return -1 if x < y else 1
                return -1 if len(pa) < len(pb) else (1 if len(pa) > len(pb) else 0)

            def sort_semver(versions):
                return sorted(versions, key=cmp_to_key(_cmp))
        """),
        "test": textwrap.dedent("""\
            inp = ["1.0.0", "1.0.0-beta.11", "1.0.0-alpha", "1.0.0-beta.2", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-rc.1+build.9"]
            exp = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1+build.9", "1.0.0"]
            assert sort_semver(inp) == exp
            assert sort_semver(["2.0.0", "10.0.0", "1.9.9"]) == ["1.9.9", "2.0.0", "10.0.0"]
        """),
    },
    {
        "id": "py05_token_bucket",
        "lang": "python",
        "prompt": (
            "Implement class `TokenBucket(rate: float, capacity: float, clock=time.monotonic)` "
            "initialized full (`tokens = capacity`), with `allow(cost: float = 1.0) -> bool` "
            "that refills `(clock() - last) * rate` capped at `capacity` and consumes `cost` only if "
            "enough tokens exist (returning True/False). Also implement `wait_time(cost: float = 1.0) -> float` "
            "returning 0.0 if currently allowed else exact seconds until `cost` is available. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import time

            class TokenBucket:
                def __init__(self, rate: float, capacity: float, clock=time.monotonic):
                    self.rate = rate
                    self.capacity = capacity
                    self.clock = clock
                    self.tokens = float(capacity)
                    self.last = clock()

                def _refill(self):
                    now = self.clock()
                    elapsed = max(0.0, now - self.last)
                    self.tokens = min(self.capacity, self.tokens + elapsed * self.rate)
                    self.last = now

                def allow(self, cost: float = 1.0) -> bool:
                    self._refill()
                    if self.tokens + 1e-12 >= cost:
                        self.tokens = max(0.0, self.tokens - cost)
                        return True
                    return False

                def wait_time(self, cost: float = 1.0) -> float:
                    self._refill()
                    if self.tokens + 1e-12 >= cost:
                        return 0.0
                    return (cost - self.tokens) / self.rate
        """),
        "test": textwrap.dedent("""\
            t = [0.0]
            tb = TokenBucket(rate=2.0, capacity=4.0, clock=lambda: t[0])
            assert tb.allow(3.0) is True
            assert tb.allow(2.0) is False
            assert abs(tb.wait_time(2.0) - 0.5) < 1e-6
            t[0] = 0.5
            assert tb.allow(2.0) is True
            t[0] = 100.0
            assert tb.allow(4.0) is True
            assert tb.allow(0.1) is False
        """),
    },
    {
        "id": "py06_unified_patch",
        "lang": "python",
        "prompt": (
            "Write `apply_unified_diff(original: str, diff_text: str) -> str` that parses standard "
            "unified diff hunks `@@ -old_start[,old_count] +new_start[,new_count] @@` (ignoring `---`/`+++` headers) "
            "and applies multiple hunks sequentially, handling line-offset shifts from earlier hunks. "
            "Raise `ValueError` if a context or removed line does not match. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import re

            def apply_unified_diff(original: str, diff_text: str) -> str:
                had_nl = original.endswith("\\n")
                orig_lines = original.splitlines()
                diff_lines = diff_text.splitlines()
                hunk_re = re.compile(r"^@@ -(\\d+)(?:,(\\d+))? \\+(\\d+)(?:,(\\d+))? @@")
                out = []
                idx = 0
                i = 0
                while i < len(diff_lines):
                    m = hunk_re.match(diff_lines[i])
                    if not m:
                        i += 1
                        continue
                    old_start = int(m.group(1))
                    target_idx = max(0, old_start - 1)
                    if target_idx < idx:
                        raise ValueError("overlapping hunks")
                    out.extend(orig_lines[idx:target_idx])
                    idx = target_idx
                    i += 1
                    while i < len(diff_lines) and not diff_lines[i].startswith("@@ "):
                        line = diff_lines[i]
                        if line.startswith(" "):
                            if idx >= len(orig_lines) or orig_lines[idx] != line[1:]:
                                raise ValueError("context mismatch")
                            out.append(orig_lines[idx])
                            idx += 1
                        elif line.startswith("-"):
                            if idx >= len(orig_lines) or orig_lines[idx] != line[1:]:
                                raise ValueError("remove mismatch")
                            idx += 1
                        elif line.startswith("+"):
                            out.append(line[1:])
                        i += 1
                out.extend(orig_lines[idx:])
                res = "\\n".join(out)
                return res + ("\\n" if had_nl and res else "")
        """),
        "test": textwrap.dedent("""\
            orig = "a\\nb\\nc\\nd\\ne\\nf\\ng\\n"
            diff = (
                "--- a.txt\\n+++ b.txt\\n"
                "@@ -1,3 +1,4 @@\\n a\\n+a2\\n b\\n c\\n"
                "@@ -5,3 +6,2 @@\\n e\\n-f\\n g\\n"
            )
            assert apply_unified_diff(orig, diff) == "a\\na2\\nb\\nc\\nd\\ne\\ng\\n"
            try:
                apply_unified_diff(orig, "@@ -1,2 +1,2 @@\\n x\\n-b\\n+B\\n")
                assert False
            except ValueError:
                pass
        """),
    },
    {
        "id": "py07_cron_matcher",
        "lang": "python",
        "prompt": (
            "Write `cron_matches(expr: str, dt: datetime) -> bool` for standard 5-field cron "
            "`minute hour day_of_month month day_of_week` (where day_of_week uses 0 or 7 for Sunday, "
            "1=Monday .. 6=Saturday). Support `*`, `*/step`, `a-b`, `a-b/step`, comma lists, and single ints. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            from datetime import datetime

            def _field_values(field: str, lo: int, hi: int, is_dow: bool = False) -> set[int]:
                vals = set()
                for part in field.split(","):
                    step = 1
                    if "/" in part:
                        rng, s = part.split("/", 1)
                        step = int(s)
                    else:
                        rng = part
                    if rng == "*":
                        a, b = lo, hi
                    elif "-" in rng:
                        a, b = (int(x) for x in rng.split("-", 1))
                    else:
                        a = b = int(rng)
                    for v in range(a, b + 1, step):
                        vals.add(0 if (is_dow and v == 7) else v)
                return vals

            def cron_matches(expr: str, dt: datetime) -> bool:
                m_f, h_f, dom_f, mon_f, dow_f = expr.split()
                dow = (dt.weekday() + 1) % 7
                return (
                    dt.minute in _field_values(m_f, 0, 59)
                    and dt.hour in _field_values(h_f, 0, 23)
                    and dt.day in _field_values(dom_f, 1, 31)
                    and dt.month in _field_values(mon_f, 1, 12)
                    and dow in _field_values(dow_f, 0, 7, is_dow=True)
                )
        """),
        "test": textwrap.dedent("""\
            from datetime import datetime
            # 2026-12-06 is a Sunday
            assert cron_matches("*/15 9-17 * 12 0", datetime(2026, 12, 6, 14, 30)) is True
            assert cron_matches("*/15 9-17 * 12 7", datetime(2026, 12, 6, 14, 45)) is True
            assert cron_matches("10-30/5 * * * 1-5", datetime(2026, 12, 7, 8, 25)) is True
            assert cron_matches("10-30/5 * * * 1-5", datetime(2026, 12, 6, 8, 25)) is False
            assert cron_matches("0,30 12 * * *", datetime(2026, 12, 6, 12, 15)) is False
        """),
    },
    {
        "id": "py08_json_flatten",
        "lang": "python",
        "prompt": (
            "Write `flatten_dict(obj: dict) -> dict` and `unflatten_dict(flat: dict) -> dict` "
            "that flatten nested dicts using `.` separators while escaping literal dots in keys as `\\.` "
            "and backslashes as `\\\\`, so `unflatten_dict(flatten_dict(x)) == x` holds for any nested "
            "dict with non-empty string keys (including keys containing `.` or `\\`). "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            def _esc(k: str) -> str:
                return k.replace("\\\\", "\\\\\\\\").replace(".", "\\\\.")

            def _split(path: str) -> list[str]:
                parts = []
                buf = []
                i = 0
                while i < len(path):
                    ch = path[i]
                    if ch == "\\\\" and i + 1 < len(path):
                        buf.append(path[i + 1])
                        i += 2
                    elif ch == ".":
                        parts.append("".join(buf))
                        buf = []
                        i += 1
                    else:
                        buf.append(ch)
                        i += 1
                parts.append("".join(buf))
                return parts

            def flatten_dict(obj: dict) -> dict:
                out = {}
                def rec(cur, prefix):
                    if isinstance(cur, dict) and cur:
                        for k, v in cur.items():
                            ek = _esc(k)
                            rec(v, f"{prefix}.{ek}" if prefix else ek)
                    else:
                        out[prefix] = cur
                rec(obj, "")
                return out if obj else {}

            def unflatten_dict(flat: dict) -> dict:
                root = {}
                for path, val in flat.items():
                    parts = _split(path)
                    cur = root
                    for p in parts[:-1]:
                        cur = cur.setdefault(p, {})
                    cur[parts[-1]] = val
                return root
        """),
        "test": textwrap.dedent("""\
            sample = {"a": {"b.c": 1, "d\\\\e": {"f": [1, 2]}}, "x.y": "ok"}
            flat = flatten_dict(sample)
            assert flat["a.b\\\\.c"] == 1
            assert unflatten_dict(flat) == sample
            assert unflatten_dict(flatten_dict({})) == {}
        """),
    },
    {
        "id": "py09_dag_shortest",
        "lang": "python",
        "prompt": (
            "Write `dag_shortest_path(n: int, edges: list[tuple[int, int, int]], src: int, dst: int) -> tuple[int, list[int]] | None` "
            "finding the minimum-weight path in a DAG with nodes `0..n-1` where edge weights may be negative. "
            "Return `(total_weight, path_nodes)` or `None` if `dst` is unreachable from `src`. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            from collections import deque

            def dag_shortest_path(n, edges, src, dst):
                adj = [[] for _ in range(n)]
                indeg = [0] * n
                for u, v, w in edges:
                    adj[u].append((v, w))
                    indeg[v] += 1
                q = deque(i for i in range(n) if indeg[i] == 0)
                order = []
                while q:
                    u = q.popleft()
                    order.append(u)
                    for v, _ in adj[u]:
                        indeg[v] -= 1
                        if indeg[v] == 0:
                            q.append(v)
                INF = 10**18
                dist = [INF] * n
                parent = [-1] * n
                dist[src] = 0
                for u in order:
                    if dist[u] == INF:
                        continue
                    for v, w in adj[u]:
                        if dist[u] + w < dist[v]:
                            dist[v] = dist[u] + w
                            parent[v] = u
                if dist[dst] == INF:
                    return None
                path = []
                cur = dst
                while cur != -1:
                    path.append(cur)
                    cur = parent[cur]
                return dist[dst], path[::-1]
        """),
        "test": textwrap.dedent("""\
            edges = [(0, 1, 5), (0, 2, 2), (1, 3, -10), (2, 3, 1), (3, 4, 3)]
            assert dag_shortest_path(5, edges, 0, 4) == (-2, [0, 1, 3, 4])
            assert dag_shortest_path(5, edges, 4, 0) is None
            assert dag_shortest_path(3, [], 1, 1) == (0, [1])
        """),
    },
    {
        "id": "py10_stream_dedup",
        "lang": "python",
        "prompt": (
            "Write `dedup_window(events: list[tuple[float, str, str]], window_s: float) -> list[tuple[float, str, str]]` "
            "over non-decreasing timestamps `(ts, key, payload)`. Emit an event iff `key` has not been emitted "
            "within the preceding `window_s` seconds (i.e. `ts - last_emitted_ts >= window_s`, or never emitted). "
            "Suppressed duplicates must NOT extend the suppression window. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            def dedup_window(events, window_s: float):
                last = {}
                out = []
                for ts, key, payload in events:
                    prev = last.get(key)
                    if prev is None or (ts - prev) >= window_s - 1e-12:
                        last[key] = ts
                        out.append((ts, key, payload))
                return out
        """),
        "test": textwrap.dedent("""\
            ev = [(0.0, "a", "1"), (4.0, "a", "2"), (8.0, "a", "3"), (10.0, "a", "4"), (12.0, "b", "x")]
            assert dedup_window(ev, 10.0) == [(0.0, "a", "1"), (10.0, "a", "4"), (12.0, "b", "x")]
        """),
    },
    {
        "id": "py11_rfc4180_csv",
        "lang": "python",
        "prompt": (
            "Write `parse_csv(text: str) -> list[list[str]]` implementing RFC-4180 CSV parsing WITHOUT importing `csv`: "
            'handle quoted fields, commas inside quotes, escaped double quotes (`""` -> `"`), '
            "embedded newlines (`\\n` or `\\r\\n`) inside quotes, and both `\\n` and `\\r\\n` row endings. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            def parse_csv(text: str) -> list[list[str]]:
                if not text:
                    return []
                rows = []
                row = []
                field = []
                in_q = False
                i = 0
                n = len(text)
                while i < n:
                    ch = text[i]
                    if in_q:
                        if ch == '"':
                            if i + 1 < n and text[i + 1] == '"':
                                field.append('"')
                                i += 2
                            else:
                                in_q = False
                                i += 1
                        else:
                            field.append(ch)
                            i += 1
                    else:
                        if ch == '"':
                            in_q = True
                            i += 1
                        elif ch == ",":
                            row.append("".join(field))
                            field = []
                            i += 1
                        elif ch == "\\r":
                            if i + 1 < n and text[i + 1] == "\\n":
                                i += 2
                            else:
                                i += 1
                            row.append("".join(field))
                            rows.append(row)
                            row = []
                            field = []
                        elif ch == "\\n":
                            row.append("".join(field))
                            rows.append(row)
                            row = []
                            field = []
                            i += 1
                        else:
                            field.append(ch)
                            i += 1
                if field or row:
                    row.append("".join(field))
                    rows.append(row)
                return rows
        """),
        "test": textwrap.dedent("""\
            raw = 'a,"b,c","d""e"\\r\\n"line1\\nline2",42,""\\n'
            assert parse_csv(raw) == [["a", "b,c", 'd"e'], ["line1\\nline2", "42", ""]]
            assert parse_csv("x,y") == [["x", "y"]]
            assert parse_csv("") == []
        """),
    },
    {
        "id": "py12_circuit_breaker",
        "lang": "python",
        "prompt": (
            "Implement class `CircuitBreaker(failure_threshold: int, cooldown_s: float, clock=time.monotonic)` "
            "with property `state` (`'CLOSED'`, `'OPEN'`, `'HALF_OPEN'`) and `call(fn)`: "
            "In CLOSED, consecutive failures >= threshold transition to OPEN (and raise the exception). "
            "In OPEN, calls raise `RuntimeError('circuit open')` until `clock() - opened_at >= cooldown_s`, "
            "at which point `state` becomes HALF_OPEN and a single probe runs: success resets to CLOSED, "
            "failure immediately re-opens OPEN with a fresh cooldown. "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import time

            class CircuitBreaker:
                def __init__(self, failure_threshold: int, cooldown_s: float, clock=time.monotonic):
                    self.failure_threshold = failure_threshold
                    self.cooldown_s = cooldown_s
                    self.clock = clock
                    self._state = "CLOSED"
                    self._failures = 0
                    self._opened_at = 0.0

                @property
                def state(self) -> str:
                    if self._state == "OPEN" and (self.clock() - self._opened_at) >= self.cooldown_s:
                        return "HALF_OPEN"
                    return self._state

                def call(self, fn):
                    st = self.state
                    if st == "OPEN":
                        raise RuntimeError("circuit open")
                    try:
                        res = fn()
                    except Exception:
                        if st == "HALF_OPEN":
                            self._state = "OPEN"
                            self._opened_at = self.clock()
                        else:
                            self._failures += 1
                            if self._failures >= self.failure_threshold:
                                self._state = "OPEN"
                                self._opened_at = self.clock()
                        raise
                    self._state = "CLOSED"
                    self._failures = 0
                    return res
        """),
        "test": textwrap.dedent("""\
            t = [0.0]
            cb = CircuitBreaker(2, 10.0, clock=lambda: t[0])
            def fail():
                raise ValueError("bad")
            for _ in range(2):
                try:
                    cb.call(fail)
                except ValueError:
                    pass
            assert cb.state == "OPEN"
            try:
                cb.call(lambda: 1)
                assert False
            except RuntimeError:
                pass
            t[0] = 10.0
            assert cb.state == "HALF_OPEN"
            try:
                cb.call(fail)
            except ValueError:
                pass
            assert cb.state == "OPEN"
            t[0] = 20.0
            assert cb.call(lambda: 99) == 99
            assert cb.state == "CLOSED"
        """),
    },
    {
        "id": "py13_glob_match",
        "lang": "python",
        "prompt": (
            "Write `glob_match(pattern: str, path: str) -> bool` for `/`-separated paths WITHOUT using "
            "`fnmatch`, `glob`, or `pathlib`. Support `?` (any single non-`/` char), `*` (zero or more non-`/` chars), "
            "and `**` as a full path segment matching zero or more directories (e.g., `src/**/test_*.py` matches "
            "`src/test_a.py` and `src/a/b/test_x.py`). "
            "Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            from functools import lru_cache

            def _seg_match(pat: str, txt: str) -> bool:
                @lru_cache(None)
                def dp(i: int, j: int) -> bool:
                    if i == len(pat) and j == len(txt):
                        return True
                    if i == len(pat):
                        return False
                    if pat[i] == "*":
                        return dp(i + 1, j) or (j < len(txt) and dp(i, j + 1))
                    if j < len(txt) and (pat[i] == "?" or pat[i] == txt[j]):
                        return dp(i + 1, j + 1)
                    return False
                return dp(0, 0)

            def glob_match(pattern: str, path: str) -> bool:
                p_segs = pattern.split("/")
                t_segs = path.split("/")
                @lru_cache(None)
                def dp(i: int, j: int) -> bool:
                    if i == len(p_segs) and j == len(t_segs):
                        return True
                    if i == len(p_segs):
                        return False
                    if p_segs[i] == "**":
                        return dp(i + 1, j) or (j < len(t_segs) and dp(i, j + 1))
                    if j < len(t_segs) and _seg_match(p_segs[i], t_segs[j]):
                        return dp(i + 1, j + 1)
                    return False
                return dp(0, 0)
        """),
        "test": textwrap.dedent("""\
            assert glob_match("src/**/test_*.py", "src/test_a.py") is True
            assert glob_match("src/**/test_*.py", "src/a/b/test_x.py") is True
            assert glob_match("src/*.py", "src/a/b.py") is False
            assert glob_match("a/?/c*.txt", "a/x/cat.txt") is True
            assert glob_match("a/?/c*.txt", "a/xy/cat.txt") is False
            assert glob_match("**/*.md", "README.md") is True
        """),
    },
    {
        "id": "py14_async_retry",
        "lang": "python",
        "prompt": (
            "Write an async helper `async def retry_async(fn, *, retries=3, base_delay=0.1, max_delay=1.0, "
            "retry_on=(Exception,), sleep_fn=asyncio.sleep)` that invokes zero-arg coroutine factory `fn()`. "
            "On a matching exception, sleeps `min(max_delay, base_delay * (2 ** attempt))` (for attempt=0,1,...) "
            "and retries up to `retries` times (total attempts = `retries + 1`). Non-matching exceptions "
            "propagate immediately without sleeping. Return only a single ```python``` code block."
        ),
        "reference": textwrap.dedent("""\
            import asyncio

            async def retry_async(
                fn,
                *,
                retries=3,
                base_delay=0.1,
                max_delay=1.0,
                retry_on=(Exception,),
                sleep_fn=asyncio.sleep,
            ):
                for attempt in range(retries + 1):
                    try:
                        return await fn()
                    except retry_on:
                        if attempt >= retries:
                            raise
                        await sleep_fn(min(max_delay, base_delay * (2 ** attempt)))
        """),
        "test": textwrap.dedent("""\
            import asyncio
            sleeps = []
            async def fake_sleep(d):
                sleeps.append(d)
            count = 0
            async def flaky():
                nonlocal count
                count += 1
                if count < 4:
                    raise TimeoutError("slow")
                return "done"
            res = asyncio.run(retry_async(flaky, retries=3, base_delay=0.2, max_delay=0.5, retry_on=(TimeoutError,), sleep_fn=fake_sleep))
            assert res == "done" and sleeps == [0.2, 0.4, 0.5]
            sleeps.clear()
            async def bad_val():
                raise ValueError("nope")
            try:
                asyncio.run(retry_async(bad_val, retries=3, retry_on=(TimeoutError,), sleep_fn=fake_sleep))
                assert False
            except ValueError:
                assert sleeps == []
        """),
    },
    {
        "id": "sh15_log_agg",
        "lang": "bash",
        "prompt": (
            "Write a standalone POSIX/bash script that reads an access log file passed as `$1` with lines "
            "formatted as `<endpoint> <status_code> <latency_ms>` (whitespace-separated). "
            "For each endpoint (sorted alphabetically), print `<endpoint> <count> <err_5xx_count> <max_latency_ms>`. "
            "If the file is empty, print nothing and exit 0. Return only a single ```bash``` code block."
        ),
        "reference": textwrap.dedent("""\
            #!/usr/bin/env bash
            set -euo pipefail
            if [ ! -s "$1" ]; then
              exit 0
            fi
            awk '
              NF >= 3 {
                ep = $1; st = $2 + 0; lat = $3 + 0
                cnt[ep]++
                if (st >= 500 && st < 600) err[ep]++
                if (!(ep in maxl) || lat > maxl[ep]) maxl[ep] = lat
              }
              END {
                for (ep in cnt) {
                  printf "%s %d %d %d\\n", ep, cnt[ep], err[ep] + 0, maxl[ep]
                }
              }
            ' "$1" | LC_ALL=C sort
        """),
        "test": textwrap.dedent("""\
            set -euo pipefail
            cat > log.txt <<'DATA'
            /api/chat 200 120
            /api/chat 503 450
            /api/models 200 12
            /api/chat 200 310
            /api/models 500 88
            DATA
            out=$(bash solution.sh log.txt)
            exp=$(printf '/api/chat 3 1 450\\n/api/models 2 1 88')
            [ "$out" = "$exp" ]
            : > empty.txt
            out2=$(bash solution.sh empty.txt)
            [ -z "$out2" ]
        """),
    },
    {
        "id": "sh16_safe_envsubst",
        "lang": "bash",
        "prompt": (
            "Write a bash script taking `<env_file>` as `$1` and `<template_file>` as `$2`. "
            "Load `KEY=VALUE` lines from `$1` (skipping blank lines and `#` comments) WITHOUT executing "
            "shell command substitutions (`$(...)` or backticks in values or templates MUST remain literal text). "
            "Expand `${KEY}` and `${KEY:-default}` in `$2` to stdout (leave unknown `${UNKNOWN}` unchanged). "
            "You may use python3 or awk inside the bash script if helpful. Return only a single ```bash``` code block."
        ),
        "reference": textwrap.dedent("""\
            #!/usr/bin/env bash
            set -euo pipefail
            python3 - "$1" "$2" <<'PY'
            import re, sys
            env = {}
            with open(sys.argv[1], encoding="utf-8") as f:
                for line in f:
                    s = line.strip()
                    if not s or s.startswith("#") or "=" not in s:
                        continue
                    k, v = s.split("=", 1)
                    env[k.strip()] = v.strip()
            tpl = open(sys.argv[2], encoding="utf-8").read()
            def repl(m):
                key = m.group(1)
                default = m.group(2)
                if key in env and env[key] != "":
                    return env[key]
                if default is not None:
                    return default
                return m.group(0)
            sys.stdout.write(re.sub(r"\\$\\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\\}", repl, tpl))
            PY
        """),
        "test": textwrap.dedent("""\
            set -euo pipefail
            cat > vars.env <<'ENV'
            # comment
            HOST=127.0.0.1
            EVIL=$(touch pwned)
            EMPTY=
            ENV
            cat > tpl.txt <<'TPL'
            url=http://${HOST}:${PORT:-8080}
            evil=${EVIL}
            fallback=${EMPTY:-ok}
            keep=${UNKNOWN}
            literal=$(touch pwned2)
            TPL
            out=$(bash solution.sh vars.env tpl.txt)
            [ ! -e pwned ]
            [ ! -e pwned2 ]
            exp=$(cat <<'EXP'
            url=http://127.0.0.1:8080
            evil=$(touch pwned)
            fallback=ok
            keep=${UNKNOWN}
            literal=$(touch pwned2)
            EXP
            )
            [ "$out" = "$exp" ]
        """),
    },
]


def extract_code_block(text: str, lang: str) -> str:
    # Prefer fenced block matching language, then any fenced block, then raw text
    langs = [lang] if lang == "python" else ["bash", "sh", "zsh", "shell"]
    for lg in langs:
        m = re.search(rf"```{lg}\s*\n(.*?)```", text, re.DOTALL | re.IGNORECASE)
        if m:
            return m.group(1).strip() + "\n"
    m_any = re.search(r"```[a-zA-Z0-9_-]*\s*\n(.*?)```", text, re.DOTALL)
    if m_any:
        return m_any.group(1).strip() + "\n"
    return text.strip() + "\n"


def evaluate_coding_solution(task: dict, code: str) -> tuple[bool, str]:
    if task["lang"] == "python":
        return run_python_snippet_test(code, task["test"])
    with tempfile.TemporaryDirectory() as tmp:
        sol = Path(tmp) / "solution.sh"
        tst = Path(tmp) / "test.sh"
        sol.write_text(code, encoding="utf-8")
        tst.write_text(task["test"], encoding="utf-8")
        try:
            proc = subprocess.run(
                ["bash", str(tst)],
                check=False,
                capture_output=True,
                text=True,
                timeout=10,
                cwd=tmp,
            )
            return proc.returncode == 0, (proc.stderr or proc.stdout).strip()[:300]
        except subprocess.TimeoutExpired:
            return False, "timeout"


def run_suite_coding(
    base_url: str, model: str, api_key: str, effort: str, extra: dict
) -> dict:
    cases_out = []
    passed = 0
    max_tokens = 2048 if effort == "none" else (4096 if effort == "low" else 8192)
    for task in CODING_TASKS:
        res = chat_completion(
            base_url,
            model,
            [{"role": "user", "content": task["prompt"]}],
            api_key=api_key,
            max_tokens=max_tokens,
            sampling=effort_sampling(effort),
            extra=extra,
            timeout=600,
        )
        content = res.get("content", "")
        code = extract_code_block(content, task["lang"]) if res["ok"] else ""
        ok = False
        err = res.get("error", "")
        if res["ok"] and content.strip():
            ok, err = evaluate_coding_solution(task, code)
        if ok:
            passed += 1
        cases_out.append(
            {
                "id": task["id"],
                "lang": task["lang"],
                "passed": ok,
                "elapsed_s": res["elapsed_s"],
                "finish_reason": res.get("finish_reason"),
                "completion_tokens": res.get("usage", {}).get("completion_tokens"),
                "reasoning_chars": len(res.get("reasoning", "")),
                "error": err if not ok else "",
            }
        )
    total_s = round(sum(c["elapsed_s"] for c in cases_out), 2)
    return {
        "suite": f"coding_battery_{effort}",
        "effort": effort,
        "total": len(cases_out),
        "passed": passed,
        "total_elapsed_s": total_s,
        "sec_per_solved": round(total_s / passed, 2) if passed else None,
        "cases": cases_out,
    }


# ---------------------------------------------------------------------------
# Suite 5: Long-Context Multi-Needle & Cross-File Retrieval (32k & 128k)
# ---------------------------------------------------------------------------

NEEDLES = [
    (
        0.10,
        textwrap.dedent("""\
            # === MODULE mod_transport_config.py ===
            RETRY_BACKOFF_CAP_MS = 47250
            M5_QUEUE_LIMIT = 14
            # Policy: transport retries cap at RETRY_BACKOFF_CAP_MS when queue depth exceeds M5_QUEUE_LIMIT.
        """),
    ),
    (
        0.35,
        textwrap.dedent("""\
            # === MODULE mod_slot_window.py ===
            def evict_expired_slots(slots, cutoff_epoch):
                # BUG-NOTE: uses <= instead of < so boundary slot at exact cutoff_epoch is wrongly evicted.
                return [s for s in slots if s.updated_at <= cutoff_epoch]
        """),
    ),
    (
        0.65,
        textwrap.dedent("""\
            # === MODULE mod_storage_digest.py ===
            # REFACTOR: compute_shard_digest was renamed to derive_partition_checksum(salt, payload, algo="blake2b").
            def derive_partition_checksum(salt: bytes, payload: bytes, algo: str = "blake2b") -> str:
                return f"{algo}:{len(salt)}:{len(payload)}"
        """),
    ),
    (
        0.90,
        textwrap.dedent("""\
            # === MODULE mod_gateway_deprecation.py ===
            LEGACY_HEADER = "X-Qwen4-Legacy-V1"
            REPLACEMENT_HEADER = "X-Qwen4-Trace-V3"
            DEPRECATION_DATE = "2027-03-15"
        """),
    ),
]

LONG_CTX_QUESTIONS = [
    {
        "id": "lc_q1_depth10",
        "question": (
            "From the codebase above, what are the exact integer values of `RETRY_BACKOFF_CAP_MS` "
            "and `M5_QUEUE_LIMIT` in `mod_transport_config.py`? Reply concisely with both numbers."
        ),
        "check": lambda txt: "47250" in txt and "14" in txt,
    },
    {
        "id": "lc_q2_depth35",
        "question": (
            "In `mod_slot_window.py`, what function has a boundary comparison bug and what exact "
            "operator should replace the buggy operator?"
        ),
        "check": lambda txt: (
            "evict_expired_slots" in txt and "<=" in txt and "<" in txt
        ),
    },
    {
        "id": "lc_q3_depth65",
        "question": (
            "In `mod_storage_digest.py`, what was `compute_shard_digest` renamed to, and what is its "
            "default value for `algo`?"
        ),
        "check": lambda txt: (
            "derive_partition_checksum" in txt and "blake2b" in txt.lower()
        ),
    },
    {
        "id": "lc_q4_cross_10_90",
        "question": (
            "Cross-reference `mod_transport_config.py` and `mod_gateway_deprecation.py`: state "
            "`RETRY_BACKOFF_CAP_MS`, the `REPLACEMENT_HEADER` string, and the `DEPRECATION_DATE`."
        ),
        "check": lambda txt: (
            "47250" in txt and "X-Qwen4-Trace-V3" in txt and "2027-03-15" in txt
        ),
    },
]


def build_code_haystack(target_tokens: int) -> str:
    """Build a deterministic ~target_tokens codebase with distinct module names
    and 4 embedded needles at 10%, 35%, 65%, 90% depth."""
    # Each synthetic module is ~75 tokens (~285 chars)
    num_modules = max(20, target_tokens // 75)
    needle_positions = {int(num_modules * frac): body for frac, body in NEEDLES}
    parts = []
    for i in range(num_modules):
        if i in needle_positions:
            parts.append(needle_positions[i])
        parts.append(
            f"# module svc_{i:04d}.py\n"
            f"class ServiceNode{i:04d}:\n"
            f"    PORT = {10000 + (i % 5000)}\n"
            f"    def compute_metric_{i:04d}(self, items, scale={(i % 7) + 1}):\n"
            f"        acc = 0\n"
            f"        for idx, val in enumerate(items):\n"
            f"            acc += (val * scale + idx) ^ {(i * 13) % 97}\n"
            f"        return acc\n\n"
        )
    return "".join(parts)


def run_suite_long_context(
    base_url: str,
    model: str,
    api_key: str,
    effort: str,
    extra: dict,
    lengths: list[int],
) -> dict:
    per_length = []
    for target_tok in lengths:
        haystack = build_code_haystack(target_tok)
        sys_msg = (
            "You are inspecting a repository snapshot. Answer each question using ONLY "
            "exact symbols and constants from the codebase provided.\n\n" + haystack
        )
        q_results = []
        passed = 0
        real_prompt_tokens = None
        for q in LONG_CTX_QUESTIONS:
            res = chat_completion(
                base_url,
                model,
                [
                    {"role": "system", "content": sys_msg},
                    {"role": "user", "content": q["question"]},
                ],
                api_key=api_key,
                max_tokens=512 if effort == "none" else 1024,
                sampling=effort_sampling(effort),
                extra=extra,
                timeout=1800,
                stream=True,
            )
            content = res.get("content", "")
            ok = bool(res["ok"] and q["check"](content))
            if ok:
                passed += 1
            pt = res.get("usage", {}).get("prompt_tokens")
            if pt and real_prompt_tokens is None:
                real_prompt_tokens = pt
            q_results.append(
                {
                    "id": q["id"],
                    "passed": ok,
                    "ttft_s": res.get("ttft_s"),
                    "elapsed_s": res["elapsed_s"],
                    "prompt_tokens": pt,
                    "content_preview": content[:160],
                }
            )
        cached_ttfts = [
            q["ttft_s"] for q in q_results[1:] if q.get("ttft_s") is not None
        ]
        per_length.append(
            {
                "target_tokens": target_tok,
                "real_prompt_tokens": real_prompt_tokens,
                "passed": passed,
                "total": len(q_results),
                "cold_ttft_s": q_results[0]["ttft_s"] if q_results else None,
                "median_cached_ttft_s": round(statistics.median(cached_ttfts), 3)
                if cached_ttfts
                else None,
                "questions": q_results,
            }
        )
    return {
        "suite": f"long_context_{effort}",
        "effort": effort,
        "lengths": per_length,
    }


# ---------------------------------------------------------------------------
# Main CLI
# ---------------------------------------------------------------------------


def main():
    p = argparse.ArgumentParser(description="6-bit Qwen4 quality evaluation harness")
    p.add_argument("--url", required=True, help="OpenAI-compatible base URL")
    p.add_argument("--model", default=None, help="Model ID (defaults to /v1/models[0])")
    p.add_argument("--api-key", default=os.environ.get("OPENAI_API_KEY", "not-needed"))
    p.add_argument("--label", default="candidate", help="Candidate label for reports")
    p.add_argument(
        "--suites",
        default="greedy,tool,agent,coding,long_context",
        help="Comma-separated subset of: greedy,tool,agent,coding,long_context",
    )
    p.add_argument(
        "--tool-efforts",
        default="none,low",
        help="Comma-separated efforts for Suite 2 (default: none,low)",
    )
    p.add_argument(
        "--coding-efforts",
        default="none,low",
        help="Comma-separated efforts for Suite 4 (e.g. none,low,high)",
    )
    p.add_argument(
        "--long-ctx-lengths",
        default="32768,128000",
        help="Comma-separated approximate token lengths for Suite 5",
    )
    p.add_argument(
        "--long-ctx-effort",
        default="none",
        help="Effort for Suite 5 (default: none)",
    )
    p.add_argument(
        "--agent-max-tokens",
        type=int,
        default=8192,
        help="max_tokens cap for Suite 3 agent termination (default: 8192)",
    )
    p.add_argument(
        "--compare-greedy",
        default=None,
        help="Optional baseline JSON path to diff Suite 1 greedy outputs against",
    )
    p.add_argument(
        "--extra",
        default="{}",
        help="Optional extra JSON fields merged into every request",
    )
    p.add_argument("--json-out", required=True, help="Output path for JSON results")
    args = p.parse_args()

    extra = json.loads(args.extra)
    model = args.model or resolve_model(args.url, args.api_key)
    selected = [s.strip() for s in args.suites.split(",") if s.strip()]

    report: dict = {
        "label": args.label,
        "url": args.url,
        "model": model,
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "extra": extra,
        "suites": {},
    }

    if "greedy" in selected:
        print(
            f"[{args.label}] Running Suite 1: greedy_equiv (8 prompts)...", flush=True
        )
        res = run_suite_greedy(
            args.url, model, args.api_key, extra, args.compare_greedy
        )
        report["suites"]["greedy_equiv"] = res
        cmp_info = ""
        if "comparison" in res:
            c = res["comparison"]
            cmp_info = f" | exact_match={c['exact_matches']}/{c['compared']}"
        print(f"  -> ok={res['ok_count']}/{res['total']}{cmp_info}", flush=True)

    if "tool" in selected:
        for eff in [e.strip() for e in args.tool_efforts.split(",") if e.strip()]:
            print(
                f"[{args.label}] Running Suite 2: tool_calling ({eff}, 12 cases)...",
                flush=True,
            )
            res = run_suite_tool_calling(args.url, model, args.api_key, eff, extra)
            report["suites"][f"tool_calling_{eff}"] = res
            print(
                f"  -> passed={res['passed']}/{res['total']} leaks={res['leaked_markup_count']} ({res['elapsed_s']}s)",
                flush=True,
            )

    if "agent" in selected:
        print(
            f"[{args.label}] Running Suite 3: agent_termination (high, 6 cases, max_tokens={args.agent_max_tokens})...",
            flush=True,
        )
        res = run_suite_agent_termination(
            args.url, model, args.api_key, extra, max_tokens=args.agent_max_tokens
        )
        report["suites"]["agent_termination"] = res
        print(
            f"  -> clean={res['clean_terminations']}/{res['total']} runaways={res['runaways']} "
            f"patch_pass={res['patch_passed']}/{res['total']} med_tok={res['median_completion_tokens']} ({res['elapsed_s']}s)",
            flush=True,
        )

    if "coding" in selected:
        for eff in [e.strip() for e in args.coding_efforts.split(",") if e.strip()]:
            print(
                f"[{args.label}] Running Suite 4: coding_battery ({eff}, 16 tasks)...",
                flush=True,
            )
            res = run_suite_coding(args.url, model, args.api_key, eff, extra)
            report["suites"][f"coding_battery_{eff}"] = res
            print(
                f"  -> passed={res['passed']}/{res['total']} total_s={res['total_elapsed_s']}s "
                f"s_per_solved={res['sec_per_solved']}",
                flush=True,
            )

    if "long_context" in selected:
        lengths = [
            int(x.strip()) for x in args.long_ctx_lengths.split(",") if x.strip()
        ]
        print(
            f"[{args.label}] Running Suite 5: long_context ({args.long_ctx_effort}, lengths={lengths})...",
            flush=True,
        )
        res = run_suite_long_context(
            args.url, model, args.api_key, args.long_ctx_effort, extra, lengths
        )
        report["suites"][f"long_context_{args.long_ctx_effort}"] = res
        for entry in res["lengths"]:
            print(
                f"  -> target={entry['target_tokens']} real={entry['real_prompt_tokens']} "
                f"passed={entry['passed']}/{entry['total']} cold_ttft={entry['cold_ttft_s']}s "
                f"cached_ttft={entry['median_cached_ttft_s']}s",
                flush=True,
            )

    out_path = Path(args.json_out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"[{args.label}] Saved JSON report to {out_path}", flush=True)


if __name__ == "__main__":
    main()
