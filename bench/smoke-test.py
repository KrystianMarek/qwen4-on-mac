#!/usr/bin/env python3
"""Standardized smoke test for any OpenAI-compatible local inference server.

Verifies:
  1. /v1/models listing and target model visibility
  2. Basic /v1/chat/completions response and token usage reporting
  3. OpenAI tool calling (structured tool_calls JSON, no raw markup leak)
  4. reasoning_effort pass-through (off vs high) and thinking separation
  5. Quick 1-run warm-up throughput check via bench/openai-bench.py

Standard library only.
"""

import argparse
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path


def http_json(url, payload=None, api_key="not-needed", timeout=180):
    headers = {"Authorization": f"Bearer {api_key}"}
    data = None
    if payload is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(payload).encode()
    req = urllib.request.Request(url, data=data, headers=headers)
    t0 = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            body = resp.read().decode("utf-8", errors="replace")
            return resp.status, json.loads(body), time.perf_counter() - t0
    except urllib.error.HTTPError as e:
        body = e.read().decode("utf-8", errors="replace")
        try:
            parsed = json.loads(body)
        except json.JSONDecodeError:
            parsed = {"raw_error": body[:500]}
        return e.code, parsed, time.perf_counter() - t0


def check_models(base_url, api_key):
    status, data, dt = http_json(base_url.rstrip("/") + "/models", api_key=api_key)
    ids = [m.get("id") for m in data.get("data", [])] if isinstance(data, dict) else []
    return {"status": status, "elapsed_s": round(dt, 3), "models": ids}


def check_basic(base_url, model, api_key):
    payload = {
        "model": model,
        "messages": [
            {
                "role": "user",
                "content": "Reply with exactly the word READY and nothing else.",
            }
        ],
        "max_tokens": 64,
        "temperature": 0.0,
    }
    status, data, dt = http_json(
        base_url.rstrip("/") + "/chat/completions", payload, api_key=api_key
    )
    if status != 200:
        return {"ok": False, "status": status, "error": data}
    msg = data["choices"][0]["message"]
    content = (msg.get("content") or "").strip()
    reasoning = (msg.get("reasoning_content") or msg.get("reasoning") or "").strip()
    return {
        "ok": True,
        "status": status,
        "elapsed_s": round(dt, 3),
        "content": content[:120],
        "has_reasoning_field": bool(reasoning),
        "usage": data.get("usage", {}),
    }


def check_tool_calling(base_url, model, api_key):
    tools = [
        {
            "type": "function",
            "function": {
                "name": "get_weather",
                "description": "Get the current weather for a city.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "city": {"type": "string", "description": "City name"},
                        "unit": {"type": "string", "enum": ["celsius", "fahrenheit"]},
                    },
                    "required": ["city"],
                },
            },
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a local file path.",
                "parameters": {
                    "type": "object",
                    "properties": {"path": {"type": "string"}},
                    "required": ["path"],
                },
            },
        },
    ]
    payload = {
        "model": model,
        "messages": [
            {
                "role": "user",
                "content": "What is the current weather in Tokyo in celsius? Use the tool.",
            }
        ],
        "tools": tools,
        "tool_choice": "auto",
        "max_tokens": 512,
        "temperature": 0.0,
    }
    status, data, dt = http_json(
        base_url.rstrip("/") + "/chat/completions", payload, api_key=api_key
    )
    if status != 200:
        return {"ok": False, "status": status, "error": data}
    choice = data["choices"][0]
    msg = choice["message"]
    tcs = msg.get("tool_calls") or []
    content = msg.get("content") or ""
    parsed_calls = []
    valid = False
    for tc in tcs:
        fn = tc.get("function", {})
        name = fn.get("name")
        raw_args = fn.get("arguments", "")
        try:
            args = json.loads(raw_args) if isinstance(raw_args, str) else raw_args
        except json.JSONDecodeError:
            args = {"_parse_error": raw_args}
        parsed_calls.append({"name": name, "arguments": args})
        if (
            name == "get_weather"
            and isinstance(args, dict)
            and "tokyo" in str(args.get("city", "")).lower()
        ):
            valid = True
    return {
        "ok": valid,
        "status": status,
        "elapsed_s": round(dt, 3),
        "finish_reason": choice.get("finish_reason"),
        "tool_calls": parsed_calls,
        "leaked_markup": "<tool_call>" in content,
        "content_preview": content[:120],
    }


