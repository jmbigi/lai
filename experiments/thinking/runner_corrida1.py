#!/usr/bin/env python3
"""Experimento pre-registrado: thinking ON vs OFF en tareas de código (n=6)."""
import json, os, re, subprocess, sys, tempfile, time, shutil

LAI = "/home/kubuntu/.local/bin/lai"
MODEL = "qwen3:8b"
RESULTS = "/tmp/user/1000/think_results.jsonl"

TASKS = [
    ("suma", "Crea el archivo prog.py con una funcion suma(a, b) que devuelva a+b y un bloque __main__ que imprima suma(2, 3).", "5"),
    ("es_par", "Crea el archivo prog.py con una funcion es_par(n) que devuelva True si n es par y False si no, y un __main__ que imprima es_par(4) y es_par(7).", "True False"),
    ("invertir", "Crea el archivo prog.py con una funcion invertir(s) que devuelva la cadena invertida, y un __main__ que imprima invertir('abc').", "cba"),
    ("factorial", "Crea el archivo prog.py con una funcion factorial(n) que devuelva n! de forma iterativa, y un __main__ que imprima factorial(5).", "120"),
    ("vocales", "Crea el archivo prog.py con una funcion contar_vocales(s) que cuente las vocales aeiou en minusculas, y un __main__ que imprima contar_vocales('murcielago').", "5"),
    ("maximo", "Crea el archivo prog.py con una funcion maximo(lista) que devuelva el mayor elemento sin usar max(), y un __main__ que imprima maximo([3, 9, 2]).", "9"),
]

def check(dirpath, expected):
    f = os.path.join(dirpath, "prog.py")
    if not os.path.isfile(f):
        return False, "no_file", ""
    try:
        r = subprocess.run([sys.executable, "prog.py"], cwd=dirpath,
                           capture_output=True, text=True, timeout=15)
    except subprocess.TimeoutExpired:
        return False, "run_timeout", ""
    lines = [l.strip() for l in r.stdout.splitlines() if l.strip()]
    ok = r.returncode == 0 and expected in lines
    return ok, f"rc={r.returncode}", r.stdout[:200]

def run_arm(task, expected, arm):
    env = os.environ.copy()
    env.pop("LAI_REASONING_EFFORT", None)
    if arm == "off":
        env["LAI_AUTO_THINK"] = "0"
    else:
        env.pop("LAI_AUTO_THINK", None)
    d = tempfile.mkdtemp(prefix=f"think_{arm}_", dir="/tmp/user/1000")
    subprocess.run(["git", "init", "-q"], cwd=d, capture_output=True)
    t0 = time.time()
    try:
        r = subprocess.run(
            [LAI, "--model", MODEL, "auto", task,
             "--max-iterations", "6", "--max-seconds", "90"],
            cwd=d, env=env, capture_output=True, text=True, timeout=150)
        out = r.stdout + r.stderr
        rc = r.returncode
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or "") + (e.stderr or "") if isinstance(e.stdout, str) else ""
        rc = -9
    dur = time.time() - t0
    ok, detail, sample = check(d, expected)
    m = re.search(r"prompt (\d+) tokens, completion (\d+) tokens", out)
    pt, ct = (int(m.group(1)), int(m.group(2))) if m else (None, None)
    rec = {"task": task, "expected": expected, "arm": arm, "solved": ok,
           "auto_rc": rc, "check": detail, "seconds": round(dur, 1),
           "prompt_tokens": pt, "completion_tokens": ct,
           "out_tail": sample, "dir": d}
    shutil.rmtree(d, ignore_errors=True)
    return rec

def main():
    open(RESULTS, "w").close()
    recs = []
    for i, (name, task, expected) in enumerate(TASKS, 1):
        for arm in ("on", "off"):
            print(f"[{i}/6] {name} arm={arm} ...", flush=True)
            rec = run_arm(task, expected, arm)
            print(f"    solved={rec['solved']} rc={rec['auto_rc']} {rec['seconds']}s tokens={rec['prompt_tokens']}/{rec['completion_tokens']}", flush=True)
            recs.append(rec)
            with open(RESULTS, "a") as fh:
                fh.write(json.dumps(rec) + "\n")
    # resumen
    print("\n=== RESUMEN ===")
    for arm in ("on", "off"):
        rs = [r for r in recs if r["arm"] == arm]
        s = sum(r["solved"] for r in rs)
        secs = sorted(r["seconds"] for r in rs)
        cts = [r["completion_tokens"] for r in rs if r["completion_tokens"] is not None]
        med = secs[len(secs)//2]
        print(f"{arm}: {s}/{len(rs)} resueltas | mediana {med:.1f}s | completion_tokens={cts}")

if __name__ == "__main__":
    main()