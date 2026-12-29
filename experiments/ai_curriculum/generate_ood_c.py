#!/usr/bin/env python3
"""Banco OOD-C de transferencia para T6-13 (Reglas 15, 19, 22, 26, 28).

Tres familias NUEVAS y disjuntas de las 12 del curriculo IA avanzado
(`linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`, `softmax`,
`layernorm_forward`, `attention_scores`, `cross_entropy`, `conv2d_valid`,
`max_pool2d`, `precision_recall_f1`, `positional_encoding`) y de OOD/OOD-B.
Formas y valores mas dificiles, en Python estandar (sin numpy/torch), con
checks ocultos deterministicos.

Diseno pre-registrado (DOCS/PREREGISTRO_T6_13_2026-12-28.md):
3 familias x 3 semillas de banco (42, 84, 126) x 30 tareas = 270 instancias.
Cada tarea tiene stub (debe FALLAR el check) y referencia (debe PASARLO);
`--validate-all` lo verifica antes de congelar el banco (Regla 15/22).

La medicion pareada adaptador vs base 4-bit (QLoRA + eval con modelo local)
NO se ejecuta aqui: requiere el lane GPU/WSL2 con
experiments/especializacion/requirements-train.txt. Este modulo deja el banco
y la validacion offline listos; la nota #13 no sube sin esa medicion (Regla 24).
"""

from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent

SEEDS = (42, 84, 126)
PER_FAMILY = 30

# --- adam_step -------------------------------------------------------------

ADAM_FILE = "adam_opt.py"
ADAM_STUB = "def adam_step(params, grads, m, v, t, lr, beta1=0.9, beta2=0.999, eps=1e-8, weight_decay=0.0):\n    return None\n"
ADAM_SPEC = (
    "Implementa el paso del optimizador Adam/AdamW. Dados parametros p, gradientes g, "
    "primer y segundo momento m,v (del paso anterior) y el numero de paso t (1-based), "
    "actualiza m = beta1*m + (1-beta1)*g, v = beta2*v + (1-beta2)*g^2, calcula "
    "m_hat = m/(1-beta1**t), v_hat = v/(1-beta2**t), y devuelve la lista de parametros "
    "nuevos. Con weight_decay=0 es Adam clasico; con wd>0 usa decaimiento desacoplado "
    "p = p*(1-lr*wd) antes de restar lr*m_hat/(sqrt(v_hat)+eps). Todo en Python estandar."
)
ADAM_REF = (
    "import math\n\n"
    "def adam_step(params, grads, m, v, t, lr, beta1=0.9, beta2=0.999, eps=1e-8, weight_decay=0.0):\n"
    "    out = []\n"
    "    for i in range(len(params)):\n"
    "        g = grads[i]\n"
    "        mi = beta1 * m[i] + (1.0 - beta1) * g\n"
    "        vi = beta2 * v[i] + (1.0 - beta2) * g * g\n"
    "        mhat = mi / (1.0 - beta1 ** t)\n"
    "        vhat = vi / (1.0 - beta2 ** t)\n"
    "        p = params[i] * (1.0 - lr * weight_decay)\n"
    "        p = p - lr * mhat / (math.sqrt(vhat) + eps)\n"
    "        out.append(p)\n"
    "    return out\n"
)


def adam_case(rng: random.Random):
    import math

    n = rng.randint(5, 9)
    params = [float(rng.randint(-6, 6)) for _ in range(n)]
    grads = [float(rng.randint(-5, 5)) for _ in range(n)]
    m = [float(rng.randint(-2, 2)) for _ in range(n)]
    v = [float(rng.randint(0, 4)) for _ in range(n)]
    t = rng.randint(1, 6)
    lr = rng.choice([0.001, 0.003, 0.01])
    beta1, beta2, eps = 0.9, 0.999, 1e-8
    wd = rng.choice([0.0, 0.0, 0.0, 0.01])
    expected = []
    for i in range(n):
        g = grads[i]
        mi = beta1 * m[i] + (1.0 - beta1) * g
        vi = beta2 * v[i] + (1.0 - beta2) * g * g
        mhat = mi / (1.0 - beta1 ** t)
        vhat = vi / (1.0 - beta2 ** t)
        p = params[i] * (1.0 - lr * wd)
        p = p - lr * mhat / (math.sqrt(vhat) + eps)
        expected.append(p)
    return (params, grads, m, v, t, lr, beta1, beta2, eps, wd, expected)


