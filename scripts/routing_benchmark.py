#!/usr/bin/env python3
"""Benchmark real de routing entre dos modelos locales (REQ-007 / REQ-054).

Ejecuta n=30 tareas por clase (`classification`, `code_review`) contra un
servidor Ollama local (127.0.0.1:11434) con dos modelos y mide exactitud,
latencia y tokens. Sin red externa ni API keys (Regla 0).

Uso:
    python scripts/routing_benchmark.py \
        --models qwen2.5-coder:0.5b qwen2.5-coder:3b \
        --json-out routing_results.json
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
import sys
import time
import urllib.request
from pathlib import Path

CLASSIFICATION: list[tuple[str, str]] = [
    ("Mi factura tiene un cargo duplicado", "facturacion"),
    ("No puedo acceder a mi cuenta", "soporte"),
    ("Quiero contratar el plan anual", "ventas"),
    ("El pago no se reflejó", "facturacion"),
    ("La aplicación se cierra al abrir", "soporte"),
    ("Me interesa una demo del producto", "ventas"),
    ("Necesito cambiar la dirección de facturación", "facturacion"),
    ("Olvidé mi contraseña", "soporte"),
    ("¿Ofrecen descuento por volumen?", "ventas"),
    ("El recibo de marzo es incorrecto", "facturacion"),
    ("El sistema devuelve error 500", "soporte"),
    ("Quiero comprar dos licencias", "ventas"),
    ("Me cobraron dos veces", "facturacion"),
    ("No recibo el correo de verificación", "soporte"),
    ("¿Cuál es el precio del plan pro?", "ventas"),
    ("Debo actualizar mis datos fiscales", "facturacion"),
    ("La página carga muy lenta", "soporte"),
    ("Estoy listo para contratar", "ventas"),
    ("La factura incluye un servicio que no contraté", "facturacion"),
    ("El botón de guardar no responde", "soporte"),
    ("¿Puedo hablar con un asesor comercial?", "ventas"),
    ("Necesito una nota de crédito", "facturacion"),
    ("La app no sincroniza mis datos", "soporte"),
    ("Quiero aumentar mi plan a Enterprise", "ventas"),
    ("Hay un error en el total a pagar", "facturacion"),
    ("Nadie responde en el chat de ayuda", "soporte"),
    ("Quiero cotizar para mi empresa", "ventas"),
    ("El cargo aparece en moneda equivocada", "facturacion"),
    ("Mi cuenta está bloqueada", "soporte"),
    ("Agenda una llamada de ventas, por favor", "ventas"),
]

CODE_REVIEW: list[tuple[str, str]] = [
    ("Debe devolver la suma de a y b:\ndef suma(a, b):\n    return a - b", "BUG"),
    ("Debe devolver True si n es par:\ndef es_par(n):\n    return n % 2 == 1", "BUG"),
    ("Debe devolver el mayor de a y b:\ndef maximo(a, b):\n    return a if a < b else b", "BUG"),
    ("Debe devolver el doble de x:\ndef doble(x):\n    return x + 2", "BUG"),
    ("Debe devolver el primer elemento:\ndef primero(lista):\n    return lista[-1]", "BUG"),
    ("Debe devolver el cuadrado de x:\ndef cuadrado(x):\n    return x ** 3", "BUG"),
    ("Debe devolver la longitud de la cadena:\ndef largo(s):\n    return len(s) - 1", "BUG"),
    ("Debe devolver True si la lista está vacía:\ndef vacia(lista):\n    return len(lista) > 0", "BUG"),
    ("Debe devolver la suma de 1 a n:\ndef suma_n(n):\n    return n * (n - 1) // 2", "BUG"),
    ("Debe convertir grados C a F:\ndef c_a_f(c):\n    return c * 9 / 5", "BUG"),
    ("Debe devolver el menor de a y b:\ndef minimo(a, b):\n    return a if a > b else b", "BUG"),
    ("Debe devolver True si s empieza por 'a':\ndef empieza_a(s):\n    return s.endswith('a')", "BUG"),
    ("Debe devolver la lista sin duplicados:\ndef unicos(lista):\n    return list(lista)", "BUG"),
    ("Debe devolver el último elemento:\ndef ultimo(lista):\n    return lista[0]", "BUG"),
    ("Debe devolver x multiplicado por 10:\ndef por_diez(x):\n    return x + 10", "BUG"),
    ("Debe devolver la suma de a y b:\ndef suma(a, b):\n    return a + b", "OK"),
    ("Debe devolver True si n es par:\ndef es_par(n):\n    return n % 2 == 0", "OK"),
    ("Debe devolver el mayor de a y b:\ndef maximo(a, b):\n    return a if a > b else b", "OK"),
    ("Debe devolver el doble de x:\ndef doble(x):\n    return x * 2", "OK"),
    ("Debe devolver el primer elemento:\ndef primero(lista):\n    return lista[0]", "OK"),
    ("Debe devolver el cuadrado de x:\ndef cuadrado(x):\n    return x * x", "OK"),
    ("Debe devolver la longitud de la cadena:\ndef largo(s):\n    return len(s)", "OK"),
    ("Debe devolver True si la lista está vacía:\ndef vacia(lista):\n    return len(lista) == 0", "OK"),
    ("Debe devolver la suma de 1 a n:\ndef suma_n(n):\n    return n * (n + 1) // 2", "OK"),
    ("Debe convertir grados C a F:\ndef c_a_f(c):\n    return c * 9 / 5 + 32", "OK"),
    ("Debe devolver el menor de a y b:\ndef minimo(a, b):\n    return a if a < b else b", "OK"),
    ("Debe devolver True si s empieza por 'a':\ndef empieza_a(s):\n    return s.startswith('a')", "OK"),
    ("Debe devolver el último elemento:\ndef ultimo(lista):\n    return lista[-1]", "OK"),
    ("Debe devolver x multiplicado por 10:\ndef por_diez(x):\n    return x * 10", "OK"),
    ("Debe devolver la suma de a y b:\ndef suma(a, b):\n    return b + a", "OK"),
]


EXTRACTION: list[tuple[str, str]] = [
    (f"Cliente {name}, pedido {code}, {extra}", code)
    for name, code, extra in [
        ("Ana", "P-1042", "urgente"),
        ("Luis", "P-2087", "confirmado"),
        ("Marta", "P-3311", "enviado"),
        ("Pedro", "P-4405", "pendiente"),
        ("Sofía", "P-5520", "prioritario"),
        ("Diego", "P-6634", "pagado"),
        ("Laura", "P-7748", "revisado"),
        ("Carlos", "P-8852", "entregado"),
        ("Elena", "P-9961", "cancelado"),
        ("Jorge", "P-1123", "abierto"),
        ("Lucía", "P-2237", "cerrado"),
        ("Miguel", "P-3349", "facturado"),
        ("Paula", "P-4451", "en tránsito"),
        ("Sergio", "P-5563", "retenido"),
        ("Raquel", "P-6675", "aprobado"),
        ("Iván", "P-7786", "rechazado"),
        ("Nuria", "P-8897", "en preparación"),
        ("Andrés", "P-9908", "enviado hoy"),
        ("Silvia", "P-1219", "prioritario"),
        ("Óscar", "P-2321", "pendiente"),
    ]
] + [
    (f"Pedido {code} registrado para {client}", code)
    for code, client in [
        ("P-3132", "Elena Ruiz"),
        ("P-4243", "Hugo Díaz"),
        ("P-5354", "Clara Santos"),
        ("P-6465", "Rubén Mora"),
        ("P-7576", "Irene Vega"),
        ("P-8687", "Pablo León"),
        ("P-9798", "Teresa Gil"),
        ("P-1414", "Marco Soler"),
        ("P-2525", "Natalia Pardo"),
        ("P-3636", "Alberto Cano"),
    ]
]


EXTRACTION_H3: list[tuple[str, str]] = [
    (f"Cliente {name}, pedido {code}, {extra}", code)
    for name, code, extra in [
        ("Alicia", "P-4751", "urgente"),
        ("Bruno", "P-4862", "confirmado"),
        ("Carmen", "P-4973", "enviado"),
        ("Daniel", "P-5084", "pendiente"),
        ("Esther", "P-5195", "prioritario"),
        ("Felipe", "P-5206", "pagado"),
        ("Gloria", "P-5317", "revisado"),
        ("Héctor", "P-5428", "entregado"),
        ("Inés", "P-5539", "cancelado"),
        ("Javier", "P-5641", "abierto"),
        ("Karen", "P-5752", "cerrado"),
        ("Lorenzo", "P-5863", "facturado"),
        ("Mónica", "P-5974", "en tránsito"),
        ("Nicolás", "P-6085", "retenido"),
        ("Olga", "P-6196", "aprobado"),
        ("Pilar", "P-6207", "rechazado"),
        ("Quique", "P-6318", "en preparación"),
        ("Rosa", "P-6429", "enviado hoy"),
        ("Samuel", "P-6531", "prioritario"),
        ("Tania", "P-6642", "pendiente"),
    ]
] + [
    (f"Pedido {code} registrado para {client}", code)
    for code, client in [
        ("P-6753", "Ana Belén"),
        ("P-6864", "Carlos Gil"),
        ("P-6975", "Diana Ruiz"),
        ("P-7086", "Eugenio Paz"),
        ("P-7197", "Fátima Luna"),
        ("P-7208", "Gabriel Soto"),
        ("P-7319", "Helena Vera"),
        ("P-7421", "Ignacio Ríos"),
        ("P-7532", "Julia Campos"),
        ("P-7643", "Kevin Mora"),
    ]
]


EXTRACTION_H4: list[tuple[str, str]] = [
    (f"Cliente {name}, pedido P-{8001 + index}, {extra}", f"P-{8001 + index}")
    for index, (name, extra) in enumerate([
        ("Alba", "urgente"),
        ("Benito", "confirmado"),
        ("Celia", "enviado"),
        ("Diego", "pendiente"),
        ("Elisa", "prioritario"),
        ("Fermín", "pagado"),
        ("Gema", "revisado"),
        ("Hugo", "entregado"),
        ("Irene", "cancelado"),
        ("Joaquín", "abierto"),
        ("Karla", "cerrado"),
        ("Luis", "facturado"),
        ("Marta", "en tránsito"),
        ("Nerea", "retenido"),
        ("Óscar", "aprobado"),
        ("Patricia", "rechazado"),
        ("Quintín", "en preparación"),
        ("Raúl", "enviado hoy"),
        ("Sara", "prioritario"),
        ("Tomás", "pendiente"),
        ("Úrsula", "confirmado"),
        ("Víctor", "urgente"),
        ("Wendy", "pagado"),
        ("Xavier", "revisado"),
        ("Yolanda", "entregado"),
        ("Zacarías", "cancelado"),
        ("Ainhoa", "abierto"),
        ("Braulio", "cerrado"),
        ("Candela", "facturado"),
        ("Damián", "en tránsito"),
    ])
]


MULTILINGUAL_CLASSIFICATION: list[tuple[str, str]] = [
    # Español (5): 2 facturacion, 2 soporte, 1 ventas
    ("Me cobraron dos veces en la factura", "facturacion"),
    ("La aplicación no arranca después de actualizar", "soporte"),
    ("No puedo iniciar sesión en mi cuenta", "soporte"),
    ("Quiero contratar el plan anual para mi equipo", "ventas"),
    ("Necesito corregir mis datos fiscales de facturación", "facturacion"),
    # English (5): 2 facturacion, 1 soporte, 2 ventas
    ("I was charged twice on my invoice", "facturacion"),
    ("The app crashes when I open my account", "soporte"),
    ("I want to buy five licenses for my company", "ventas"),
    ("Please update the billing address on my account", "facturacion"),
    ("Can I get a quote for the enterprise plan?", "ventas"),
    # Português (5): 2 facturacion, 2 soporte, 1 ventas
    ("Fui cobrado duas vezes na fatura", "facturacion"),
    ("O aplicativo fecha sozinho ao abrir", "soporte"),
    ("Não consigo redefinir minha senha", "soporte"),
    ("Quero contratar o plano anual", "ventas"),
    ("Preciso alterar meus dados de faturamento", "facturacion"),
    # Français (5): 2 facturacion, 1 soporte, 2 ventas
    ("J'ai été débité deux fois sur ma facture", "facturacion"),
    ("L'application plante à l'ouverture", "soporte"),
    ("Je souhaite souscrire au forfait annuel", "ventas"),
    ("Merci de corriger mon adresse de facturation", "facturacion"),
    ("Pouvez-vous me faire un devis pour l'offre entreprise ?", "ventas"),
    # Deutsch (5): 2 facturacion, 1 soporte, 2 ventas
    ("Mir wurde die Rechnung doppelt berechnet", "facturacion"),
    ("Die App stürzt beim Start ab", "soporte"),
    ("Ich möchte den Jahresplan kaufen", "ventas"),
    ("Bitte aktualisieren Sie meine Rechnungsdaten", "facturacion"),
    ("Ich brauche ein Angebot für das Enterprise-Paket", "ventas"),
    # 中文 (5): 0 facturacion, 3 soporte, 2 ventas
    ("应用打开后立即崩溃", "soporte"),
    ("我无法登录我的账户", "soporte"),
    ("收不到重置密码的邮件", "soporte"),
    ("我想购买年度套餐", "ventas"),
    ("可以给我一个企业版报价吗？", "ventas"),
]

MULTILINGUAL_EXTRACTION: list[tuple[str, str]] = [
    # Español (5)
    ("Cliente Ana, pedido P-9101, urgente", "P-9101"),
    ("Envío del pedido P-9102 confirmado", "P-9102"),
    ("Pedido P-9103 registrado para Luis", "P-9103"),
    ("Factura del pedido P-9104 emitida", "P-9104"),
    ("Incidencia en el pedido P-9105 en tránsito", "P-9105"),
    # English (5)
    ("Customer Jane, order P-9106, urgent", "P-9106"),
    ("Shipment for order P-9107 confirmed", "P-9107"),
    ("Order P-9108 registered for Michael", "P-9108"),
    ("Invoice for order P-9109 issued", "P-9109"),
    ("Issue with order P-9110 in transit", "P-9110"),
    # Português (5)
    ("Cliente Maria, pedido P-9111, urgente", "P-9111"),
    ("Envio do pedido P-9112 confirmado", "P-9112"),
    ("Pedido P-9113 registrado para João", "P-9113"),
    ("Fatura do pedido P-9114 emitida", "P-9114"),
    ("Problema no pedido P-9115 em trânsito", "P-9115"),
    # Français (5)
    ("Cliente Claire, commande P-9116, urgente", "P-9116"),
    ("Expédition de la commande P-9117 confirmée", "P-9117"),
    ("Commande P-9118 enregistrée pour Paul", "P-9118"),
    ("Facture de la commande P-9119 émise", "P-9119"),
    ("Incident sur la commande P-9120 en transit", "P-9120"),
    # Deutsch (5)
    ("Kunde Anna, Bestellung P-9121, dringend", "P-9121"),
    ("Versand der Bestellung P-9122 bestätigt", "P-9122"),
    ("Bestellung P-9123 registriert für Lukas", "P-9123"),
    ("Rechnung für Bestellung P-9124 erstellt", "P-9124"),
    ("Problem mit Bestellung P-9125 unterwegs", "P-9125"),
    # 中文 (5)
    ("客户李娜，订单 P-9126，加急", "P-9126"),
    ("订单 P-9127 已确认发货", "P-9127"),
    ("订单 P-9128 已为张伟登记", "P-9128"),
    ("订单 P-9129 的发票已开具", "P-9129"),
    ("订单 P-9130 运输中出问题", "P-9130"),
]


def wilson(successes: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if n <= 0:
        return (0.0, 0.0)
    p = successes / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    margin = (z / denom) * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def normalize(text: str, cls: str) -> str:
    cleaned = text.strip().lower().strip(" .`*\"'")
    if cls.startswith("classification"):
        for label in ("facturacion", "facturación", "soporte", "ventas"):
            if label in cleaned:
                return "facturacion" if label.startswith("factur") else label
        return cleaned.split()[0] if cleaned else ""
    if cls.startswith("extraction"):
        return cleaned.split()[0].upper() if cleaned else ""
    for label in ("bug", "error", "mal", "incorrecto", "ok", "correcto", "bien"):
        if cleaned.startswith(label):
            if label in ("bug", "error", "mal", "incorrecto"):
                return "bug"
            return "ok"
    return cleaned


def build_prompt(cls: str, text: str) -> str:
    if cls.startswith("classification"):
        return (
            "Clasifica el mensaje en una sola palabra: facturacion, soporte o "
            f"ventas. Responde solo la etiqueta.\nMensaje: {text}\nEtiqueta:"
        )
    if cls.startswith("extraction"):
        return (
            "Extrae el codigo de pedido y responde solo con el codigo.\n"
            "Ejemplos:\nTexto: Cliente Ana, pedido P-1042, urgente\nCodigo: P-1042\n"
            "Texto: Envio del pedido P-2087 confirmado\nCodigo: P-2087\n"
            f"Texto: {text}\nCodigo:"
        )
    return (
        "Responde solo BUG si el codigo no cumple la especificacion o OK si la "
        f"cumple.\nEspecificacion y codigo:\n{text}\nRespuesta:"
    )


def ollama_generate_payload(model: str, prompt: str) -> dict:
    return {
        "model": model,
        "prompt": prompt,
        "stream": False,
        "think": False,
        "options": {"temperature": 0, "seed": 42, "num_predict": 24},
    }


def call_ollama(
    base_url: str, model: str, prompt: str, timeout: int
) -> tuple[str, float, dict]:
    payload = json.dumps(ollama_generate_payload(model, prompt)).encode("utf-8")
    request = urllib.request.Request(
        f"{base_url}/api/generate",
        data=payload,
        headers={"Content-Type": "application/json"},
    )
    start = time.perf_counter()
    with urllib.request.urlopen(request, timeout=timeout) as response:
        data = json.loads(response.read().decode("utf-8"))
    elapsed = time.perf_counter() - start
    usage = {
        "prompt_tokens": data.get("prompt_eval_count"),
        "completion_tokens": data.get("eval_count"),
        "total_duration_ms": round((data.get("total_duration") or 0) / 1e6, 1),
    }
    return data.get("response", ""), elapsed, usage


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", default="http://127.0.0.1:11434")
    parser.add_argument(
        "--models",
        nargs=2,
        default=["qwen2.5-coder:0.5b", "qwen2.5-coder:3b"],
        help="Modelo pequeño y modelo mayor",
    )
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument(
        "--max-latency-ratio",
        type=float,
        default=0.5,
        help="Umbral de latencia pequeño/mayor para elegir el modelo pequeño",
    )
    parser.add_argument(
        "--suite",
        choices=[
            "full",
            "classification",
            "code_review",
            "extraction",
            "extraction_h3",
            "extraction_h4",
            "classification_multilingual",
            "extraction_multilingual",
            "multilingual",
        ],
        default="full",
        help="Clase(s) a evaluar",
    )
    parser.add_argument("--json-out", help="Ruta del JSON con resultados")
    args = parser.parse_args(argv)

    task_groups = {
        "classification": CLASSIFICATION,
        "code_review": CODE_REVIEW,
        "extraction": EXTRACTION,
        "extraction_h3": EXTRACTION_H3,
        "extraction_h4": EXTRACTION_H4,
        "classification_multilingual": MULTILINGUAL_CLASSIFICATION,
        "extraction_multilingual": MULTILINGUAL_EXTRACTION,
    }
    if args.suite == "full":
        classes = ["classification", "code_review", "extraction", "extraction_h3", "extraction_h4"]
    elif args.suite == "multilingual":
        classes = ["classification_multilingual", "extraction_multilingual"]
    else:
        classes = [args.suite]
    tasks = [
        (cls, text, expected)
        for cls in classes
        for text, expected in task_groups[cls]
    ]
    results: dict[str, dict[str, dict]] = {}
    for model in args.models:
        per_class: dict[str, list[dict]] = {cls: [] for cls in classes}
        for cls, text, expected in tasks:
            prompt = build_prompt(cls, text)
            response, latency, usage = call_ollama(
                args.base_url, model, prompt, args.timeout
            )
            got = normalize(response, cls)
            expected_norm = normalize(expected, cls)
            per_class[cls].append(
                {
                    "expected": expected,
                    "got": got,
                    "correct": got == expected_norm,
                    "latency_s": round(latency, 3),
                    **usage,
                }
            )
        results[model] = {}
        for cls, rows in per_class.items():
            hits = sum(1 for row in rows if row["correct"])
            results[model][cls] = {
                "n": len(rows),
                "hits": hits,
                "accuracy": hits / len(rows),
                "wilson95": list(wilson(hits, len(rows))),
                "mean_latency_s": round(statistics.mean(r["latency_s"] for r in rows), 3),
                "mean_completion_tokens": round(
                    statistics.mean(
                        (r["completion_tokens"] or 0) for r in rows
                    ),
                    2,
                ),
                "rows": rows,
            }

    small, large = args.models
    print(
        f"Routing benchmark real: {', '.join(f'n=30 {cls}' for cls in classes)}; "
        f"modelos {small} vs {large}"
    )
    for cls in classes:
        s = results[small][cls]
        l = results[large][cls]
        print(
            f"  {cls}: {small} acc={s['accuracy']:.3f} ({s['hits']}/{s['n']}) "
            f"IC95=[{s['wilson95'][0]:.3f},{s['wilson95'][1]:.3f}] "
            f"lat={s['mean_latency_s']:.2f}s | {large} acc={l['accuracy']:.3f} "
            f"({l['hits']}/{l['n']}) IC95=[{l['wilson95'][0]:.3f},{l['wilson95'][1]:.3f}] "
            f"lat={l['mean_latency_s']:.2f}s"
        )

    # Estrategia de routing por clase pre-registrada.
    selected: dict[str, str] = {}
    for cls in classes:
        s = results[small][cls]
        l = results[large][cls]
        use_small = (s["accuracy"] >= l["accuracy"] - 0.05) and (
            s["mean_latency_s"] <= args.max_latency_ratio * l["mean_latency_s"]
        )
        selected[cls] = small if use_small else large

    def strategy_metrics(picker) -> dict:
        hits = 0
        total = 0
        latencies: list[float] = []
        for cls in classes:
            model = picker(cls)
            metrics = results[model][cls]
            hits += metrics["hits"]
            total += metrics["n"]
            latencies.extend(row["latency_s"] for row in metrics["rows"])
        return {
            "hits": hits,
            "n": total,
            "accuracy": hits / total,
            "mean_latency_s": round(statistics.mean(latencies), 3),
        }

    strategies = {
        "always_small": strategy_metrics(lambda _cls: small),
        "always_large": strategy_metrics(lambda _cls: large),
        "routed_by_class": strategy_metrics(lambda cls: selected[cls]),
        "selected": selected,
    }
    print("Estrategias:")
    for name in ("always_small", "always_large", "routed_by_class"):
        m = strategies[name]
        print(
            f"  {name}: acc={m['accuracy']:.3f} ({m['hits']}/{m['n']}) "
            f"lat={m['mean_latency_s']:.2f}s"
        )
    print(f"  seleccion por clase: {selected}")

    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(
                {"models": results, "strategies": strategies}, indent=2, ensure_ascii=False
            )
            + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
