#!/usr/bin/env python3
"""Valida un JSONL de tareas de especialización sin invocar ningún modelo.

Cada tarea se ejecuta contra una solución de referencia: todos los casos del
contrato y todos los ocultos deben pasar. Sirve para garantizar que el examen
es resoluble y que los contratos no tienen erratas antes de gastar GPU.

Uso:
    python3 experiments/especializacion/validate_tasks.py \
        experiments/especializacion/heldout/tasks.jsonl
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate  # noqa: E402

REFERENCE_SOLUTIONS: dict[str, str] = {
    "count_vowels": """
def count_vowels(s):
    return sum(1 for c in s.lower() if c in "aeiou")
""",
    "binary_search": """
import bisect

def binary_search(arr, target):
    i = bisect.bisect_left(arr, target)
    return i if i < len(arr) and arr[i] == target else -1
""",
    "title_case": """
def title_case(s):
    return " ".join(w.capitalize() for w in s.split())
""",
    "gcd": """
import math

def gcd(a, b):
    return math.gcd(a, b)
""",
    "transpose": """
def transpose(matrix):
    return [list(row) for row in zip(*matrix)]
""",
    "is_anagram": """
def is_anagram(a, b):
    def norm(s):
        return sorted(c for c in s.lower() if c.isalnum())
    return norm(a) == norm(b)
""",
    "fib": """
def fib(n):
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a
""",
    "sum_even": """
def sum_even(nums):
    return sum(n for n in nums if n % 2 == 0)
""",
    "caesar": """
def caesar(s, k):
    out = []
    for ch in s:
        if "a" <= ch <= "z":
            out.append(chr((ord(ch) - 97 + k) % 26 + 97))
        else:
            out.append(ch)
    return "".join(out)
""",
    "unique_sorted": """
def unique_sorted(nums):
    return sorted(set(nums))
""",
    "safe_div": """
def safe_div(a, b):
    return None if b == 0 else a / b
""",
    "rotate": """
def rotate(nums, k):
    if not nums:
        return []
    k %= len(nums)
    if k == 0:
        return list(nums)
    return list(nums[-k:] + nums[:-k])
""",
    # --- Conjunto A: tareas de entrenamiento (deben ser solubles o el
    # rejection sampling rechazaría todos los candidatos) ---
    "rle": """
def rle_encode(s):
    if not s:
        return []
    out = [[s[0], 1]]
    for c in s[1:]:
        if c == out[-1][0]:
            out[-1][1] += 1
        else:
            out.append([c, 1])
    return out
""",
    "merge_intervals": """
def merge_intervals(intervals):
    if not intervals:
        return []
    ordered = sorted(intervals, key=lambda x: x[0])
    merged = [list(ordered[0])]
    for start, end in ordered[1:]:
        if start <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], end)
        else:
            merged.append([start, end])
    return merged
""",
    "parse_duration": """
import re

def parse_duration(s):
    if not s:
        return 0
    total = 0
    for value, unit in re.findall(r"(\d+)([hms])", s):
        total += int(value) * {"h": 3600, "m": 60, "s": 1}[unit]
    return total
""",
    "slugify": """
import re

def slugify(s):
    s = s.lower().replace(" ", "-").replace("_", "-")
    s = re.sub(r"[^a-z0-9-]", "", s)
    return re.sub(r"-+", "-", s).strip("-")
""",
    "chunk": """
def chunk(items, size):
    if size <= 0:
        raise ValueError("size must be positive")
    return [items[i:i + size] for i in range(0, len(items), size)]
""",
    "word_count": """
def word_count(text):
    counts = {}
    for word in text.lower().split():
        counts[word] = counts.get(word, 0) + 1
    return counts
""",
    "flatten": """
def flatten(nested):
    out = []
    for item in nested:
        if isinstance(item, list):
            out.extend(flatten(item))
        else:
            out.append(item)
    return out
""",
    "dedupe": """
def dedupe(items):
    return list(dict.fromkeys(items))
""",
    "clamp": """
def clamp(x, lo, hi):
    if lo > hi:
        raise ValueError("lo > hi")
    return max(lo, min(x, hi))
""",
    "roman": """
def to_roman(n):
    table = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ]
    out = []
    for value, symbol in table:
        while n >= value:
            out.append(symbol)
            n -= value
    return "".join(out)
""",
    "median": """
def median(values):
    if not values:
        raise ValueError("empty")
    ordered = sorted(values)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return (ordered[mid - 1] + ordered[mid]) / 2
""",
    "is_palindrome": """
def is_palindrome(s):
    normalized = [c.lower() for c in s if c.isalnum()]
    return normalized == normalized[::-1]
""",
}


def check_contract(task: dict, code: str) -> tuple[bool, str]:
    ns: dict = {}
    try:
        exec(compile(code, f"{task['id']}.py", "exec"), ns)
    except Exception as exc:
        return False, f"la solución de referencia no carga: {exc!r}"
    for index, expr in enumerate(task["contract"]):
        try:
            if not bool(eval(expr, ns)):
                return False, f"contrato [{index}] no pasa: {expr}"
        except Exception as exc:
            return False, f"contrato [{index}] lanza {exc!r}: {expr}"
    return True, ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tasks")
    args = parser.parse_args(argv)

    tasks = [
        json.loads(line)
        for line in Path(args.tasks).read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    if not tasks:
        print("no hay tareas", file=sys.stderr)
        return 2

    ids = [t["id"] for t in tasks]
    if len(ids) != len(set(ids)):
        print("ids duplicados", file=sys.stderr)
        return 2

    failures = 0
    print(f"{'tarea':<18} {'contrato':<9} {'ocultos':<9} estado")
    for task in tasks:
        code = REFERENCE_SOLUTIONS.get(task["id"])
        if code is None:
            print(f"{task['id']:<18} {'—':<9} {'—':<9} SIN REFERENCIA")
            failures += 1
            continue
        ok_contract, detail = check_contract(task, code)
        hidden = task.get("hidden") or []
        ok_hidden = True
        if hidden:
            ok_hidden = evaluate.check_hidden(task, code.lstrip()) is True
        status = "OK" if ok_contract and ok_hidden else f"FALLO {detail}"
        if not (ok_contract and ok_hidden):
            failures += 1
        print(
            f"{task['id']:<18} {'OK' if ok_contract else 'FALLO':<9} "
            f"{('OK' if ok_hidden else 'FALLO') if hidden else '—':<9} {status}"
        )

    print(f"\n{len(tasks) - failures}/{len(tasks)} tareas válidas")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
