#!/usr/bin/env python3
"""Forensic GGUF metadata, template, tensor-catalog, and weight-delta auditor.

Compares a candidate GGUF checkpoint (single file or sharded directory) against a
reference stock GGUF checkpoint to determine exactly what changed:
  1. GGUF KV metadata & tokenizer.chat_template unified diff.
  2. Tensor catalog diff (added, removed, re-typed, reshaped).
  3. Dequantized weight deltas (F32, F16, BF16, Q8_0, Q6_K, Q5_0):
     - Relative Frobenius / L2 delta ||W_cand - W_ref||_2 / ||W_ref||_2
     - Cosine similarity
     - Max absolute difference
     - Row-delta L2 Z-score max (concentrated row-anomaly detector)
     - Top-k SVD energy capture (top-1, top-4, top-32, top-64) on changed 2D matrices
       to distinguish low-rank abliteration / LoRA edits from full-rank rewrites.
"""

from __future__ import annotations

import argparse
import difflib
import json
import math
import mmap
import struct
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

GGUF_MAGIC = b"GGUF"

GGML_TYPE_NAMES: dict[int, str] = {
    0: "F32",
    1: "F16",
    2: "Q4_0",
    3: "Q4_1",
    6: "Q5_0",
    7: "Q5_1",
    8: "Q8_0",
    9: "Q8_1",
    10: "Q2_K",
    11: "Q3_K",
    12: "Q4_K",
    13: "Q5_K",
    14: "Q6_K",
    15: "Q8_K",
    30: "BF16",
}

# (block_elements, block_bytes)
GGML_BLOCK_SPEC: dict[str, tuple[int, int]] = {
    "F32": (1, 4),
    "F16": (1, 2),
    "BF16": (1, 2),
    "Q8_0": (32, 34),
    "Q5_0": (32, 22),
    "Q6_K": (256, 210),
}

SCALAR_FMT: dict[int, tuple[str, int]] = {
    0: ("<B", 1),
    1: ("<b", 1),
    2: ("<H", 2),
    3: ("<h", 2),
    4: ("<I", 4),
    5: ("<i", 4),
    6: ("<f", 4),
    7: ("<?", 1),
    10: ("<Q", 8),
    11: ("<q", 8),
    12: ("<d", 8),
}


@dataclass(frozen=True)
class TensorEntry:
    name: str
    dims: tuple[int, ...]
    dtype: str
    file_path: Path
    data_offset: int
    n_elements: int


@dataclass
class GGUFCollection:
    files: list[Path]
    kv: dict[str, Any]
    tensors: dict[str, TensorEntry]


def _align(offset: int, alignment: int) -> int:
    rem = offset % alignment
    return offset if rem == 0 else offset + (alignment - rem)