# --- clip_grad_norm --------------------------------------------------------

CLIP_FILE = "grad_clip.py"
CLIP_STUB = "def clip_grad_norm(grads, max_norm):\n    return None\n"
CLIP_SPEC = (
    "Implementa recorte de gradiente por norma global (L2). Calcula "
    "total_norm = sqrt(sum(g*g for g in grads)). Si total_norm > max_norm, escala "
    "todos los gradientes por el factor max_norm/(total_norm+1e-6); si no, los deja "
    "igual. Devuelve la lista de gradientes resultante (Python estandar, sin torch)."
)
CLIP_REF = (
    "import math\n\n"
    "def clip_grad_norm(grads, max_norm):\n"
    "    total = math.sqrt(sum(g * g for g in grads))\n"
    "    if total > max_norm:\n"
    "        coef = max_norm / (total + 1e-6)\n"
    "        return [g * coef for g in grads]\n"
    "    return list(grads)\n"
)


def clip_case(rng: random.Random):
    import math

    n = rng.randint(6, 12)
    grads = [float(rng.randint(-4, 4)) for _ in range(n)]
    norm = math.sqrt(sum(g * g for g in grads))
    # Mezcla ambos regimenes: umbral muy pequeno (recorta) y muy grande (no recorta),
    # y a veces uno cercano para hacer depender la rama de la norma real.
    max_norm = rng.choice([0.5, 1.0, 2.0, 50.0, max(0.1, norm * rng.choice([0.5, 1.5]))])
    if norm > max_norm:
        coef = max_norm / (norm + 1e-6)
        expected = [g * coef for g in grads]
    else:
        expected = list(grads)
    return (grads, max_norm, expected)


# --- cosine_lr_schedule ----------------------------------------------------

LR_FILE = "lr_schedule.py"
LR_STUB = "def cosine_lr_schedule(steps, total_steps, base_lr, warmup_steps=0, min_lr=0.0):\n    return None\n"
LR_SPEC = (
    "Implementa un programador de tasa de aprendizaje cosine con calentamiento lineal. "
    "Recibe una lista de pasos `steps` y devuelve la lista de lr correspondiente. "
    "Si warmup_steps>0 y step<warmup_steps: lr = base_lr * step/warmup_steps (lineal de 0). "
    "Si no: progreso = (step-warmup_steps)/max(1,total_steps-warmup_steps) (0 si no hay "
    "warmup: step/total_steps), recortado a [0,1]; lr = min_lr + 0.5*(base_lr-min_lr)*"
    "(1+cos(pi*progreso)). Python estandar con math.cos."
)
LR_REF = (
    "import math\n\n"
    "def cosine_lr_schedule(steps, total_steps, base_lr, warmup_steps=0, min_lr=0.0):\n"
    "    out = []\n"
    "    for step in steps:\n"
    "        if warmup_steps > 0 and step < warmup_steps:\n"
    "            lr = base_lr * (float(step) / float(max(1, warmup_steps)))\n"
    "        else:\n"
    "            if warmup_steps > 0:\n"
    "                progress = (step - warmup_steps) / max(1, total_steps - warmup_steps)\n"
    "            else:\n"
    "                progress = step / max(1, total_steps)\n"
    "            progress = min(1.0, max(0.0, progress))\n"
    "            lr = min_lr + 0.5 * (base_lr - min_lr) * (1.0 + math.cos(math.pi * progress))\n"
    "        out.append(lr)\n"
    "    return out\n"
)