def check_reasoning_effort(base_url, model, api_key):
    results = {}
    prompt = "How many prime numbers are between 10 and 30? Give the exact count."
    # Avoid low temperature (e.g., 0.0/0.2) when thinking is enabled; Qwen4
    # Harness Leaderboard showed low temperature induces reasoning loops.
    # Use OpenAI "none" (not Qwen4 raw "off"): both oMLX and mlx-serve disable
    # thinking on "none", whereas mlx-serve ignores "off" and keeps thinking on.
    for effort in ("none", "low", "high"):
        is_thinking = effort != "none"
        payload = {
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": 512,
            "temperature": 1.0 if is_thinking else 0.7,
            "top_p": 0.95 if is_thinking else 0.8,
            "reasoning_effort": effort,
        }
        status, data, dt = http_json(
            base_url.rstrip("/") + "/chat/completions", payload, api_key=api_key
        )
        if status != 200:
            results[effort] = {"status": status, "error": data}
            continue
        choice = data["choices"][0]
        msg = choice["message"]
        content = (msg.get("content") or "").strip()
        reasoning = (msg.get("reasoning_content") or msg.get("reasoning") or "").strip()
        results[effort] = {
            "status": status,
            "elapsed_s": round(dt, 3),
            "finish_reason": choice.get("finish_reason"),
            "completion_tokens": data.get("usage", {}).get("completion_tokens"),
            "reasoning_chars": len(reasoning),
            "inline_think_tag": "<think>" in content or "</think>" in content,
            "content_preview": content[:120],
        }
    return results


def run_quick_bench(base_url, model, api_key, extra_json):
    bench_path = Path(__file__).resolve().parent / "openai-bench.py"
    cmd = [
        sys.executable,
        str(bench_path),
        "--url",
        base_url,
        "--model",
        model,
        "--api-key",
        api_key,
        "--lengths",
        "1024",
        "--max-tokens",
        "128",
        "--runs",
        "1",
    ]
    if extra_json:
        cmd.extend(["--extra", extra_json])
    proc = subprocess.run(cmd, check=False, capture_output=True, text=True, timeout=300)
    return {
        "returncode": proc.returncode,
        "stdout": proc.stdout.strip(),
        "stderr": proc.stderr.strip(),
    }


def main():
    p = argparse.ArgumentParser(description="Smoke-test an OpenAI-compatible server")
    p.add_argument(
        "--url", required=True, help="Base URL, e.g. http://127.0.0.1:8000/v1"
    )
    p.add_argument(
        "--model", default=None, help="Model ID (defaults to first /v1/models entry)"
    )
    p.add_argument("--api-key", default=os.environ.get("OPENAI_API_KEY", "not-needed"))
    p.add_argument(
        "--bench-extra",
        default="",
        help="Optional JSON string passed to openai-bench.py --extra",
    )
    p.add_argument(
        "--json-out", default=None, help="Optional path to save JSON results"
    )
    args = p.parse_args()

    out = {"url": args.url}
    models_res = check_models(args.url, args.api_key)
    out["models"] = models_res
    model = args.model or (models_res["models"][0] if models_res["models"] else None)
    if not model:
        print(json.dumps(out, indent=2))
        sys.exit(1)
    out["model"] = model

    out["basic"] = check_basic(args.url, model, args.api_key)
    out["tool_calling"] = check_tool_calling(args.url, model, args.api_key)
    out["reasoning_effort"] = check_reasoning_effort(args.url, model, args.api_key)
    out["quick_bench"] = run_quick_bench(
        args.url, model, args.api_key, args.bench_extra
    )

    print(json.dumps(out, indent=2))
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(out, indent=2) + "\n", encoding="utf-8"
        )


if __name__ == "__main__":
    main()