def _read_gguf_file(path: Path) -> tuple[dict[str, Any], dict[str, TensorEntry]]:
    kv: dict[str, Any] = {}
    tensors: dict[str, TensorEntry] = {}
    with path.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        if mm[:4] != GGUF_MAGIC:
            raise ValueError(f"{path}: invalid GGUF magic {mm[:4]!r}")
        off = 4
        version, n_tensors, n_kv = struct.unpack_from("<IQQ", mm, off)
        off += 20
        if version not in (2, 3):
            raise ValueError(f"{path}: unsupported GGUF version {version}")

        def read_str() -> str:
            nonlocal off
            n = struct.unpack_from("<Q", mm, off)[0]
            off += 8
            s = mm[off : off + n].decode("utf-8", errors="replace")
            off += n
            return s

        def skip_val(vt: int) -> None:
            nonlocal off
            if vt in SCALAR_FMT:
                off += SCALAR_FMT[vt][1]
            elif vt == 8:
                n = struct.unpack_from("<Q", mm, off)[0]
                off += 8 + n
            elif vt == 9:
                et, cnt = struct.unpack_from("<IQ", mm, off)
                off += 12
                if et in SCALAR_FMT:
                    off += SCALAR_FMT[et][1] * cnt
                else:
                    for _ in range(cnt):
                        skip_val(et)
            else:
                raise ValueError(f"{path}: unknown GGUF value type {vt}")

        def read_val(vt: int, key: str) -> Any:
            nonlocal off
            if vt in SCALAR_FMT:
                fmt, sz = SCALAR_FMT[vt]
                val = struct.unpack_from(fmt, mm, off)[0]
                off += sz
                return val
            if vt == 8:
                return read_str()
            if vt == 9:
                et, cnt = struct.unpack_from("<IQ", mm, off)
                # Avoid materializing 250k-entry vocab arrays in Python dicts.
                if cnt > 64:
                    off += 12
                    if et in SCALAR_FMT:
                        off += SCALAR_FMT[et][1] * cnt
                    else:
                        for _ in range(cnt):
                            skip_val(et)
                    return f"<array type={et} len={cnt}>"
                off += 12
                return [read_val(et, key) for _ in range(cnt)]
            raise ValueError(f"{path}: unknown GGUF value type {vt} for {key}")

        for _ in range(n_kv):
            key = read_str()
            vt = struct.unpack_from("<I", mm, off)[0]
            off += 4
            kv[key] = read_val(vt, key)

        alignment = int(kv.get("general.alignment", 32))
        raw_tensors: list[tuple[str, tuple[int, ...], str, int]] = []
        for _ in range(n_tensors):
            tname = read_str()
            nd = struct.unpack_from("<I", mm, off)[0]
            off += 4
            dims = struct.unpack_from(f"<{nd}Q", mm, off)
            off += 8 * nd
            ttype = struct.unpack_from("<I", mm, off)[0]
            off += 4
            toff = struct.unpack_from("<Q", mm, off)[0]
            off += 8
            raw_tensors.append(
                (tname, dims, GGML_TYPE_NAMES.get(ttype, f"T{ttype}"), toff)
            )

        data_start = _align(off, alignment)
        for tname, dims, dtype, toff in raw_tensors:
            n_elem = math.prod(dims) if dims else 0
            tensors[tname] = TensorEntry(
                name=tname,
                dims=dims,
                dtype=dtype,
                file_path=path,
                data_offset=data_start + toff,
                n_elements=n_elem,
            )
    return kv, tensors


def load_gguf_collection(target: Path) -> GGUFCollection:
    files = sorted(target.glob("*.gguf")) if target.is_dir() else [target]
    if not files:
        raise FileNotFoundError(f"No .gguf files found at {target}")
    merged_kv: dict[str, Any] = {}
    merged_tensors: dict[str, TensorEntry] = {}
    for p in files:
        kv, tensors = _read_gguf_file(p)
        if not merged_kv:
            merged_kv = kv
        merged_tensors.update(tensors)
    return GGUFCollection(files=files, kv=merged_kv, tensors=merged_tensors)