def lr_case(rng: random.Random):
    import math

    total = rng.randint(20, 50)
    warmup = rng.choice([0, 0, 3, 5, 8])
    base_lr = rng.choice([1e-3, 3e-4, 1e-4])
    min_lr = rng.choice([0.0, 0.0, 1e-5])
    hi = total + rng.randint(0, 5)
    steps = sorted(rng.sample(range(0, hi), rng.randint(6, 10)))
    expected = []
    for step in steps:
        if warmup > 0 and step < warmup:
            lr = base_lr * (float(step) / float(max(1, warmup)))
        else:
            if warmup > 0:
                progress = (step - warmup) / max(1, total - warmup)
            else:
                progress = step / max(1, total)
            progress = min(1.0, max(0.0, progress))
            lr = min_lr + 0.5 * (base_lr - min_lr) * (1.0 + math.cos(math.pi * progress))
        expected.append(lr)
    return (steps, total, base_lr, warmup, min_lr, expected)


# --- registro comun --------------------------------------------------------

FAMILIES = {
    "adam_step": {
        "file": ADAM_FILE, "stub": ADAM_STUB, "spec": ADAM_SPEC, "ref": ADAM_REF,
        "case": adam_case, "tol": 1e-7,
    },
    "clip_grad_norm": {
        "file": CLIP_FILE, "stub": CLIP_STUB, "spec": CLIP_SPEC, "ref": CLIP_REF,
        "case": clip_case, "tol": 1e-9,
    },
    "cosine_lr_schedule": {
        "file": LR_FILE, "stub": LR_STUB, "spec": LR_SPEC, "ref": LR_REF,
        "case": lr_case, "tol": 1e-7,
    },
}

USED_FAMILIES = {
    "linear_forward", "relu_backward", "sgd_step", "mlp_forward", "softmax",
    "layernorm_forward", "attention_scores", "cross_entropy", "conv2d_valid",
    "max_pool2d", "precision_recall_f1", "positional_encoding",
}


def call_args(case: tuple) -> str:
    return ", ".join(repr(a) for a in case[:-1])


def prompt_for(name: str, case: tuple) -> str:
    fam = FAMILIES[name]
    args = call_args(case)
    expected = case[-1]
    return (
        "Implementa en Python estandar (sin numpy/torch) la funcion "
        f"`{name}` en `{fam['file']}`.\n"
        f"Especificacion: {fam['spec']}\n"
        f"Ejemplo: `{name}({args})` debe devolver `{expected!r}`.\n"
        "La entrada y la salida son listas de Python (o floats dentro de listas). "
        "Devuelve solo el codigo completo del archivo, sin explicaciones."
    )


def check_for(name: str, rng: random.Random) -> str:
    fam = FAMILIES[name]
    lines = ["import math", "import sys", "sys.path.insert(0, '.')"]
    lines.append(f"from {fam['file'][:-3]} import {name} as f")
    for _ in range(3):
        case = fam["case"](rng)
        args = call_args(case)
        expected = case[-1]
        lines.append(f"got = f({args})")
        lines.append(
            f"assert isinstance(got, list) and len(got) == len({expected!r}), "
            f"(got, {expected!r})"
        )
        lines.append(
            f"assert all(abs(a - b) < {fam['tol']} for a, b in zip(got, {expected!r})), "
            f"(got, {expected!r})"
        )
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def build(seeds=SEEDS, per_family=PER_FAMILY) -> list[dict]:
    tasks = []
    for seed in seeds:
        for name in FAMILIES:
            if name in USED_FAMILIES:
                raise ValueError(f"familia OOD-C solapada con el curriculo: {name}")
            for i in range(per_family):
                example = FAMILIES[name]["case"](
                    random.Random(f"{name}-oodc-example-{seed}-{i}")
                )
                hidden_rng = random.Random(f"{name}-oodc-hidden-{seed}-{i}")
                tasks.append(
                    {
                        "id": f"{name}-c{seed}-{i}",
                        "family": name,
                        "group": "ood_c",
                        "seed_bank": seed,
                        "files": {FAMILIES[name]["file"]: FAMILIES[name]["stub"]},
                        "task": prompt_for(name, example),
                        "check": check_for(name, hidden_rng),
                    }
                )
    return tasks


