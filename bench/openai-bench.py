#!/usr/bin/env python3
"""Minimal engine-neutral benchmark for any OpenAI-compatible server (oMLX, llama-server,
Splash, Ollama, LM Studio, mlx_lm.server ...). Standard library only.

Measures, per prompt length: time to first token (TTFT), prefill tok/s (prompt tokens / TTFT,
includes queueing + template overhead), decode tok/s (generated tokens after the first / time
after the first), and optionally aggregate decode tok/s with N concurrent requests.

Every prompt starts with a random nonce so no prefix cache can hit unless you pass --reuse
(which re-sends the previous prompt to measure the cache-hit TTFT).

Example:
  python3 openai-bench.py --url http://localhost:8000/v1 --model Qwen4-35B-A3B-oQ6e-mtp \
      --lengths 1024,8192,32768,131072 --max-tokens 256 --runs 3 --reuse
  python3 openai-bench.py ... --lengths 4096 --concurrency 1,2,4,8
  python3 openai-bench.py ... --filler-file essay.txt --task "Summarise the text above in 300 words."
"""

import argparse
import json
import os
import statistics
import threading
import time
import urllib.request
import uuid
from pathlib import Path

FILLER = (
    "def process(items, limit):\n"
    "    result = []\n"
    "    for index, item in enumerate(items):\n"
    "        if index >= limit:\n"
    "            break\n"
    "        result.append(item * 2 + index)\n"
    "    return result\n\n"
)


TOKENS_PER_BLOCK = 28  # estimate for the built-in code filler; the server's usage field gives the truth
TASK = "Continue this Python module with three more helper functions."


def use_filler_file(path, task):
    """Use your own text (prose, a repo file, a log) instead of the built-in code filler.
    MTP / draft acceptance depends on the content, so benchmark both kinds."""
    global FILLER, TOKENS_PER_BLOCK, TASK
    FILLER = Path(path).read_text(encoding="utf-8").rstrip() + "\n\n"
    TOKENS_PER_BLOCK = max(
        1, int(len(FILLER) / 3.5)
    )  # rough: about 3.5 characters per token
    if task:
        TASK = task


def build_prompt(approx_tokens, nonce):
    blocks = max(1, approx_tokens // TOKENS_PER_BLOCK)
    body = "".join(
        f"# block {i} {nonce}\n{FILLER}" if i % 64 == 0 else FILLER
        for i in range(blocks)
    )
    return f"[{nonce}]\n{body}\n{TASK}"


def one_request(url, model, prompt, max_tokens, api_key, extra):
    payload = {
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": 0.6,
        "stream": True,
        "stream_options": {"include_usage": True},
        **extra,
    }
    req = urllib.request.Request(
        url.rstrip("/") + "/chat/completions",
        data=json.dumps(payload).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {api_key}",
        },
    )
    t0 = time.perf_counter()
    t_first = None
    chunks = 0
    usage = {}
    with urllib.request.urlopen(req, timeout=3600) as resp:
        for raw in resp:
            line = raw.decode().strip()
            if not line.startswith("data:"):
                continue
            data = line[5:].strip()
            if data == "[DONE]":
                break
            obj = json.loads(data)
            if obj.get("usage"):
                usage = obj["usage"]
            for choice in obj.get("choices", []):
                delta = choice.get("delta", {})
                if (
                    delta.get("content")
                    or delta.get("reasoning_content")
                    or delta.get("reasoning")
                ):
                    if t_first is None:
                        t_first = time.perf_counter()
                    chunks += 1
    t_end = time.perf_counter()
    if t_first is None:
        raise RuntimeError("no tokens received")
    gen = usage.get("completion_tokens", chunks)
    prompt_tokens = usage.get("prompt_tokens", 0)
    ttft = t_first - t0
    decode_s = max(t_end - t_first, 1e-9)
    return {
        "prompt_tokens": prompt_tokens,
        "gen_tokens": gen,
        "ttft_s": ttft,
        "prefill_tps": prompt_tokens / ttft if prompt_tokens else float("nan"),
        "decode_tps": (gen - 1) / decode_s if gen > 1 else float("nan"),
    }


