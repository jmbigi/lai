"""F3 Regla 37: evidencia real de colecta/bloqueo de entrenamiento local.

No escribe en el servicio Regla 30 ni inventa KPIs. Comprueba el entorno real
(Windows, sin GPU/PEFT) y reutiliza `collect_only_payload` del servicio.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import platform
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / "scripts"
OUT = ROOT / "experiments" / "regla37" / "runs" / "F3_collect_only.json"
SERVICE = ROOT / "experiments" / "especializacion" / "service"

sys.path.insert(0, str(SCRIPTS))
import training_service as ts  # noqa: E402


def hashing(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def module_available(name: str) -> bool:
    return importlib.util.find_spec(name) is not None


def guard_summary() -> dict:
    manifest = SERVICE / "guard_manifest.json"
    if not manifest.is_file():
        return {"present": False}
    data = json.loads(manifest.read_text(encoding="utf-8"))
    return {
        "present": True,
        "path": str(manifest.relative_to(ROOT)).replace("\\", "/"),
        "sha256": hashing(manifest),
        "n_id": data.get("n_id"),
        "n_style": data.get("n_style"),
        "n_ood": data.get("n_ood"),
        "n_family": data.get("n_family"),
        "n_family_b": data.get("n_family_b"),
        "validated": data.get("validated"),
    }


def unblocker_plan() -> dict:
    import unblocker

    return unblocker.knowledge_mining_plan(
        "Entrenar adaptador LoRA/QLoRA local en este host",
        {
            "attempts": [
                "Verificar PEFT/datasets/bitsandbytes y GPU con evidencia reproducible",
                "Intentar ruta CPU sin PEFT o servicio Linux remoto no disponible",
                "Minería: colectar datos verificados y dejar ciclo listo para host Regla 30",
            ],
            "phase": "F3",
            "blockers": ["peft", "datasets", "bitsandbytes", "GPU/servicio Linux"],
            "goal": "ejecutar F3 en Windows sin peft ni GPU",
        },
    )


def main() -> int:
    peft = module_available("peft")
    datasets = module_available("datasets")
    bnb = module_available("bitsandbytes")
    cuda = False
    torch_version = None
    try:
        import torch  # type: ignore

        torch_version = torch.__version__
        cuda = bool(torch.cuda.is_available())
    except Exception as exc:  # pragma: no cover - evidencia de entorno
        torch_version = f"error: {type(exc).__name__}: {exc}"

    nvidia_smi = shutil.which("nvidia-smi")
    service_files = {
        "registry.jsonl": (SERVICE / "registry.jsonl").is_file(),
        "kpis.json": (SERVICE / "kpis.json").is_file(),
        "dataset.jsonl": (SERVICE / "dataset.jsonl").is_file(),
        "state.json": (SERVICE / "state.json").is_file(),
    }
    dataset_path = SERVICE / "dataset.jsonl"
    rows_before = 0
    if dataset_path.is_file():
        rows_before = sum(
            1 for line in dataset_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        )

    blockers: list[str] = []
    if not peft:
        blockers.append("peft_no_instalado")
    if not datasets:
        blockers.append("datasets_no_instalado")
    if not bnb:
        blockers.append("bitsandbytes_no_instalado")
    if not cuda:
        blockers.append("sin_gpu_cuda")
    if not nvidia_smi:
        blockers.append("sin_nvidia_smi")
    if not service_files["registry.jsonl"]:
        blockers.append("sin_registry_jsonl_en_host")
    if not service_files["kpis.json"]:
        blockers.append("sin_kpis_json_en_host")

    mode = "blocked_env" if blockers else "collect_only"
    payload = ts.collect_only_payload(
        cycle=0,
        mode=mode,
        rows_before=rows_before,
        rows_after=rows_before,
        added=0,
        train_metrics={},
    )
    evidence = {
        "schema": "regla37_f3_collect_only_v1",
        "generated_utc": datetime.now(timezone.utc).isoformat(),
        "repo_commit": subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=str(ROOT),
            capture_output=True, text=True, check=True,
        ).stdout.strip(),
        "environment": {
            "platform": platform.platform(),
            "python": sys.version.split()[0],
            "torch": torch_version,
            "cuda_available": cuda,
            "peft": peft,
            "datasets": datasets,
            "bitsandbytes": bnb,
            "nvidia_smi": nvidia_smi,
        },
        "service_files": service_files,
        "guard_summary": guard_summary(),
        "blockers": blockers,
        "collect_only_payload": payload,
        "regla12_note": (
            "sin entrenamiento ni evaluacion nueva; no hay tasa de exito que reportar"
        ),
        "regla24_limits": [
            "Esta evidencia NO satisface el proceso (a) de la Regla 37: no hay ciclo de "
            "especializacion con KPIs en este host.",
            "El servicio Regla 30 requiere host Linux con GPU, PEFT/datasets/bitsandbytes "
            "y registry/kpis; no se inventan valores.",
        ],
        "regla31_unblocker_plan": unblocker_plan(),
        "decision": mode,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(evidence, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"F3 collect_only -> {OUT}")
    print(f"decision={mode} blockers={blockers}")
    return 0 if OUT.is_file() else 1


if __name__ == "__main__":
    raise SystemExit(main())