def run_check(task: dict, code: str, tmp: Path) -> tuple[bool, str]:
    files = dict(task["files"])
    filename = next(iter(files))
    files[filename] = code
    for fname, content in files.items():
        (tmp / fname).write_text(content, encoding="utf-8")
    (tmp / "_check.py").write_text(task["check"], encoding="utf-8")
    proc = subprocess.run(
        [sys.executable, "_check.py"],
        cwd=tmp, capture_output=True, text=True, timeout=60,
    )
    out = proc.stdout + proc.stderr
    return (proc.returncode == 0 and "HIDDEN_OK" in proc.stdout), out[-400:]


def validate(tasks: list[dict], limit: int | None = None) -> tuple[int, int, list[str]]:
    """Devuelve (stub_ok_malos, ref_ok_malos, detalles). Debe ser (0,0)."""
    sample = tasks if limit is None else _stratified(tasks, limit)
    bad_stub: list[str] = []
    bad_ref: list[str] = []
    for task in sample:
        fam = FAMILIES[task["family"]]
        with tempfile.TemporaryDirectory(prefix="oodc_stub_") as raw:
            ok, _ = run_check(task, task["files"][fam["file"]], Path(raw))
        if ok:
            bad_stub.append(task["id"])  # el stub NO deberia pasar
        with tempfile.TemporaryDirectory(prefix="oodc_ref_") as raw:
            ok, out = run_check(task, fam["ref"], Path(raw))
        if not ok:
            bad_ref.append(f"{task['id']}: {out}")
    return len(bad_stub), len(bad_ref), bad_stub + bad_ref


def _stratified(tasks: list[dict], n: int) -> list[dict]:
    if n >= len(tasks):
        return list(tasks)
    # reparte n uniformemente entre bancos familia/semilla
    buckets: dict[str, list[dict]] = {}
    for t in tasks:
        buckets.setdefault(f"{t['family']}-{t['seed_bank']}", []).append(t)
    out: list[dict] = []
    per = max(1, n // len(buckets))
    for key in sorted(buckets):
        out.extend(buckets[key][:per])
    return out[:n]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--seeds", default=",".join(str(s) for s in SEEDS))
    ap.add_argument("--per-family", type=int, default=PER_FAMILY)
    ap.add_argument("--out", default="ood_c_tasks.json")
    ap.add_argument("--validate-all", action="store_true")
    ap.add_argument("--validate", type=int, default=0, help="validar N tareas estratificadas")
    args = ap.parse_args()

    seeds = tuple(int(s) for s in args.seeds.split(",") if s.strip())
    tasks = build(seeds=seeds, per_family=args.per_family)

    n_stub_bad = n_ref_bad = 0
    if args.validate_all or args.validate:
        limit = None if args.validate_all else args.validate
        n_stub_bad, n_ref_bad, details = validate(tasks, limit)
        scope = len(tasks) if args.validate_all else min(args.validate, len(tasks))
        print(
            f"validacion ({scope} tareas): stubs_que_pasan={n_stub_bad} "
            f"referencias_que_fallan={n_ref_bad}"
        )
        for d in details[:10]:
            print("  ", d)

    payload = {
        "schema": "lai.ai_curriculum.ood_c.v1",
        "seed_tags": list(seeds),
        "families": list(FAMILIES),
        "per_family": args.per_family,
        "tasks": tasks,
    }
    out_path = Path(args.out)
    if not out_path.is_absolute():
        out_path = HERE / out_path
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        f"ood_c tasks={len(tasks)} familias={len(FAMILIES)} semillas={seeds} -> {out_path.name}"
    )
    if n_stub_bad or n_ref_bad:
        print("VALIDACION FALLIDA: el banco tiene tareas vacuas o referencia incorrecta", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