def median(xs):
    return statistics.median(xs) if xs else float("nan")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://localhost:8000/v1")
    ap.add_argument("--model", required=True)
    ap.add_argument("--api-key", default=os.environ.get("OPENAI_API_KEY", "none"))
    ap.add_argument(
        "--lengths",
        default="1024,8192,32768",
        help="approx prompt tokens, comma separated",
    )
    ap.add_argument("--max-tokens", type=int, default=256)
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument(
        "--concurrency",
        default="",
        help="e.g. 1,2,4,8 -> aggregate decode tok/s at the first --lengths value",
    )
    ap.add_argument(
        "--reuse",
        action="store_true",
        help="also re-send the last prompt to measure prefix-cache TTFT",
    )
    ap.add_argument(
        "--filler-file",
        default="",
        help="text file repeated to build the prompt (default: built-in Python code)",
    )
    ap.add_argument(
        "--task",
        default="",
        help="final instruction appended to the prompt (default: continue the Python module)",
    )
    ap.add_argument(
        "--extra",
        default="{}",
        help='extra JSON body fields, e.g. \'{"reasoning_effort":"off"}\'',
    )
    a = ap.parse_args()
    extra = json.loads(a.extra)
    if a.filler_file:
        use_filler_file(a.filler_file, a.task)
    elif a.task:
        globals()["TASK"] = a.task
    lengths = [int(x) for x in a.lengths.split(",")]

    one_request(
        a.url, a.model, build_prompt(256, uuid.uuid4().hex[:8]), 16, a.api_key, extra
    )  # warm-up
    print(
        "| ~prompt | real prompt tok | TTFT s | prefill tok/s | decode tok/s | cached TTFT s |"
    )
    print("|---:|---:|---:|---:|---:|---:|")
    for n in lengths:
        rows, cached = [], []
        for _ in range(a.runs):
            prompt = build_prompt(n, uuid.uuid4().hex[:8])
            rows.append(
                one_request(a.url, a.model, prompt, a.max_tokens, a.api_key, extra)
            )
            if a.reuse:
                cached.append(
                    one_request(a.url, a.model, prompt, a.max_tokens, a.api_key, extra)[
                        "ttft_s"
                    ]
                )
        cached_str = f"{median(cached):.2f}" if cached else "-"
        print(
            f"| {n} | {int(median([r['prompt_tokens'] for r in rows]))} | {median([r['ttft_s'] for r in rows]):.2f} "
            f"| {median([r['prefill_tps'] for r in rows]):.0f} | {median([r['decode_tps'] for r in rows]):.1f} "
            f"| {cached_str} |"
        )
    if a.concurrency:
        print("\n| concurrent | aggregate decode tok/s | per-request decode tok/s |")
        print("|---:|---:|---:|")
        for c in [int(x) for x in a.concurrency.split(",")]:
            out = []

            def worker(results=out):
                results.append(
                    one_request(
                        a.url,
                        a.model,
                        build_prompt(lengths[0], uuid.uuid4().hex[:8]),
                        a.max_tokens,
                        a.api_key,
                        extra,
                    )
                )

            t0 = time.perf_counter()
            ts = [threading.Thread(target=worker) for _ in range(c)]
            for t in ts:
                t.start()
            for t in ts:
                t.join()
            wall = time.perf_counter() - t0
            total = sum(r["gen_tokens"] for r in out)
            # wall includes prefill; subtract the median TTFT so the number is decode-dominated
            decode_wall = max(wall - median([r["ttft_s"] for r in out]), 1e-9)
            print(
                f"| {c} | {total / decode_wall:.0f} | {median([r['decode_tps'] for r in out]):.1f} |"
            )


if __name__ == "__main__":
    main()
