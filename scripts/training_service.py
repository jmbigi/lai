#!/usr/bin/env python3
"""Servicio local de especialización por entrenamiento (Regla 30).

Bucle incremental para desarrollo: acumula datos verificados, entrena un
candidato LoRA en GPU, lo evalúa contra el mejor actual en un guardián congelado
y **solo promueve si no hay regresión**. Escribe un informe por ciclo y un
heartbeat por hora. Todo local; sin cloud, sin systemd.

Uso:
    python3 scripts/training_service.py --once        # un ciclo
    python3 scripts/training_service.py --dry-run     # plan sin GPU
    python3 scripts/training_service.py --status
    python3 scripts/training_service.py --stop
    python3 scripts/training_service.py               # bucle continuo

El estado vive en experiments/especializacion/service/.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import shutil
import signal
import subprocess
import sys
import time
import traceback
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

try:
    import fcntl  # type: ignore  # noqa: E402  # Unix flock del daemon (Linux/WSL2/Docker)
except ImportError:  # Windows nativo: el lock se exige al arrancar; usar WSL2/Docker (Regla 30)
    fcntl = None  # type: ignore

import research_miner  # noqa: E402
import unblocker  # noqa: E402

SERVICE_DIR = ROOT / "experiments" / "especializacion" / "service"
STATE_FILE = SERVICE_DIR / "state.json"
LOCK_FILE = SERVICE_DIR / "service.lock"
PID_FILE = SERVICE_DIR / "service.pid"
REGISTRY = SERVICE_DIR / "registry.jsonl"
REPORTS = SERVICE_DIR / "reports"
CANDIDATES = SERVICE_DIR / "candidates"
BEST_DIR = SERVICE_DIR / "best"
DATASET = SERVICE_DIR / "dataset.jsonl"

BASE_MODEL = Path("/home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct")
BASE_GGUF = Path("/home/kubuntu/models/gguf/qwen2.5-0.5b-instruct-q4_k_m.gguf")
OLLAMA_URL = "http://127.0.0.1:11434/v1"
LAI = ROOT / "lai_rust" / "target" / "release" / "lai"
TRAIN_SCRIPT = ROOT / "experiments" / "especializacion" / "train_lora.py"

# Estrategia 2026-12-23: no entrenar una hipótesis que reduzca la capacidad
# por debajo del 50 % del adaptador promovido. El ciclo 21 (capas 16–23) usó
# 2,93 M parámetros frente a 8,8 M del mejor y degradó id 13→3 (p=0,002); el
# preflight evita repetir ese fallo. Es un suelo, no un objetivo de calidad.
MIN_TRAINABLE_RATIO = 0.5
CONVERT_SCRIPT = Path("/home/kubuntu/llama.cpp/convert_lora_to_gguf.py")
DATA_FLYWHEEL = ROOT / "scripts" / "data_flywheel.py"
RECOVERY = ROOT / "scripts" / "recovery_flywheel.py"
AGENTIC_AB = ROOT / "scripts" / "agentic_ab.py"
MERGE = ROOT / "scripts" / "merge_ab_arms.py"
GUARD_ID = SERVICE_DIR / "guard_id.json"
GUARD_STYLE = SERVICE_DIR / "guard_style.json"
GUARD_OOD = SERVICE_DIR / "guard_ood.json"
GUARD_FAMILY = SERVICE_DIR / "guard_family.json"
GUARD_FAMILY_B = SERVICE_DIR / "guard_family_b.json"

INITIAL_DATA = [
    ROOT / "experiments" / "especializacion" / "data" / "toolcall_curated_v7.jsonl",
    ROOT / "experiments" / "especializacion" / "data" / "transcripts_v4_train.jsonl",
    ROOT / "experiments" / "especializacion" / "data" / "create_transcripts_v6.jsonl",
    ROOT / "experiments" / "especializacion" / "data" / "flywheel_v10_train.jsonl",
]
RECOVERY_DATA = ROOT / "experiments" / "especializacion" / "data" / "recovery_v11.jsonl"

STOP = False
CURRENT_PROC: subprocess.Popen | None = None


def stop_requested() -> bool:
    return STOP


def now() -> str:
    return datetime.now(timezone.utc).isoformat()


def log(message: str) -> None:
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    line = f"{stamp} {message}"
    print(line, flush=True)
    SERVICE_DIR.mkdir(parents=True, exist_ok=True)
    with (SERVICE_DIR / "service.log").open("a", encoding="utf-8") as handle:
        handle.write(line + "\n")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def dedup_key(row: dict) -> str:
    return hashlib.sha256(
        (row.get("prompt", "") + "\0" + row.get("completion", "")).encode("utf-8")
    ).hexdigest()


def atomic_write_json(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def load_state() -> dict:
    if STATE_FILE.exists():
        return json.loads(STATE_FILE.read_text(encoding="utf-8"))
    return {
        "schema": "lai.training_service.v1",
        "phase": "idle",
        "cycle": 0,
        "best": None,
        "accepted": 0,
        "rejected": 0,
        "stagnant_cycles": 0,
        "mode": "train",
        "updated_at": now(),
        "last_report_hour": None,
    }


def save_state(state: dict) -> None:
    state["updated_at"] = now()
    atomic_write_json(STATE_FILE, state)


def run(cmd: list[str], timeout: int, log_path: Path, env: dict | None = None) -> int:
    base_env = os.environ.copy()
    if env:
        base_env.update(env)
    global CURRENT_PROC
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with log_path.open("w", encoding="utf-8") as handle:
        proc = subprocess.Popen(
            cmd,
            cwd=ROOT,
            env=base_env,
            stdout=handle,
            stderr=subprocess.STDOUT,
        )
        CURRENT_PROC = proc
        try:
            proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
            raise
        finally:
            CURRENT_PROC = None
    return proc.returncode


def should_use_4bit(free_mb: int | None, threshold_mb: int = 5000) -> bool:
    """Con poca GPU libre, QLoRA 4-bit evita el intento fp16 que moriría por OOM."""
    return free_mb is not None and free_mb < threshold_mb


def unload_teacher(model: str = "qwen2.5-coder:7b", url: str = "http://127.0.0.1:11434") -> None:
    """Pide a Ollama que descargue el profesor antes de entrenar."""
    import urllib.request

    payload = json.dumps({"model": model, "keep_alive": 0}).encode("utf-8")
    request = urllib.request.Request(
        url.rstrip("/") + "/api/generate", data=payload, method="POST",
        headers={"Content-Type": "application/json"},
    )
    try:
        urllib.request.urlopen(request, timeout=15).read()
    except OSError:
        pass


def gpu_free_mb() -> int | None:
    try:
        out = subprocess.run(
            ["nvidia-smi", "--query-gpu=memory.free", "--format=csv,noheader,nounits"],
            capture_output=True,
            text=True,
            timeout=10,
        )
        values = [int(line.strip()) for line in out.stdout.splitlines() if line.strip().isdigit()]
        return max(values) if values else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def active_pipelines() -> list[str]:
    """Procesos de entrenamiento/evaluación ajenos a este servicio."""
    me = os.getpid()
    names = ("train_lora.py", "recovery_flywheel.py", "data_flywheel.py", "agentic_ab.py")
    found: list[str] = []
    for pid in os.listdir("/proc"):
        if not pid.isdigit() or int(pid) == me:
            continue
        try:
            raw = Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ").decode(
                "utf-8", "replace"
            )
        except OSError:
            continue
        if "training_service.py" in raw:
            continue
        if any(name in raw for name in names):
            found.append(raw[:120])
    return found


def wait_for_resources(state: dict, gpu_min_mb: int) -> bool:
    """Espera hasta que haya GPU suficiente o se solicite parar.

    No abandona tras 10 minutos: un servicio persistente debe seguir esperando
    (un profesor 7B retenido por Ollama puede tardar en descargarse). Se
    re-comprueba cada 10 s y se registra un latido cada minuto.
    """
    waited = 0
    while not STOP:
        free = gpu_free_mb()
        busy = active_pipelines()
        if free is not None and free >= gpu_min_mb and not busy:
            if state.get("wait_reason") is not None:
                state["wait_reason"] = None
                save_state(state)
                log(f"recursos disponibles: gpu_libre={free} MB")
            return True
        state["phase"] = "waiting_resources"
        state["wait_reason"] = {
            "gpu_free_mb": free,
            "needed_mb": gpu_min_mb,
            "busy": busy[:3],
        }
        save_state(state)
        if waited % 60 == 0:
            log(
                f"esperando recursos: gpu_libre={free} MB "
                f"(necesita {gpu_min_mb}), ocupados={busy[:2]}"
            )
        time.sleep(10)
        waited += 10
    return False


def _read_jsonl_rows(path: Path) -> list[dict]:
    if not path.exists():
        return []
    return [
        json.loads(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def ensure_dataset() -> int:
    rows: list[dict] = []
    seen: set[str] = set()
    if DATASET.exists():
        rows = _read_jsonl_rows(DATASET)
        seen = {dedup_key(row) for row in rows}
    else:
        for path in INITIAL_DATA:
            if not path.exists():
                raise SystemExit(f"falta el dataset inicial: {path}")
            for row in _read_jsonl_rows(path):
                key = dedup_key(row)
                if key not in seen:
                    seen.add(key)
                    rows.append(row)

    added_recovery = 0
    if RECOVERY_DATA.exists():
        for row in _read_jsonl_rows(RECOVERY_DATA):
            key = dedup_key(row)
            if key not in seen:
                seen.add(key)
                rows.append(row)
                added_recovery += 1

    if not DATASET.exists() or added_recovery:
        DATASET.parent.mkdir(parents=True, exist_ok=True)
        DATASET.write_text(
            "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
            encoding="utf-8",
        )
    return len(rows)


def append_new_rows(new_rows: list[dict]) -> tuple[int, int]:
    existing = [json.loads(line) for line in DATASET.read_text(encoding="utf-8").splitlines() if line.strip()]
    seen = {dedup_key(row) for row in existing}
    added = 0
    for row in new_rows:
        key = dedup_key(row)
        if key in seen:
            continue
        seen.add(key)
        existing.append(row)
        added += 1
    DATASET.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in existing),
        encoding="utf-8",
    )
    return added, len(existing)


def read_jsonl(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def serve_best_cpu(best_gguf: Path, port: int) -> subprocess.Popen:
    cmd = [
        "/home/kubuntu/llama.cpp/build/bin/llama-server",
        "-m", str(BASE_GGUF),
        "--lora", str(best_gguf),
        "--port", str(port),
        "--ctx-size", "8192",
        "--jinja",
        "--alias", "svc-best",
    ]
    log_path = SERVICE_DIR / "best_server.log"
    handle = log_path.open("w", encoding="utf-8")
    proc = subprocess.Popen(cmd, cwd=ROOT, stdout=handle, stderr=subprocess.STDOUT)
    for _ in range(60):
        if proc.poll() is not None:
            raise RuntimeError("el servidor del mejor modelo terminó al arrancar")
        try:
            out = subprocess.run(
                ["curl", "-s", f"http://127.0.0.1:{port}/v1/models"],
                capture_output=True, text=True, timeout=3,
            )
            if "svc-best" in out.stdout:
                return proc
        except subprocess.SubprocessError:
            pass
        time.sleep(2)
    proc.terminate()
    raise RuntimeError("timeout esperando al servidor del mejor modelo")


def stop_process(proc: subprocess.Popen | None) -> None:
    if proc is None or proc.poll() is not None:
        return
    proc.terminate()
    try:
        proc.wait(timeout=20)
    except subprocess.TimeoutExpired:
        proc.kill()


def make_ollama_model(name: str, adapter: Path | None) -> None:
    lines = [f"FROM {BASE_GGUF}", "PARAMETER num_ctx 8192"]
    if adapter is not None:
        lines.insert(1, f"ADAPTER {adapter}")
    modelfile = SERVICE_DIR / f"Modelfile-{name.replace(':', '_')}"
    modelfile.write_text("\n".join(lines) + "\n", encoding="utf-8")
    code = run(["ollama", "create", name, "-f", str(modelfile)], 300, SERVICE_DIR / "ollama_create.log")
    if code != 0:
        raise RuntimeError(f"ollama create {name} falló (rc={code})")


def evaluate_pair(best_model: str, cand_model: str, guard: Path, tag: str) -> dict:
    base_json = SERVICE_DIR / f"eval_{tag}_base.json"
    cand_json = SERVICE_DIR / f"eval_{tag}_cand.json"
    merged = SERVICE_DIR / f"eval_{tag}.json"
    common = ["--tasks", str(guard), "--preflight", "4", "--parallel-pairs", "2"]
    code = run(
        [sys.executable, str(AGENTIC_AB), *common, "--only-arm", "base",
         "--base-url-base", OLLAMA_URL, "--model-base", best_model,
         "--json-out", str(base_json), "--logs-dir", str(SERVICE_DIR / "logs")],
        1800, SERVICE_DIR / f"eval_{tag}_base.log",
    )
    if code != 0:
        raise RuntimeError(f"evaluación base {tag} falló (rc={code})")
    code = run(
        [sys.executable, str(AGENTIC_AB), *common, "--only-arm", "adapted",
         "--base-url-adapted", OLLAMA_URL, "--model-adapted", cand_model,
         "--json-out", str(cand_json), "--logs-dir", str(SERVICE_DIR / "logs")],
        1800, SERVICE_DIR / f"eval_{tag}_cand.log",
    )
    if code != 0:
        raise RuntimeError(f"evaluación candidato {tag} falló (rc={code})")
    code = run(
        [sys.executable, str(MERGE), str(base_json), str(cand_json), "--out", str(merged)],
        120, SERVICE_DIR / f"eval_{tag}_merge.log",
    )
    if code != 0:
        raise RuntimeError(f"fusión {tag} falló (rc={code})")
    summary = json.loads(merged.read_text(encoding="utf-8"))["summary"]
    problem = check_timeout_rate(summary)
    if problem:
        raise RuntimeError(f"evaluación {tag} rechazada: {problem}")
    return summary


def check_timeout_rate(summary: dict, max_rate: float = 0.2) -> str | None:
    """No se acepta una evaluación si un brazo tiene demasiados timeouts.

    Fail-closed: un resumen ausente o malformado (None, brazo null) se rechaza
    como evaluación inválida en vez de fallar con AttributeError (ciclo 30).
    """
    if not isinstance(summary, dict):
        return f"resumen ausente o no-dict ({type(summary).__name__})"
    for arm in ("base", "adapted"):
        arm_stats = summary.get(arm)
        if not isinstance(arm_stats, dict):
            return f"{arm}: resumen del brazo ausente o no-dict"
        n = arm_stats.get("n") or 0
        timeouts = arm_stats.get("timeouts") or 0
        if n and timeouts / n > max_rate:
            return f"{arm}: {timeouts}/{n} timeouts ({timeouts / n:.0%} > {max_rate:.0%})"
    return None


def decide(
    best: dict,
    cand: dict,
    p_values: dict | None = None,
    policy: str = "v1",
) -> tuple[bool, str]:
    """Acepta solo con mejora estricta y sin regresión en los guardianes.

    v1: mejora estricta y no regresión (regla histórica; ruidosa con n=32).
    v2 (desde el ciclo 3): además exige significación McNemar p<0,05 en algún
    guardián o un margen conjunto id+family >= +5. Evita promover ruido de +1/+2.
    """
    no_regression = (
        cand.get("ood", 0) >= best.get("ood", 0)
        and cand.get("family", 0) >= best.get("family", 0)
        and cand["id"] >= best["id"]
        and cand["style"] >= best["style"]
    )
    strict = (
        cand["id"] > best["id"]
        or cand["style"] > best["style"]
        or cand.get("family", 0) > best.get("family", 0)
    )
    reason = (
        f"best id={best['id']}/style={best['style']}/ood={best.get('ood')}/"
        f"family={best.get('family')} vs cand id={cand['id']}/style={cand['style']}/"
        f"ood={cand.get('ood')}/family={cand.get('family')}"
    )
    if not (no_regression and strict):
        return False, f"rechazado: {reason}"
    if policy == "v3":
        evidence = 0
        evidence_guards: list[str] = []
        for key in ("id", "style", "ood", "family", "family_b"):
            gain = cand.get(key, 0) - best.get(key, 0)
            p_value = (p_values or {}).get(key)
            if gain > 0 and ((p_value is not None and p_value < 0.05) or gain >= 6):
                evidence += 1
                evidence_guards.append(key)
        if evidence < 2:
            return False, (
                f"rechazado (v3): evidencia en {evidence} guardián(es) {evidence_guards} "
                f"(se exigen >=2 bancos distintos); {reason}"
            )
        return True, f"mejora en {evidence_guards} sin regresión (v3): {reason}"
    if policy == "v2":
        significant = any(
            value is not None and value < 0.05 for value in (p_values or {}).values()
        )
        improvement = max(
            cand["id"] - best["id"],
            cand.get("family", 0) - best.get("family", 0),
            cand.get("style", 0) - best.get("style", 0),
            cand.get("ood", 0) - best.get("ood", 0),
        )
        if not significant and improvement < 6:
            return False, (
                f"rechazado (v2): mejora no significativa y máximo +{improvement} < +6 "
                f"(con n=32, +6 es el umbral de p≈0,03 si todas las discordancias van a favor); "
                f"{reason}"
            )
    return True, f"mejora estricta sin regresión ({policy}): {reason}"


def measure_model(model: str, tag: str) -> dict:
    out = {}
    for name, guard in (
        ("id", GUARD_ID), ("style", GUARD_STYLE),
        ("ood", GUARD_OOD), ("family", GUARD_FAMILY),
        ("family_b", GUARD_FAMILY_B),
    ):
        code = run(
            [sys.executable, str(AGENTIC_AB), "--tasks", str(guard), "--only-arm", "adapted",
             "--base-url-adapted", OLLAMA_URL, "--model-adapted", model,
             "--preflight", "4", "--parallel-pairs", "2",
             "--json-out", str(SERVICE_DIR / f"measure_{tag}_{name}.json"),
             "--logs-dir", str(SERVICE_DIR / "logs")],
            1800, SERVICE_DIR / f"measure_{tag}_{name}.log",
        )
        if code != 0:
            raise RuntimeError(f"medición {tag}/{name} falló (rc={code})")
        payload = json.loads((SERVICE_DIR / f"measure_{tag}_{name}.json").read_text(encoding="utf-8"))
        out[name] = payload["summary"]["adapted"]["success"]
    return out


def knowledge_pack(service_dir: Path, topic: str, context: dict) -> dict:
    """Evidencia local + plan de minería para un fallo o bloqueo del ciclo."""
    plan = unblocker.knowledge_mining_plan(topic, context)
    lessons = research_miner.mine_lessons()
    measurements = research_miner.mine_measurements()
    return {
        "topic": topic,
        "context": context,
        "plan": plan,
        "mining": {
            "lessons_found": len(lessons),
            "last_lesson_id": lessons[-1].get("id") if lessons else None,
            "recent_measurements": measurements[-5:],
            "open_questions": [
                item["hypothesis_id"]
                for item in research_miner.open_questions(service_dir)
            ],
            "ledger": research_miner.ledger_summary(service_dir),
        },
    }


def append_calibration(entry: dict) -> None:
    """Registra guardián vs validación externa (si existe) para calibrar v2.

    El servicio no mide L1/L2 por sí mismo (esos son tests externos); si un
    experimento externo deja su resultado junto al ciclo, se enlaza aquí.
    """
    path = SERVICE_DIR / "calibration.jsonl"
    with path.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(entry, ensure_ascii=False) + "\n")


def write_report(state: dict, payload: dict) -> None:
    REPORTS.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H")
    path = REPORTS / f"{stamp}.md"
    text = payload.get("markdown", "")
    if path.exists():
        path.write_text(path.read_text(encoding="utf-8") + "\n" + text, encoding="utf-8")
    else:
        path.write_text(f"# Servicio de especialización — {stamp}:00 UTC\n\n" + text, encoding="utf-8")
    (REPORTS / "latest.md").write_text(text, encoding="utf-8")
    with REGISTRY.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(payload, ensure_ascii=False) + "\n")
    atomic_write_json(SERVICE_DIR / "kpis.json", unblocker.kpi_snapshot(SERVICE_DIR))


def promote(
    adapter_dir: Path,
    adapter_gguf: Path,
    metrics: dict,
    cycle: int,
    dataset_rows: int,
    trainable_params: int | None = None,
) -> dict:
    BEST_DIR.mkdir(parents=True, exist_ok=True)
    target = BEST_DIR / f"cycle_{cycle}"
    if target.exists():
        target = BEST_DIR / f"cycle_{cycle}_{int(time.time())}"
    target.mkdir(parents=True)
    shutil.copy2(adapter_dir / "adapter_model.safetensors", target / "adapter_model.safetensors")
    config = adapter_dir / "adapter_config.json"
    if config.exists():
        shutil.copy2(config, target / "adapter_config.json")
    shutil.copy2(adapter_gguf, target / "adapter.gguf")
    record = {
        "cycle": cycle,
        "adapter_dir": str(target),
        "adapter_gguf": str(target / "adapter.gguf"),
        "sha256_safetensors": sha256_file(target / "adapter_model.safetensors"),
        "sha256_gguf": sha256_file(target / "adapter.gguf"),
        "guard": metrics,
        "dataset_rows": dataset_rows,
        "trainable_params": trainable_params,
        "promoted_at": now(),
    }
    atomic_write_json(BEST_DIR / "current_best.json", record)
    return record


def baseline_best(state: dict) -> dict:
    best = state.get("best")
    if best and Path(best["adapter_gguf"]).exists():
        if "family" not in (best.get("guard") or {}) or "family_b" not in (
            best.get("guard") or {}
        ):
            make_ollama_model("lai-svc-best:latest", Path(best["adapter_gguf"]))
            measured = measure_model("lai-svc-best:latest", f"migrate{state.get('cycle', 0)}")
            best["guard"] = {**best.get("guard", {}), **measured}
            state["best"] = best
            save_state(state)
            log(f"baseline migrado a {len(best['guard'])} guardianes: {best['guard']}")
        return best
    # Primer arranque: parte del adaptador v10 seed42 y lo PERSISTE en el
    # servicio para sobrevivir a reinicios y a la limpieza de /tmp.
    baseline_dir = SERVICE_DIR / "baseline"
    baseline_gguf = baseline_dir / "adapter.gguf"
    baseline_st = baseline_dir / "adapter_model.safetensors"
    if not baseline_gguf.exists() or not baseline_st.exists():
        source_dir = ROOT / "experiments" / "especializacion" / "out" / "toolcall_agentic_v10"
        source_gguf = Path("/tmp/user/1000/opencode/adapter_v10/v10_seed42.gguf")
        if not source_dir.exists() or not source_gguf.exists():
            raise SystemExit(
                "no hay mejor inicial: faltan el adaptador v10 seed42 o su GGUF; "
                "colócalos o pasa un estado inicial válido"
            )
        baseline_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source_dir / "adapter_model.safetensors", baseline_st)
        shutil.copy2(source_gguf, baseline_gguf)
    make_ollama_model("lai-svc-best:latest", baseline_gguf)
    metrics = measure_model("lai-svc-best:latest", "baseline")
    best = promote(baseline_dir, baseline_gguf, metrics, 0, ensure_dataset())
    best["baseline"] = True
    state["best"] = best
    save_state(state)
    log(f"baseline medido: id={metrics['id']} style={metrics['style']}")
    return best


def collect_only_payload(
    cycle: int,
    mode: str,
    rows_before: int,
    rows_after: int,
    added: int,
    train_metrics: dict,
) -> dict:
    """Informe del ciclo sin entrenamiento (collect_only/blocked).

    `train_metrics` puede estar vacío: en este modo no se entrenó, así que los
    campos de entrenamiento quedan en `None` en vez de provocar NameError.
    """
    return {
        "cycle": cycle,
        "decision": mode,
        "dataset_rows_before": rows_before,
        "dataset_rows_after": rows_after,
        "new_rows_added": added,
        "train": {
            "samples_used": train_metrics.get("samples_used"),
            "skipped_truncated": train_metrics.get("skipped_truncated"),
            "train_loss": train_metrics.get("train_loss"),
            "train_runtime_s": train_metrics.get("train_runtime_s"),
        },
        "markdown": (
            f"- Ciclo {cycle}: modo **{mode}**; +{added} filas verificadas, "
            "entrenamiento pausado hasta revisión.\n"
        ),
    }


def capacity_knobs_of(hypothesis: dict | None) -> set[str]:
    """Knobs de capacidad de una hipótesis; vacío si no hay hipótesis."""
    if not hypothesis:
        return set()
    return {"rank", "layers_to_transform", "target_modules"} & set(
        hypothesis.get("knob", {})
    )


def capacity_ok(
    trainable_params: int | None,
    baseline_params: int | None,
    ratio: float = MIN_TRAINABLE_RATIO,
) -> bool:
    """¿La hipótesis conserva al menos `ratio` de la capacidad del mejor?

    Sin medición no se aprueba (fail-closed). Sin baseline no se puede juzgar:
    se deja pasar para no bloquear el servicio en el primer arranque.
    """
    if trainable_params is None:
        return False
    if not baseline_params or baseline_params <= 0:
        return True
    return trainable_params >= ratio * baseline_params


def baseline_trainable_params(state: dict) -> int | None:
    """Parámetros entrenables del mejor promovido (estado o metrics del ciclo)."""
    best = state.get("best") or {}
    value = best.get("trainable_params")
    if isinstance(value, int) and value > 0:
        return value
    cycle = best.get("cycle")
    if isinstance(cycle, int):
        path = CANDIDATES / f"cycle_{cycle:04d}" / "metrics.json"
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(data, dict):  # metrics.json null/corrupto
                return None
            value = data.get("trainable_params")
            return int(value) if value else None
        except (OSError, ValueError, TypeError):
            return None
    return None


def preflight_trainable_params(args: argparse.Namespace, work: Path) -> int | None:
    """Construye el LoRA de la hipótesis sin entrenar y cuenta sus parámetros."""
    out = work / "preflight"
    log_path = work / "preflight.log"
    cmd = [
        sys.executable,
        str(TRAIN_SCRIPT),
        "--model",
        str(BASE_MODEL),
        "--train",
        str(DATASET),
        "--out",
        str(out),
        "--device",
        "cpu",
        "--trainable-only",
        "--rank",
        str(args.rank),
        "--alpha",
        str(args.rank * 2),
    ]
    if getattr(args, "target_modules", ""):
        cmd += ["--target-modules", args.target_modules]
    if getattr(args, "layers_to_transform", ""):
        cmd += ["--layers-to-transform", args.layers_to_transform]
    code = run(cmd, 180, log_path)
    if code != 0:
        return None
    try:
        text = log_path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None
    for line in reversed(text.splitlines()):
        line = line.strip()
        if line.startswith("{") and "trainable_params" in line:
            try:
                return int(json.loads(line)["trainable_params"])
            except (ValueError, KeyError, TypeError):
                return None
    return None


def run_cycle(state: dict, args: argparse.Namespace) -> None:
    cycle = int(state.get("cycle", 0)) + 1
    state["cycle"] = cycle
    state["phase"] = "collect"
    save_state(state)
    default_args = copy.deepcopy(args)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    work = SERVICE_DIR / "work" / f"cycle_{cycle:04d}"
    work.mkdir(parents=True, exist_ok=True)
    if stop_requested():
        log(f"ciclo {cycle}: parada solicitada antes de recolectar")
        return
    rows_before = ensure_dataset()
    best = baseline_best(state)

    hypothesis = None
    if not getattr(args, "no_research", False):
        hypothesis = research_miner.next_hypothesis(SERVICE_DIR)
        if hypothesis is not None:
            prereg = research_miner.pre_register(SERVICE_DIR, hypothesis, cycle)
            state["research"] = {"hypothesis": hypothesis["hypothesis_id"], **prereg}
            save_state(state)
            log(f"ciclo {cycle}: hipótesis {hypothesis['hypothesis_id']} "
                f"(pre-registro {prereg['sha256'][:12]})")
            knob = hypothesis.get("knob", {})
            if "max_recovery" in knob:
                args.max_recovery = int(knob["max_recovery"])
            if "max_new" in knob:
                args.max_new = int(knob["max_new"])
            if "epochs" in knob:
                args.epochs = float(knob["epochs"])
            if "lr" in knob:
                args.lr = str(knob["lr"])
            if "rank" in knob:
                args.rank = int(knob["rank"])
            if "target_modules" in knob:
                args.target_modules = str(knob["target_modules"])
            if "layers_to_transform" in knob:
                args.layers_to_transform = str(knob["layers_to_transform"])
            if "max_seq_len" in knob:
                args.max_seq_len = int(knob["max_seq_len"])
            if knob.get("resume_best"):
                args._resume_best = True
            if "dropout" in knob:
                args.dropout = float(knob["dropout"])
        if hypothesis is None:
            log("sin hipótesis pendientes; requiere revisión humana")
        if capacity_knobs_of(hypothesis):
            baseline_params = baseline_trainable_params(state)
            measured = preflight_trainable_params(args, work)
            if not capacity_ok(measured, baseline_params):
                log(
                    f"ciclo {cycle}: hipótesis {hypothesis['hypothesis_id']} "
                    f"omitida por capacidad ({measured} < "
                    f"{MIN_TRAINABLE_RATIO:.0%} de {baseline_params})"
                )
                research_miner.record_result(
                    SERVICE_DIR,
                    {
                        "hypothesis_id": hypothesis["hypothesis_id"],
                        "cycle": cycle,
                        "variable": hypothesis["variable"],
                        "knob": hypothesis.get("knob", {}),
                        "prediction": hypothesis["prediction"],
                        "falsation": hypothesis["falsation"],
                        "source": hypothesis["source"],
                        "outcome": "omitida_capacidad",
                        "trainable_params": measured,
                        "baseline_trainable_params": baseline_params,
                        "at": now(),
                    },
                )
                state["research"] = {
                    "hypothesis": hypothesis["hypothesis_id"],
                    "skipped": "capacidad",
                    "trainable_params": measured,
                    "baseline_trainable_params": baseline_params,
                }
                save_state(state)
                hypothesis = None
                args = copy.deepcopy(default_args)
    lr = getattr(args, "lr", "5e-5")

    # 1) datos nuevos verificados
    fly_out = work / "flywheel.jsonl"
    code = run(
        [sys.executable, str(DATA_FLYWHEEL), "--bank", "--bank-limit", str(args.max_new),
         "--seed", str(20261220 + cycle), "--out", str(fly_out)],
        3600, work / "flywheel.log",
    )
    new_rows = read_jsonl(fly_out) if code == 0 and fly_out.exists() else []

    rec_out = work / "recovery.jsonl"
    server = serve_best_cpu(Path(best["adapter_gguf"]), 18083)
    try:
        code = run(
            [sys.executable, str(RECOVERY), "--n", str(args.max_recovery),
             "--seed", str(20261220 + cycle), "--student-url", "http://127.0.0.1:18083/v1",
             "--student-model", "svc-best", "--deadline-s", str(args.recovery_deadline_s),
             "--out", str(rec_out)],
            3600, work / "recovery.log",
        )
    finally:
        stop_process(server)
    if code == 0 and rec_out.exists():
        new_rows.extend(read_jsonl(rec_out))
    added, rows_after = append_new_rows(new_rows)

    if stop_requested():
        log(f"ciclo {cycle}: parada solicitada tras recolectar; no se entrena")
        state["phase"] = "idle"
        save_state(state)
        return

    if state.get("mode") in ("collect_only", "blocked"):
        log(f"ciclo {cycle}: modo {state.get('mode')}; datos +{added}, sin entrenar")
        payload = collect_only_payload(
            cycle,
            str(state.get("mode")),
            rows_before,
            rows_after,
            added,
            {},
        )
        write_report(state, payload)
        state["phase"] = "idle"
        save_state(state)
        return

    state["phase"] = "train"
    save_state(state)
    unload_teacher()
    free_now = gpu_free_mb()
    out_dir = CANDIDATES / f"cycle_{cycle:04d}"
    train_cmd = [
        sys.executable, str(TRAIN_SCRIPT), "--model", str(BASE_MODEL),
        "--train", str(DATASET), "--val",
        str(ROOT / "experiments" / "especializacion" / "data" / "flywheel_v10_val.jsonl"),
        "--out", str(out_dir), "--epochs", str(args.epochs), "--lr", "5e-5",
        "--rank", str(args.rank), "--alpha", str(args.rank * 2),
        "--max-seq-len", str(args.max_seq_len), "--dropout", str(args.dropout),
        "--grad-accum", "8", "--seed", str(cycle), "--device", "cuda", "--lr", lr,
    ]
    if getattr(args, "target_modules", ""):
        train_cmd += ["--target-modules", args.target_modules]
    if getattr(args, "layers_to_transform", ""):
        train_cmd += ["--layers-to-transform", args.layers_to_transform]
    resume_best = bool(getattr(args, "_resume_best", False))
    if resume_best:
        best_dir = Path((best or {}).get("adapter_dir", ""))
        if best_dir.exists() and (best_dir / "adapter_config.json").exists():
            train_cmd = train_cmd + ["--resume-adapter", str(best_dir)]
            log(f"ciclo {cycle}: continúa desde el adaptador del mejor (ciclo {best.get('cycle')})")
        else:
            log(f"ciclo {cycle}: sin adapter_config del mejor; se entrena desde el base")
    if should_use_4bit(free_now):
        train_cmd = train_cmd + ["--load-in-4bit"]
        log(f"ciclo {cycle}: GPU libre {free_now} MB; QLoRA 4-bit desde el inicio")
    code = run(train_cmd, 45 * 60, work / "train.log")
    train_metrics = {}
    metrics_path = out_dir / "metrics.json"
    if metrics_path.exists():
        try:
            loaded = json.loads(metrics_path.read_text(encoding="utf-8"))
            train_metrics = loaded if isinstance(loaded, dict) else {}
        except ValueError:
            train_metrics = {}
    if code != 0:
        tail = (work / "train.log").read_text(encoding="utf-8", errors="replace")[-4000:]
        diag = unblocker.diagnose(tail, {"phase": "train", "cycle": cycle})
        state["last_diagnosis"] = diag.__dict__
        log(f"entrenamiento rc={code}: diagnóstico {diag.code} -> {diag.action}")
        if diag.action == "retry_qlora":
            code = run(train_cmd + ["--load-in-4bit"], 45 * 60, work / "train_qlora.log")
        if code != 0:
            pack = knowledge_pack(
                SERVICE_DIR,
                f"entrenamiento LoRA rc={code}",
                {
                    "phase": "train",
                    "cycle": cycle,
                    "diagnosis": diag.code,
                    "action": diag.action,
                },
            )
            state["last_diagnosis"] = diag.__dict__
            state["last_knowledge_pack"] = pack
            save_state(state)
            log(
                "entrenamiento falló; plan de minería: "
                + json.dumps(pack["mining"], ensure_ascii=False)[:700]
            )
            raise RuntimeError(
                f"entrenamiento falló (rc={code}); {diag.detail}; "
                f"plan={pack['plan']['steps']}"
            )

    if metrics_path.exists():
        try:
            loaded = json.loads(metrics_path.read_text(encoding="utf-8"))
            train_metrics = loaded if isinstance(loaded, dict) else {}
        except ValueError:
            train_metrics = {}
    gguf = work / "adapter.gguf"
    code = run(
        [sys.executable, str(CONVERT_SCRIPT), str(out_dir), "--base", str(BASE_MODEL),
         "--outfile", str(gguf), "--outtype", "f16"],
        15 * 60, work / "convert.log",
    )
    if code != 0:
        raise RuntimeError(f"conversión falló (rc={code}); candidato rechazado")

    if stop_requested():
        log(f"ciclo {cycle}: parada solicitada tras entrenar; no se evalúa")
        state["phase"] = "idle"
        save_state(state)
        return
    state["phase"] = "evaluate"
    save_state(state)
    best_model = "lai-svc-best:latest"
    make_ollama_model(best_model, Path(best["adapter_gguf"]))
    cand_model = f"lai-svc-cand-{cycle}:latest"
    make_ollama_model(cand_model, gguf)
    basic = evaluate_pair(best_model, cand_model, GUARD_ID, f"cycle{cycle}_id")
    style = evaluate_pair(best_model, cand_model, GUARD_STYLE, f"cycle{cycle}_style")
    ood = evaluate_pair(best_model, cand_model, GUARD_OOD, f"cycle{cycle}_ood")
    family = evaluate_pair(best_model, cand_model, GUARD_FAMILY, f"cycle{cycle}_family")
    cand_metrics = {
        "id": basic["adapted"]["success"],
        "style": style["adapted"]["success"],
        "ood": ood["adapted"]["success"],
        "family": family["adapted"]["success"],
    }
    # Comparar contra la base medida en ESTA misma corrida, no contra métricas
    # guardadas de otra corrida (el guardián de 32 tareas tiene ruido).
    best_metrics = {
        "id": basic["base"]["success"],
        "style": style["base"]["success"],
        "ood": ood["base"]["success"],
        "family": family["base"]["success"],
    }
    family_b = evaluate_pair(best_model, cand_model, GUARD_FAMILY_B, f"cycle{cycle}_family_b")
    cand_metrics["family_b"] = family_b["adapted"]["success"]
    best_metrics["family_b"] = family_b["base"]["success"]
    p_values = {
        "id": basic.get("mcnemar_p"),
        "style": style.get("mcnemar_p"),
        "ood": ood.get("mcnemar_p"),
        "family": family.get("mcnemar_p"),
        "family_b": family_b.get("mcnemar_p"),
    }
    accepted, reason = decide(best_metrics, cand_metrics, p_values, args.accept_policy)
    promoted = None
    if accepted:
        record = promote(
            out_dir,
            gguf,
            cand_metrics,
            cycle,
            rows_after,
            train_metrics.get("trainable_params"),
        )
        promoted = record
        state["best"] = record
        state["accepted"] = int(state.get("accepted", 0)) + 1
        state["stagnant_cycles"] = 0
    else:
        state["rejected"] = int(state.get("rejected", 0)) + 1
        state["stagnant_cycles"] = int(state.get("stagnant_cycles", 0)) + 1
        if state["stagnant_cycles"] >= 12:
            state["mode"] = "collect_only"
            reason += "; 12 ciclos sin aceptar: modo recolección hasta revisión humana"

    payload = {
        "cycle": cycle,
        "dataset_rows_before": rows_before,
        "dataset_rows_after": rows_after,
        "new_rows_added": added,
        "best": best_metrics,
        "best_stored": best.get("guard"),
        "baseline_remeasured": best_metrics,
        "candidate": cand_metrics,
        "accepted": accepted,
        "reason": reason,
        "mcnemar_p_id": basic.get("mcnemar_p"),
        "mcnemar_p_style": style.get("mcnemar_p"),
        "at": now(),
        "markdown": (
            f"## Ciclo {cycle}\n\n"
            f"- Dataset: {rows_before} → {rows_after} (+{added} verificadas)\n"
            f"- Entrenamiento: usadas {train_metrics.get('samples_used')}, "
            f"omitidas por truncado {train_metrics.get('skipped_truncated')}, "
            f"loss {train_metrics.get('train_loss')}\n"
            f"- Mejor promovido (ciclo {best.get('cycle')}): {best.get('guard')}\n"
            f"- Base re-medida en esta corrida (se usa para decidir): "
            f"id={best_metrics['id']}/32, style={best_metrics['style']}/32, "
            f"ood={best_metrics.get('ood')}/32, family={best_metrics.get('family')}/32\n"
            f"- Candidato: id={cand_metrics['id']}/32, style={cand_metrics['style']}/32, "
            f"ood={cand_metrics.get('ood')}/32, family={cand_metrics.get('family')}/32\n"
            f"- Decisión: **{'ACEPTADO' if accepted else 'RECHAZADO'}** — {reason}\n"
            f"- McNemar id p={basic.get('mcnemar_p')}, style p={style.get('mcnemar_p')}\n"
        ),
    }
    append_calibration(
        {
            "cycle": cycle,
            "guard_base": best_metrics,
            "guard_cand": cand_metrics,
            "p_values": p_values,
            "accepted": accepted,
            "policy": args.accept_policy,
            "at": now(),
        }
    )
    if hypothesis is not None:
        research_miner.record_result(SERVICE_DIR, {
            "hypothesis_id": hypothesis["hypothesis_id"],
            "cycle": cycle,
            "variable": hypothesis["variable"],
            "knob": hypothesis.get("knob", {}),
            "prediction": hypothesis["prediction"],
            "falsation": hypothesis["falsation"],
            "source": hypothesis["source"],
            "best": best_metrics,
            "best_stored": best.get("guard"),
            "candidate": cand_metrics,
            "outcome": "a_favor" if accepted else "en_contra",
            "mcnemar_p_id": basic.get("mcnemar_p"),
            "mcnemar_p_style": style.get("mcnemar_p"),
            "mcnemar_p_ood": ood.get("mcnemar_p"),
            "mcnemar_p_family": family.get("mcnemar_p"),
            "candidate_gguf_sha256": sha256_file(gguf),
            "promoted": promoted,
            "at": now(),
        })
        payload["research"] = {
            "hypothesis_id": hypothesis["hypothesis_id"],
            "variable": hypothesis["variable"],
            "outcome": "a_favor" if accepted else "en_contra",
        }
        log(f"ciclo {cycle}: hipótesis {hypothesis['hypothesis_id']} "
            f"{'a favor' if accepted else 'en contra'}")

    write_report(state, payload)
    state["phase"] = "idle"
    state.pop("last_error", None)
    save_state(state)
    log(f"ciclo {cycle}: {'ACEPTADO' if accepted else 'RECHAZADO'} ({reason})")


def heartbeat(state: dict) -> None:
    hour = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H")
    if state.get("last_report_hour") == hour:
        return
    REPORTS.mkdir(parents=True, exist_ok=True)
    payload = {
        "type": "heartbeat",
        "hour": hour,
        "phase": state.get("phase"),
        "cycle": state.get("cycle"),
        "best": state.get("best", {}).get("guard") if state.get("best") else None,
        "at": now(),
        "markdown": (
            f"## Heartbeat {hour}:00 UTC\n\n"
            f"- Fase: {state.get('phase')}\n- Ciclo: {state.get('cycle')}\n"
            f"- Mejor: {state.get('best', {}).get('guard') if state.get('best') else None}\n"
        ),
    }
    write_report(state, payload)
    state["last_report_hour"] = hour
    save_state(state)


def handle_signal(signum, frame) -> None:  # noqa: ARG001
    global STOP
    STOP = True
    if CURRENT_PROC is not None and CURRENT_PROC.poll() is None:
        CURRENT_PROC.terminate()
    log(f"señal {signum}: parada solicitada")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--once", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--status", action="store_true")
    parser.add_argument("--kpis", action="store_true")
    parser.add_argument("--stop", action="store_true")
    parser.add_argument("--max-cycles", type=int, default=0)
    parser.add_argument("--cycle-minutes", type=int, default=60)
    parser.add_argument("--epochs", type=float, default=2.0)
    parser.add_argument("--max-new", type=int, default=24)
    parser.add_argument("--max-recovery", type=int, default=16)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument(
        "--target-modules",
        default="",
        help="Módulos lineales con LoRA (vacío = default del trainer)",
    )
    parser.add_argument(
        "--layers-to-transform",
        default="",
        help="Capas con LoRA: '16-23', '12,14' (vacío = todas)",
    )
    parser.add_argument("--max-seq-len", type=int, default=256)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--gpu-min-mb", type=int, default=4500)
    parser.add_argument("--recovery-deadline-s", type=int, default=1800)
    parser.add_argument(
        "--accept-policy", choices=["v1", "v2", "v3"], default="v3",
        help="v1: mejora estricta; v2: ademas p<0.05 o margen +5 (evita ruido)",
    )
    parser.add_argument("--no-research", action="store_true",
                        help="Desactiva el ciclo de investigación (solo entrenamiento")
    args = parser.parse_args(argv)

    SERVICE_DIR.mkdir(parents=True, exist_ok=True)
    state = load_state()

    if args.status:
        kpis = unblocker.kpi_snapshot(SERVICE_DIR)
        atomic_write_json(SERVICE_DIR / "kpis.json", kpis)
        print(json.dumps({**state, "kpis": kpis}, indent=2, ensure_ascii=False))
        return 0
    if args.kpis:
        print(json.dumps(unblocker.kpi_snapshot(SERVICE_DIR), indent=2, ensure_ascii=False))
        return 0
    if args.stop:
        if PID_FILE.exists():
            pid = int(PID_FILE.read_text(encoding="utf-8").strip())
            try:
                os.kill(pid, signal.SIGTERM)
                print(f"parada solicitada a pid {pid}")
            except ProcessLookupError:
                print("el proceso no existe")
        else:
            print("no hay servicio en marcha")
        return 0
    if args.dry_run:
        rows = ensure_dataset()
        print(json.dumps({
            "dataset_rows": rows,
            "best": state.get("best"),
            "guard_id": str(GUARD_ID),
            "guard_style": str(GUARD_STYLE),
            "gpu_free_mb": gpu_free_mb(),
            "busy": active_pipelines(),
        }, indent=2, ensure_ascii=False))
        return 0

    if fcntl is None:
        print(
            "el servicio de entrenamiento con bloqueo flock requiere Linux/WSL2/Docker; "
            "en Windows nativo usa WSL2 o el contenedor Docker (no se finge bloqueo entre procesos)",
            file=sys.stderr,
        )
        return 3
    lock_handle = LOCK_FILE.open("w")
    try:
        fcntl.flock(lock_handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print("ya hay un servicio de entrenamiento en marcha", file=sys.stderr)
        return 2
    PID_FILE.write_text(str(os.getpid()), encoding="utf-8")
    signal.signal(signal.SIGTERM, handle_signal)
    signal.signal(signal.SIGINT, handle_signal)
    log(f"servicio iniciado pid={os.getpid()} once={args.once}")

    cycles = 0
    try:
        while not STOP:
            heartbeat(state)
            # Un profesor 7B puede seguir cargado tras la evaluación anterior;
            # descargarlo antes de medir la GPU evita esperas de hasta 10 min.
            unload_teacher()
            if not wait_for_resources(state, args.gpu_min_mb):
                break
            try:
                run_cycle(state, args)
            except Exception as exc:  # noqa: BLE001 - el servicio no debe morir por un ciclo
                state["phase"] = "error"
                # Regla 24: el mensaje basta para el estado, pero el traceback
                # completo va al log para poder diagnosticar sin reproducir.
                tb = traceback.format_exc()
                state["last_error"] = f"{type(exc).__name__}: {exc}"
                save_state(state)
                log(f"ciclo falló: {type(exc).__name__}: {exc}")
                log(tb.rstrip())
                payload = {
                    "type": "error",
                    "cycle": state.get("cycle"),
                    "error": str(exc),
                    "at": now(),
                    "markdown": f"## Error en ciclo {state.get('cycle')}\n\n`{exc}`\n",
                }
                write_report(state, payload)
            cycles += 1
            if args.once or (args.max_cycles and cycles >= args.max_cycles):
                break
            for _ in range(args.cycle_minutes * 6):
                if STOP:
                    break
                time.sleep(10)
    finally:
        state["phase"] = "stopped"
        save_state(state)
        log("servicio detenido")
        try:
            PID_FILE.unlink()
        except FileNotFoundError:
            pass
        fcntl.flock(lock_handle, fcntl.LOCK_UN)
        lock_handle.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())