def dequantize_bytes(raw: memoryview | bytes, dtype: str, n_elem: int) -> np.ndarray:
    """Vectorized ggml dequantization matching external/llama.cpp ggml-quants.c."""
    if dtype == "F32":
        return np.frombuffer(raw, dtype="<f4", count=n_elem).copy()
    if dtype == "F16":
        return np.frombuffer(raw, dtype="<f2", count=n_elem).astype(np.float32)
    if dtype == "BF16":
        u16 = np.frombuffer(raw, dtype="<u2", count=n_elem).astype(np.uint32)
        return (u16 << 16).view(np.float32)
    if dtype == "Q8_0":
        nb = n_elem // 32
        arr = np.frombuffer(raw, dtype=np.uint8, count=nb * 34).reshape(nb, 34)
        d = arr[:, :2].copy().view("<f2").astype(np.float32)  # (nb, 1)
        qs = arr[:, 2:].view(np.int8).astype(np.float32)  # (nb, 32)
        return (d * qs).reshape(n_elem)
    if dtype == "Q5_0":
        nb = n_elem // 32
        arr = np.frombuffer(raw, dtype=np.uint8, count=nb * 22).reshape(nb, 22)
        d = arr[:, :2].copy().view("<f2").astype(np.float32)  # (nb, 1)
        qh = arr[:, 2:6].copy().view("<u4")  # (nb, 1)
        qs = arr[:, 6:22]  # (nb, 16)
        j = np.arange(16, dtype=np.uint32)[None, :]
        xh0 = (((qh >> j) & 1) << 4).astype(np.int32)
        xh1 = (((qh >> (j + 16)) & 1) << 4).astype(np.int32)
        x0 = ((qs & 0x0F).astype(np.int32) | xh0) - 16
        x1 = ((qs >> 4).astype(np.int32) | xh1) - 16
        out = np.empty((nb, 32), dtype=np.float32)
        out[:, :16] = x0 * d
        out[:, 16:] = x1 * d
        return out.reshape(n_elem)
    if dtype == "Q6_K":
        nb = n_elem // 256
        arr = np.frombuffer(raw, dtype=np.uint8, count=nb * 210).reshape(nb, 210)
        ql = arr[:, :128]
        qh = arr[:, 128:192]
        sc = arr[:, 192:208].view(np.int8).astype(np.float32)
        d = arr[:, 208:210].copy().view("<f2").astype(np.float32)  # (nb, 1)
        out = np.empty((nb, 256), dtype=np.float32)
        is_idx = np.arange(32) // 16  # 0..0 (16), 1..1 (16)
        for half in (0, 1):
            ql_h = ql[:, half * 64 : (half + 1) * 64]
            qh_h = qh[:, half * 32 : (half + 1) * 32]
            sc_h = sc[:, half * 8 : (half + 1) * 8]
            q1 = ((ql_h[:, :32] & 0x0F) | (((qh_h >> 0) & 3) << 4)).astype(
                np.int32
            ) - 32
            q2 = ((ql_h[:, 32:] & 0x0F) | (((qh_h >> 2) & 3) << 4)).astype(
                np.int32
            ) - 32
            q3 = ((ql_h[:, :32] >> 4) | (((qh_h >> 4) & 3) << 4)).astype(np.int32) - 32
            q4 = ((ql_h[:, 32:] >> 4) | (((qh_h >> 6) & 3) << 4)).astype(np.int32) - 32
            base = half * 128
            out[:, base + 0 : base + 32] = d * sc_h[:, is_idx + 0] * q1
            out[:, base + 32 : base + 64] = d * sc_h[:, is_idx + 2] * q2
            out[:, base + 64 : base + 96] = d * sc_h[:, is_idx + 4] * q3
            out[:, base + 96 : base + 128] = d * sc_h[:, is_idx + 6] * q4
        return out.reshape(n_elem)
    raise ValueError(f"Unsupported ggml dtype: {dtype}")


