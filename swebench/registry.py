#!/usr/bin/env python3
"""Registro histórico de capacidad SWE de modelos locales (Regla 13).

Cada corrida evaluada se inscribe una vez en `swebench/data/registry.jsonl`, con
su contexto completo (modelo, cuantización, contexto, GPU, harness, fecha,
commit) y sus tasas con intervalo. El registro es la **fuente única de verdad**
del progreso: la tabla de `DOCS/REGISTRO_SWE.md` se genera desde aquí.

Por qué existe: las cifras de SWE se perdían entre corridas y no había forma de
ver si un cambio mejoró o empeoró. Con el registro, cada run es una fila
inmutable y el progreso se calcula, no se recuerda.

Uso:
    python swebench/registry.py --register qwen3-8b-n62-ctx16384 \
        --context 16384 --ngl 99 --hardware "RTX 3070 Laptop 8GB" \
        --llama-build b12567 --profile full --max-iterations 30 \
        --sample swebench/data/sample62.txt --notes "..."

    python swebench/registry.py --table
    python swebench/registry.py --progress qwen3-8b
    python swebench/registry.py --json

Diseño:
- Inmutable por `run_id`: re-registrar exige `--force` (se conserva el anterior
  en `data/archive/registry-<timestamp>.jsonl`).
- Lo que no se conoce se guarda como `null`, nunca como 0 ni como suposición.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import estimate  # noqa: E402

DATA_DIR = HERE / "data"
REGISTRY = DATA_DIR / "registry.jsonl"
ARCHIVE = DATA_DIR / "archive"

# Campos de configuración que se registran por corrida. Todos son opcionales:
# si el operador no los aporta quedan en `null` y así se muestran.
CONFIG_FIELDS = (
    "context_window",
    "ngl",
    "hardware",
    "llama_build",
    "profile",
    "max_iterations",
    "network",
    "timeout_s",
    "quantization",
    "sample",
    # Andamiaje del agente (Sugerencia 1): versión, max_turns, tool_set, context_strategy
    "scaffolding_version",
    "scaffolding_max_turns",
    "scaffolding_tool_set",
    "scaffolding_context_strategy",
)


def load_entries() -> list[dict]:
    if not REGISTRY.exists():
        return []
    entries = []
    for line in REGISTRY.read_text(encoding="utf-8").splitlines():
        if line.strip():
            try:
                entries.append(json.loads(line))
            except json.JSONDecodeError:
                continue
    return entries


def save_entries(entries: list[dict]) -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    tmp = REGISTRY.with_suffix(".jsonl.tmp")
    with tmp.open("w", encoding="utf-8", newline="\n") as handle:
        for entry in entries:
            handle.write(json.dumps(entry, ensure_ascii=False) + "\n")
    tmp.replace(REGISTRY)


def aggregate_empty_reasons(model: str | None) -> dict[str, int] | None:
    """Cuenta los motivos de parche vacío registrados en el meta del modelo.

    Lee `swebench/data/predictions/<modelo>.meta.json`. Devuelve `None` si no
    existe o no hay motivos clasificados: no se inventa un cero.
    """
    if not model:
        return None
    meta_path = DATA_DIR / "predictions" / f"{model}.meta.json"
    if not meta_path.exists():
        return None
    try:
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return None
    counts: dict[str, int] = {}
    for row in meta.values():
        if not isinstance(row, dict):
            continue
        reason = row.get("empty_reason")
        if reason:
            counts[reason] = counts.get(reason, 0) + 1
    return counts or None


def build_entry(
    run_id: str,
    report: dict,
    config: dict,
    notes: str,
    source_report: str,
) -> dict:
    """Construye la fila del registro a partir del informe oficial."""
    est = estimate.build_estimate(run_id, report)
    run = report.get("run") or {}

    resolved_config = {field: config.get(field) for field in CONFIG_FIELDS}
    # `network` y `timeout_s` vienen del propio informe: no se piden a mano.
    resolved_config["network"] = resolved_config["network"] or run.get("network")
    resolved_config["timeout_s"] = resolved_config["timeout_s"] or run.get("timeout_s")

    return {
        "run_id": run_id,
        "registered_at": datetime.now(timezone.utc).isoformat(),
        "model": est["model"],
        "started_at": est.get("started_at"),
        "finished_at": est.get("finished_at"),
        "attempted": est["attempted"],
        "scored": est["scored"],
        "resolved": est["resolved"],
        "empty_patch": est["empty_patch"],
        "infra_errors": est["infra_errors"],
        "end_to_end_rate": est["end_to_end_rate"],
        "end_to_end_ci95": est["end_to_end_ci95"],
        "scored_rate": est["scored_rate"],
        "scored_ci95": est["scored_ci95"],
        "cluster_bootstrap_ci95": est.get("cluster_bootstrap_ci95"),
        "icc": est.get("icc"),
        "design_effect": est.get("design_effect"),
        "preliminary": est["preliminary"],
        "empty_reasons": aggregate_empty_reasons(est["model"]),
        "config": resolved_config,
        "notes": notes or "",
        "source_report": source_report,
        "schema": 1,
    }


def register(
    run_id: str,
    report_path: str | None = None,
    config: dict | None = None,
    notes: str = "",
    force: bool = False,
) -> dict:
    """Inscribe una corrida. Devuelve la entrada guardada."""
    config = config or {}
    # El `run_id` explícito manda: con `--report` el nombre del directorio es
    # solo una pista y no debe sobrescribir lo que pidió el operador.
    _, report = estimate.load_report(None if report_path else run_id, None, report_path)
    resolved_id = run_id

    entries = load_entries()
    existing = next((e for e in entries if e["run_id"] == resolved_id), None)
    if existing and not force:
        raise SystemExit(
            f"registry: la corrida '{resolved_id}' ya está registrada "
            f'({existing["registered_at"]}). Usa --force para reemplazarla.'
        )

    source = report_path or f"swebench/data/evaluation/{resolved_id}/report.json"
    entry = build_entry(resolved_id, report, config, notes, source)

    if existing:
        ARCHIVE.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        backup = ARCHIVE / f"registry-{stamp}.jsonl"
        shutil.copy2(REGISTRY, backup)
        entries = [e for e in entries if e["run_id"] != resolved_id]
        entry["replaced_at"] = datetime.now(timezone.utc).isoformat()

    entries.append(entry)
    entries.sort(key=lambda e: (e.get("started_at") or "", e["run_id"]))
    save_entries(entries)
    return entry


def _config_label(entry: dict) -> str:
    config = entry.get("config") or {}
    parts = []
    if config.get("context_window"):
        parts.append(f'ctx {config["context_window"]}')
    if config.get("ngl") is not None:
        parts.append(f'ngl {config["ngl"]}')
    if config.get("profile"):
        parts.append(str(config["profile"]))
    if config.get("quantization"):
        parts.append(str(config["quantization"]))
    return ", ".join(parts) or "—"


def _pct(value) -> str:
    if value is None:
        return "—"
    return f"{value * 100:.1f} %"


def render_table(entries: list[dict]) -> str:
    if not entries:
        return (
            "Aún no hay corridas registradas.\n"
            "Inscribe la primera con: python swebench/registry.py --register <run_id>"
        )
    lines = [
        "| Fecha | Modelo | Config | n | Resueltas | Tasa e2e | IC 95 % | Estado |",
        "|---|---|---|---:|---:|---:|---|---|",
    ]
    for entry in entries:
        ci = entry.get("end_to_end_ci95") or [None, None]
        state = "⚠ preliminar" if entry.get("preliminary") else "✔ reportable"
        lines.append(
            "| {date} | `{model}` | {config} | {n} | {resolved} | {rate} | "
            "[{low} – {high}] | {state} |".format(
                date=(entry.get("started_at") or "")[:10] or "—",
                model=entry.get("model") or "—",
                config=_config_label(entry),
                n=entry.get("attempted", 0),
                resolved=entry.get("resolved", 0),
                rate=_pct(entry.get("end_to_end_rate")),
                low=_pct(ci[0]),
                high=_pct(ci[1]),
                state=state,
            )
        )
    return "\n".join(lines)


def render_progress(entries: list[dict], model: str) -> str:
    """Evolución cronológica de un modelo, con delta frente a la anterior."""
    rows = [e for e in entries if e.get("model") == model]
    if not rows:
        known = sorted({e.get("model") for e in entries if e.get("model")})
        return f"No hay corridas registradas para '{model}'. Modelos: {', '.join(known) or '—'}"
    rows.sort(key=lambda e: (e.get("started_at") or "", e["run_id"]))
    lines = [
        f"Progreso de `{model}` ({len(rows)} corrida(s) registrada(s))",
        "",
    ]
    previous = None
    for entry in rows:
        rate = entry.get("end_to_end_rate") or 0.0
        delta = ""
        if previous is not None:
            diff = (rate - (previous.get("end_to_end_rate") or 0.0)) * 100
            delta = f"  ({diff:+.1f} pp)"
        ci = entry.get("end_to_end_ci95") or [0, 0]
        lines.append(
            f'  {(entry.get("started_at") or "")[:10]}  {entry["run_id"]:<32} '
            f'{entry.get("resolved")}/{entry.get("attempted")} = {_pct(rate)} '
            f"[{_pct(ci[0])} – {_pct(ci[1])}]{delta}  {_config_label(entry)}"
        )
        previous = entry
    lines.append("")
    lines.append(
        "Los deltas solo son interpretables si las corridas comparten muestra y "
        "harness (Regla 12). Compruébalo con `swebench/compare.py`."
    )
    return "\n".join(lines)


def render_markdown_document(entries: list[dict]) -> str:
    """Documento completo para `DOCS/REGISTRO_SWE.md`."""
    models = sorted({e.get("model") for e in entries if e.get("model")})
    out = [
        "# Registro SWE de modelos locales",
        "",
        "> Generado por `python swebench/registry.py --doc`. **No editar a mano**:",
        "> el origen es `swebench/data/registry.jsonl` (Regla 13).",
        "",
        f"Corridas registradas: **{len(entries)}**. Modelos: "
        f'**{len(models)}** ({", ".join(f"`{m}`" for m in models) or "—"}).',
        "",
        "## Tabla histórica",
        "",
        render_table(entries),
        "",
    ]
    for model in models:
        out.append(f"## Progreso — `{model}`")
        out.append("")
        out.append("```")
        out.append(render_progress(entries, model))
        out.append("```")
        out.append("")
    reasons: dict[str, int] = {}
    for entry in entries:
        for reason, count in (entry.get("empty_reasons") or {}).items():
            reasons[reason] = reasons.get(reason, 0) + count
    if reasons:
        out.append("## Motivos de parche vacío (acumulado)")
        out.append("")
        out.append("| Motivo | Casos |")
        out.append("|---|---:|")
        for reason, count in sorted(reasons.items(), key=lambda item: -item[1]):
            out.append(f"| `{reason}` | {count} |")
        out.append("")
        out.append(
            "Clasificado automáticamente de la salida del agente "
            "(`run_eval.classify_empty_reason`). Un parche vacío por fallo de "
            "herramienta es arreglable; uno por `finished_without_edit` es "
            "capacidad del modelo."
        )
        out.append("")

    out.append("## Cómo añadir una corrida")
    out.append("")
    out.append("```bash")
    out.append("python swebench/registry.py --register <run_id> \\")
    out.append("  --context 16384 --ngl 99 --hardware 'RTX 3070 Laptop 8GB' \\")
    out.append("  --llama-build b12567 --profile full --max-iterations 30 \\")
    out.append("  --sample swebench/data/sample62.txt")
    out.append("python swebench/registry.py --doc > DOCS/REGISTRO_SWE.md")
    out.append("```")
    out.append("")
    out.append("## Reglas del registro")
    out.append("")
    out.append("- Cada `run_id` aparece **una sola vez**; reemplazarlo exige `--force`")
    out.append("  y deja copia en `swebench/data/archive/`.")
    out.append("- Lo desconocido se guarda como `null`, nunca como 0.")
    out.append("- Las tasas se publican con intervalo de Wilson 95 % y, si hay varios")
    out.append("  repositorios, con el intervalo por clusters.")
    out.append("- `n < 30` se marca **preliminar** y no sirve para comparar modelos.")
    out.append("- Comparar dos filas exige la misma muestra y el mismo harness")
    out.append("  (`swebench/compare.py` lo verifica).")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--register", metavar="RUN_ID", help="Inscribir una corrida")
    parser.add_argument("--report", help="Ruta a report.json (con --register)")
    parser.add_argument("--force", action="store_true", help="Reemplazar una entrada")
    parser.add_argument("--notes", default="", help="Notas de la corrida")
    parser.add_argument("--table", action="store_true", help="Tabla histórica")
    parser.add_argument("--progress", metavar="MODEL", help="Progreso de un modelo")
    parser.add_argument("--doc", action="store_true", help="Documento markdown completo")
    parser.add_argument("--json", action="store_true", help="Volcar el registro en JSON")

    # Configuración de la corrida (opcional, se guarda tal cual).
    parser.add_argument("--context", type=int, help="Ventana de contexto (tokens)")
    parser.add_argument("--ngl", help="Capas en GPU (-ngl)")
    parser.add_argument("--hardware", help="Hardware, p. ej. 'RTX 3070 Laptop 8GB'")
    parser.add_argument("--llama-build", help="Build de llama.cpp")
    parser.add_argument("--profile", help="Perfil del agente (full|bash)")
    parser.add_argument("--max-iterations", type=int)
    parser.add_argument("--sample", help="Archivo de la muestra de instancias")
    parser.add_argument("--quantization", help="Cuantización, p. ej. Q4_K_M")
    # Andamiaje del agente (Sugerencia 1): versión y configuración del andamiaje
    parser.add_argument("--scaffolding-version", help="Versión del andamiaje del agente (ej: 'lai-auto-v1.2')")
    parser.add_argument("--scaffolding-max-turns", type=int, help="Máximo de turnos del andamiaje")
    parser.add_argument("--scaffolding-tool-set", help="Conjunto de herramientas (ej: 'full', 'bash', 'codeact')")
    parser.add_argument("--scaffolding-context-strategy", help="Estrategia de contexto (ej: 'full', 'relevant', 'summarized')")

    args = parser.parse_args(argv)

    if args.register:
        config = {
            "context_window": args.context,
            "ngl": args.ngl,
            "hardware": args.hardware,
            "llama_build": args.llama_build,
            "profile": args.profile,
            "max_iterations": args.max_iterations,
            "sample": args.sample,
            "quantization": args.quantization,
            "scaffolding_version": args.scaffolding_version,
            "scaffolding_max_turns": args.scaffolding_max_turns,
            "scaffolding_tool_set": args.scaffolding_tool_set,
            "scaffolding_context_strategy": args.scaffolding_context_strategy,
        }
        entry = register(
            args.register,
            report_path=args.report,
            config=config,
            notes=args.notes,
            force=args.force,
        )
        print(
            f"Registrada '{entry['run_id']}': "
            f'{entry["resolved"]}/{entry["attempted"]} = {_pct(entry["end_to_end_rate"])} '
            f'[{_pct(entry["end_to_end_ci95"][0])} – {_pct(entry["end_to_end_ci95"][1])}]'
            + ("  (preliminar)" if entry["preliminary"] else "")
        )
        return 0

    entries = load_entries()

    if args.json:
        print(json.dumps(entries, indent=2, ensure_ascii=False))
    elif args.progress:
        print(render_progress(entries, args.progress))
    elif args.doc:
        print(render_markdown_document(entries))
    elif args.table or not any([args.table, args.progress, args.doc, args.json]):
        print(render_table(entries))
    return 0


if __name__ == "__main__":
    sys.exit(main())