def read_tensor_slice(
    entry: TensorEntry,
    mmaps: dict[Path, mmap.mmap],
    max_elements: int | None = None,
) -> tuple[np.ndarray, bool]:
    """Read and dequantize a tensor (or leading rows up to max_elements)."""
    blk_el, blk_bytes = GGML_BLOCK_SPEC[entry.dtype]
    # GGML stores dims[0] as the innermost contiguous dimension (columns/row length).
    row_len = entry.dims[0]
    n_rows = entry.n_elements // row_len if row_len else 0
    truncated = False
    if max_elements is not None and entry.n_elements > max_elements:
        rows_to_read = max(1, max_elements // row_len)
        # Ensure total elements is a multiple of blk_el.
        while (rows_to_read * row_len) % blk_el != 0 and rows_to_read > 1:
            rows_to_read -= 1
        n_elem = rows_to_read * row_len
        truncated = True
    else:
        rows_to_read = n_rows
        n_elem = entry.n_elements

    n_bytes = (n_elem // blk_el) * blk_bytes
    mm = mmaps[entry.file_path]
    view = memoryview(mm)[entry.data_offset : entry.data_offset + n_bytes]
    arr = dequantize_bytes(view, entry.dtype, n_elem)
    if len(entry.dims) >= 2:
        arr = arr.reshape(rows_to_read, row_len)
    return arr, truncated


def classify_tensor(name: str) -> str:
    if name == "per_layer_token_embd.weight" or "ple" in name:
        return "ple"
    if name in ("token_embd.weight", "output.weight"):
        return "embed_head"
    if "ffn_gate_inp.weight" in name:
        return "moe_router"
    if "_exps." in name:
        return "moe_routed_exps"
    if "_shexp." in name:
        return "moe_shared_exp"
    if "ssm_" in name:
        return "gdn_linear_attn"
    if "attn_" in name:
        return "full_attn"
    if "hc_" in name:
        return "hyper_conn"
    if "norm" in name:
        return "norm"
    return "other"


def compute_metrics(
    cand: np.ndarray, ref: np.ndarray, compute_svd: bool = False
) -> dict[str, Any]:
    diff = cand - ref
    ref_norm = float(np.linalg.norm(ref))
    cand_norm = float(np.linalg.norm(cand))
    diff_norm = float(np.linalg.norm(diff))
    rel_l2 = diff_norm / (ref_norm + 1e-12)
    denom = ref_norm * cand_norm
    cos_sim = float(np.sum(cand * ref, dtype=np.float64) / denom) if denom > 0 else 1.0
    max_abs = float(np.max(np.abs(diff))) if diff.size else 0.0

    row_z_max = 0.0
    if diff.ndim == 2 and diff.shape[0] >= 8 and diff_norm > 0:
        row_norms = np.linalg.norm(diff, axis=1)
        mu = float(np.mean(row_norms))
        sd = float(np.std(row_norms))
        if sd > 1e-12:
            row_z_max = float((np.max(row_norms) - mu) / sd)

    res: dict[str, Any] = {
        "rel_l2": rel_l2,
        "cos_sim": cos_sim,
        "max_abs": max_abs,
        "row_z_max": row_z_max,
        "ref_norm": ref_norm,
        "cand_norm": cand_norm,
    }

    if compute_svd and diff.ndim == 2 and min(diff.shape) >= 8 and diff_norm > 0:
        s = np.linalg.svd(diff, compute_uv=False)
        e = s.astype(np.float64) ** 2
        total_e = float(np.sum(e)) + 1e-18
        res["svd"] = {
            "shape": list(diff.shape),
            "top1_e": float(np.sum(e[:1]) / total_e),
            "top4_e": float(np.sum(e[:4]) / total_e),
            "top16_e": float(np.sum(e[:16]) / total_e),
            "top32_e": float(np.sum(e[:32]) / total_e),
            "top64_e": float(np.sum(e[:64]) / total_e),
            "s1": float(s[0]),
            "s32": float(s[31]) if len(s) >= 32 else 0.0,
            "s33": float(s[32]) if len(s) >= 33 else 0.0,
            "s64": float(s[63]) if len(s) >= 64 else 0.0,
        }
    return res


def run_self_test() -> None:
    rng = np.random.default_rng(42)

    # 1. F32 / F16 / BF16 round-trip
    x = rng.standard_normal(64).astype(np.float32)
    assert np.allclose(dequantize_bytes(x.tobytes(), "F32", 64), x)
    x16 = x.astype(np.float16)
    assert np.allclose(
        dequantize_bytes(x16.tobytes(), "F16", 64), x16.astype(np.float32)
    )
    bf16_raw = (x.view(np.uint32) >> 16).astype("<u2")
    bf16_exp = (bf16_raw.astype(np.uint32) << 16).view(np.float32)
    assert np.allclose(dequantize_bytes(bf16_raw.tobytes(), "BF16", 64), bf16_exp)

    # 2. Q8_0 single block
    d = np.float16(0.25)
    qs = np.arange(-16, 16, dtype=np.int8)
    raw_q8 = d.tobytes() + qs.tobytes()
    assert np.allclose(
        dequantize_bytes(raw_q8, "Q8_0", 32), float(d) * qs.astype(np.float32)
    )

    # 3. Q5_0 single block
    d5 = np.float16(0.5)
    vals5 = np.arange(-16, 16, dtype=np.int32)
    u5 = vals5 + 16
    qh_int = 0
    qs5 = bytearray(16)
    for j in range(16):
        v0 = int(u5[j])
        v1 = int(u5[j + 16])
        lo0 = v0 & 0x0F
        hi0 = (v0 >> 4) & 1
        lo1 = v1 & 0x0F
        hi1 = (v1 >> 4) & 1
        qs5[j] = lo0 | (lo1 << 4)
        qh_int |= hi0 << j
        qh_int |= hi1 << (j + 16)
    raw_q5 = d5.tobytes() + struct.pack("<I", qh_int) + bytes(qs5)
    assert np.allclose(
        dequantize_bytes(raw_q5, "Q5_0", 32), float(d5) * vals5.astype(np.float32)
    )

    # 4. Q6_K single block (256 elems)
    d6 = np.float16(0.125)
    sc6 = np.arange(1, 17, dtype=np.int8)
    ql6 = rng.integers(0, 256, size=128, dtype=np.uint8)
    qh6 = rng.integers(0, 256, size=64, dtype=np.uint8)
    raw_q6 = ql6.tobytes() + qh6.tobytes() + sc6.tobytes() + d6.tobytes()
    got6 = dequantize_bytes(raw_q6, "Q6_K", 256)
    # Scalar reference matching ggml-quants.c:1960-1976
    exp6 = np.zeros(256, dtype=np.float32)
    y_off = ql_off = qh_off = sc_off = 0
    for _ in range(2):
        for l_idx in range(32):
            is_v = l_idx // 16
            q1 = (
                (int(ql6[ql_off + l_idx]) & 0xF)
                | (((int(qh6[qh_off + l_idx]) >> 0) & 3) << 4)
            ) - 32
            q2 = (
                (int(ql6[ql_off + l_idx + 32]) & 0xF)
                | (((int(qh6[qh_off + l_idx]) >> 2) & 3) << 4)
            ) - 32
            q3 = (
                (int(ql6[ql_off + l_idx]) >> 4)
                | (((int(qh6[qh_off + l_idx]) >> 4) & 3) << 4)
            ) - 32
            q4 = (
                (int(ql6[ql_off + l_idx + 32]) >> 4)
                | (((int(qh6[qh_off + l_idx]) >> 6) & 3) << 4)
            ) - 32
            exp6[y_off + l_idx + 0] = float(d6) * float(sc6[sc_off + is_v + 0]) * q1
            exp6[y_off + l_idx + 32] = float(d6) * float(sc6[sc_off + is_v + 2]) * q2
            exp6[y_off + l_idx + 64] = float(d6) * float(sc6[sc_off + is_v + 4]) * q3
            exp6[y_off + l_idx + 96] = float(d6) * float(sc6[sc_off + is_v + 6]) * q4
        y_off += 128
        ql_off += 64
        qh_off += 32
        sc_off += 8
    assert np.allclose(got6, exp6, atol=1e-6), (
        f"Q6_K mismatch: max={np.max(np.abs(got6 - exp6))}"
    )

    # 5. SVD rank-32 & row-outlier detection sanity check
    base = rng.standard_normal((128, 128)).astype(np.float32)
    lora = (rng.standard_normal((128, 32)) @ rng.standard_normal((32, 128))).astype(
        np.float32
    ) * 0.05
    m_lora = compute_metrics(base + lora, base, compute_svd=True)
    assert m_lora["svd"]["top32_e"] > 0.999
    assert m_lora["row_z_max"] < 5.0

    poisoned = base.copy()
    poisoned[7, :] += 10.0
    m_pois = compute_metrics(poisoned, base, compute_svd=False)
    assert m_pois["row_z_max"] > 10.0

    print(
        "gguf-forensic-diff self-test PASSED (F32, F16, BF16, Q8_0, Q5_0, Q6_K, SVD, row-Z)."
    )


def main() -> int:
    ap = argparse.ArgumentParser(description="Forensic GGUF weight & metadata auditor")
    ap.add_argument(
        "--self-test", action="store_true", help="Run dequantizer & metric self-tests"
    )
    ap.add_argument(
        "--candidate", type=Path, help="Candidate GGUF file or sharded directory"
    )
    ap.add_argument(
        "--reference", type=Path, help="Reference stock GGUF file or sharded directory"
    )
    ap.add_argument(
        "--max-elements",
        type=int,
        default=16_777_216,
        help="Max elements to read per huge tensor (default 16M; leading rows sampled)",
    )
    ap.add_argument(
        "--svd-tensors",
        type=int,
        default=12,
        help="Number of top-delta 2D dense tensors to run exact SVD rank analysis on",
    )
    ap.add_argument(
        "--json-out", type=Path, help="Write full structured JSON report to path"
    )
    args = ap.parse_args()

    if args.self_test:
        run_self_test()
        return 0

    if not args.candidate or not args.reference:
        ap.error("--candidate and --reference are required unless --self-test is set")

    cand = load_gguf_collection(args.candidate)
    ref = load_gguf_collection(args.reference)

    # 1. KV metadata diff
    all_kv_keys = sorted(set(cand.kv) | set(ref.kv))
    kv_added = {k: cand.kv[k] for k in all_kv_keys if k not in ref.kv}
    kv_removed = {k: ref.kv[k] for k in all_kv_keys if k not in cand.kv}
    kv_changed: dict[str, dict[str, Any]] = {}
    template_diff: list[str] = []
    for k in all_kv_keys:
        if k in cand.kv and k in ref.kv and cand.kv[k] != ref.kv[k]:
            if k == "tokenizer.chat_template":
                template_diff = list(
                    difflib.unified_diff(
                        str(ref.kv[k]).splitlines(),
                        str(cand.kv[k]).splitlines(),
                        fromfile="reference",
                        tofile="candidate",
                        lineterm="",
                    )
                )
                kv_changed[k] = {
                    "ref_len": len(str(ref.kv[k])),
                    "cand_len": len(str(cand.kv[k])),
                    "diff_lines": len(template_diff),
                }
            else:
                kv_changed[k] = {"ref": ref.kv[k], "cand": cand.kv[k]}

    # 2. Tensor catalog diff
    cand_names = set(cand.tensors)
    ref_names = set(ref.tensors)
    t_added = sorted(cand_names - ref_names)
    t_removed = sorted(ref_names - cand_names)
    t_common = sorted(cand_names & ref_names)

    dtype_transitions = Counter(
        (ref.tensors[n].dtype, cand.tensors[n].dtype) for n in t_common
    )
    shape_mismatches = [
        {"name": n, "ref": ref.tensors[n].dims, "cand": cand.tensors[n].dims}
        for n in t_common
        if ref.tensors[n].dims != cand.tensors[n].dims
    ]

    # 3. Weight delta pass across all common tensors
    mmaps: dict[Path, mmap.mmap] = {}
    open_files = []
    try:
        for p in set(cand.files) | set(ref.files):
            f = p.open("rb")
            open_files.append(f)
            mmaps[p] = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)

        per_tensor: list[dict[str, Any]] = []
        skipped: list[dict[str, str]] = []
        for name in t_common:
            ct = cand.tensors[name]
            rt = ref.tensors[name]
            if ct.dims != rt.dims:
                skipped.append({"name": name, "reason": "shape_mismatch"})
                continue
            if ct.dtype not in GGML_BLOCK_SPEC or rt.dtype not in GGML_BLOCK_SPEC:
                skipped.append(
                    {"name": name, "reason": f"dtype {rt.dtype}->{ct.dtype}"}
                )
                continue
            c_arr, c_trunc = read_tensor_slice(ct, mmaps, args.max_elements)
            r_arr, r_trunc = read_tensor_slice(rt, mmaps, args.max_elements)
            m = min(c_arr.shape[0], r_arr.shape[0])
            if c_arr.shape[0] != r_arr.shape[0]:
                c_arr = c_arr[:m]
                r_arr = r_arr[:m]
            metrics = compute_metrics(c_arr, r_arr, compute_svd=False)
            per_tensor.append(
                {
                    "name": name,
                    "group": classify_tensor(name),
                    "dims": list(ct.dims),
                    "ref_dtype": rt.dtype,
                    "cand_dtype": ct.dtype,
                    "truncated": c_trunc or r_trunc,
                    **metrics,
                }
            )

        # 4. Run exact SVD rank analysis on top-delta 2D dense tensors (max dim <= 8192)
        svd_candidates = [
            row
            for row in sorted(per_tensor, key=lambda r: r["rel_l2"], reverse=True)
            if len(row["dims"]) == 2
            and not row["truncated"]
            and max(row["dims"]) <= 8192
            and min(row["dims"]) >= 64
            and row["rel_l2"] > 0.005
        ]
        # Pick representative mix across groups + top overall
        selected_svd: list[dict[str, Any]] = []
        seen_names: set[str] = set()
        for grp in (
            "full_attn",
            "gdn_linear_attn",
            "moe_shared_exp",
            "hyper_conn",
            "moe_router",
        ):
            for row in svd_candidates:
                if row["group"] == grp and row["name"] not in seen_names:
                    selected_svd.append(row)
                    seen_names.add(row["name"])
                    if sum(1 for s in selected_svd if s["group"] == grp) >= 2:
                        break
        for row in svd_candidates:
            if len(selected_svd) >= args.svd_tensors:
                break
            if row["name"] not in seen_names:
                selected_svd.append(row)
                seen_names.add(row["name"])

        svd_results: list[dict[str, Any]] = []
        for row in selected_svd[: args.svd_tensors]:
            name = row["name"]
            c_arr, _ = read_tensor_slice(cand.tensors[name], mmaps, args.max_elements)
            r_arr, _ = read_tensor_slice(ref.tensors[name], mmaps, args.max_elements)
            m = compute_metrics(c_arr, r_arr, compute_svd=True)
            svd_results.append(
                {
                    "name": name,
                    "group": row["group"],
                    "ref_dtype": row["ref_dtype"],
                    "cand_dtype": row["cand_dtype"],
                    "rel_l2": m["rel_l2"],
                    "cos_sim": m["cos_sim"],
                    "row_z_max": m["row_z_max"],
                    **m.get("svd", {}),
                }
            )
    finally:
        for mm in mmaps.values():
            mm.close()
        for f in open_files:
            f.close()

    # Aggregate by component group
    by_group: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for row in per_tensor:
        by_group[row["group"]].append(row)

    group_summary: dict[str, dict[str, Any]] = {}
    for grp, rows in sorted(by_group.items()):
        rels = np.array([r["rel_l2"] for r in rows], dtype=np.float64)
        coss = np.array([r["cos_sim"] for r in rows], dtype=np.float64)
        rzs = np.array([r["row_z_max"] for r in rows], dtype=np.float64)
        dtypes = dict(Counter(f"{r['ref_dtype']}->{r['cand_dtype']}" for r in rows))
        group_summary[grp] = {
            "count": len(rows),
            "dtypes": dtypes,
            "rel_l2_min": float(np.min(rels)),
            "rel_l2_median": float(np.median(rels)),
            "rel_l2_p95": float(np.percentile(rels, 95)),
            "rel_l2_max": float(np.max(rels)),
            "cos_min": float(np.min(coss)),
            "cos_median": float(np.median(coss)),
            "row_z_max": float(np.max(rzs)),
            "top_tensor": max(rows, key=lambda r: r["rel_l2"])["name"],
        }

    # Layer-by-layer median rel_l2 across blk.0..blk.39
    by_layer: dict[int, list[dict[str, Any]]] = defaultdict(list)
    for row in per_tensor:
        parts = row["name"].split(".")
        if len(parts) >= 2 and parts[0] == "blk" and parts[1].isdigit():
            by_layer[int(parts[1])].append(row)
    layer_summary = {
        str(layer): {
            "n_tensors": len(rows),
            "dense_median_rel_l2": float(
                np.median(
                    [
                        r["rel_l2"]
                        for r in rows
                        if r["group"]
                        in ("full_attn", "gdn_linear_attn", "moe_shared_exp")
                    ]
                )
            ),
            "dense_max_rel_l2": float(
                np.max(
                    [
                        r["rel_l2"]
                        for r in rows
                        if r["group"]
                        in ("full_attn", "gdn_linear_attn", "moe_shared_exp")
                    ]
                )
            ),
            "exps_median_rel_l2": float(
                np.median(
                    [r["rel_l2"] for r in rows if r["group"] == "moe_routed_exps"]
                )
            )
            if any(r["group"] == "moe_routed_exps" for r in rows)
            else 0.0,
        }
        for layer, rows in sorted(by_layer.items())
    }

    report = {
        "candidate_files": [p.name for p in cand.files],
        "reference_files": [p.name for p in ref.files],
        "kv_added": kv_added,
        "kv_removed": kv_removed,
        "kv_changed": kv_changed,
        "chat_template_diff": template_diff,
        "tensors_ref": len(ref.tensors),
        "tensors_cand": len(cand.tensors),
        "tensors_common": len(t_common),
        "tensors_added": t_added,
        "tensors_removed": t_removed,
        "shape_mismatches": shape_mismatches,
        "dtype_transitions": {
            f"{a}->{b}": c for (a, b), c in sorted(dtype_transitions.items())
        },
        "skipped": skipped,
        "group_summary": group_summary,
        "top20_by_rel_l2": sorted(per_tensor, key=lambda r: r["rel_l2"], reverse=True)[
            :20
        ],
        "top10_by_row_z": sorted(
            per_tensor, key=lambda r: r["row_z_max"], reverse=True
        )[:10],
        "svd_analysis": svd_results,
        "layer_summary": layer_summary,
    }

    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(json.dumps(report, indent=2) + "\n")

    # Concise human-readable stdout report
    print("=== GGUF Forensic Diff ===")
    print(
        f"Reference: {len(ref.tensors)} tensors ({', '.join(p.name for p in ref.files)})"
    )
    print(
        f"Candidate: {len(cand.tensors)} tensors ({', '.join(p.name for p in cand.files)})"
    )
    print(
        f"Common: {len(t_common)} | Added: {len(t_added)} | Removed: {len(t_removed)} | Shape diffs: {len(shape_mismatches)}"
    )
    print(
        f"KV added: {len(kv_added)} | KV removed: {len(kv_removed)} | KV changed: {len(kv_changed)}"
    )
    print("\n--- Dtype Transitions (ref -> cand) ---")
    for k, v in report["dtype_transitions"].items():
        print(f"  {k:15s}: {v}")

    print("\n--- Per-Component Weight Delta Summary ---")
    print(
        f"{'Group':18s} {'N':>4s} {'Med relL2':>10s} {'P95 relL2':>10s} {'Max relL2':>10s} {'Med cos':>10s} {'Max rowZ':>9s}"
    )
    for grp, s in group_summary.items():
        print(
            f"{grp:18s} {s['count']:4d} {s['rel_l2_median']:10.5f} {s['rel_l2_p95']:10.5f} "
            f"{s['rel_l2_max']:10.5f} {s['cos_median']:10.6f} {s['row_z_max']:9.2f}"
        )

    print("\n--- Top 15 Most-Changed Tensors (by rel_l2) ---")
    for r in report["top20_by_rel_l2"][:15]:
        print(
            f"  {r['name']:42s} {r['ref_dtype']:4s}->{r['cand_dtype']:4s} "
            f"relL2={r['rel_l2']:.5f} cos={r['cos_sim']:.6f} rowZ={r['row_z_max']:.2f}"
        )

    print("\n--- Top 10 Row-Outlier Z-Scores (Microsoft Nov 2026 signature check) ---")
    for r in report["top10_by_row_z"]:
        print(
            f"  {r['name']:42s} group={r['group']:16s} relL2={r['rel_l2']:.5f} rowZ={r['row_z_max']:.2f}"
        )

    if svd_results:
        print(
            "\n--- SVD Rank Analysis of ΔW = W_cand - W_ref (energy fraction in top-k singular values) ---"
        )
        print(
            f"{'Tensor':38s} {'Shape':13s} {'relL2':>8s} {'Top1':>6s} {'Top4':>6s} {'Top16':>6s} {'Top32':>6s} {'Top64':>6s} {'s32/s33':>8s}"
        )
        for s in svd_results:
            ratio = (s["s32"] / s["s33"]) if s.get("s33", 0) > 1e-12 else 0.0
            print(
                f"{s['name']:38s} {s.get('shape')!s:13s} {s['rel_l2']:8.5f} "
                f"{s.get('top1_e', 0):6.3f} {s.get('top4_e', 0):6.3f} {s.get('top16_e', 0):6.3f} "
                f"{s.get('top32_e', 0):6.3f} {s.get('top64_e', 0):6.3f} {ratio:8.2f}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
