#!/usr/bin/env python3
"""Proxy local OpenAI-compatible -> OpenRouter (solo experimento externo).

El contenedor SWE-bench (--network host) llama a 127.0.0.1:PORT/v1 y este
proceso reenvía a OpenRouter inyectando la clave. Así el ancla de referencia
usa EXACTAMENTE el mismo `agentless_repair.py` que los modelos locales, sin
tocar el producto (Regla 0) ni el código de `lai`.

Uso:
    OPENROUTER_API_KEY=... python3 openrouter_proxy.py --model <id> --port 8799

Solo escucha en 127.0.0.1. Registra en stderr modelo, latencia y uso.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

UPSTREAM = "https://openrouter.ai/api/v1/chat/completions"
CONFIG: dict[str, str] = {"model": "", "upstream": UPSTREAM, "auth_env": "OPENROUTER_API_KEY"}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt: str, *args: object) -> None:  # silencio ruidoso
        return

    def _send(self, code: int, payload: dict) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:  # noqa: N802
        if self.path.rstrip("/").endswith("/models"):
            self._send(
                200,
                {
                    "object": "list",
                    "data": [
                        {"id": CONFIG["model"], "object": "model", "owned_by": "openrouter"}
                    ],
                },
            )
            return
        self._send(404, {"error": "not found"})

    def do_POST(self) -> None:  # noqa: N802
        if not self.path.rstrip("/").endswith("/chat/completions"):
            self._send(404, {"error": "not found"})
            return
        key = os.environ.get(CONFIG["auth_env"])
        if not key:
            self._send(500, {"error": f"{CONFIG['auth_env']} ausente"})
            return
        length = int(self.headers.get("Content-Length") or 0)
        try:
            payload = json.loads(self.rfile.read(length) or b"{}")
        except json.JSONDecodeError:
            self._send(400, {"error": "json inválido"})
            return
        payload["model"] = CONFIG["model"]
        payload.setdefault("temperature", 0.0)
        headers = {
            "Authorization": "Bearer " + key,
            "Content-Type": "application/json",
        }
        if "openrouter" in CONFIG["upstream"]:
            headers["HTTP-Referer"] = "http://127.0.0.1"
            headers["X-Title"] = "lai-anchor-calibration"
        request = urllib.request.Request(
            CONFIG["upstream"],
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        started = time.monotonic()
        try:
            with urllib.request.urlopen(request, timeout=300) as response:
                data = json.loads(response.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")[:600]
            print(f"[proxy] HTTP {exc.code}: {detail}", file=sys.stderr, flush=True)
            self._send(exc.code if 400 <= exc.code < 600 else 502, {"error": detail})
            return
        except Exception as exc:  # noqa: BLE001
            print(f"[proxy] error: {exc}", file=sys.stderr, flush=True)
            self._send(502, {"error": str(exc)})
            return
        usage = data.get("usage") or {}
        elapsed = time.monotonic() - started
        print(
            f"[proxy] {CONFIG['model']} {elapsed:.1f}s "
            f"in={usage.get('prompt_tokens')} out={usage.get('completion_tokens')}",
            file=sys.stderr,
            flush=True,
        )
        self._send(200, data)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True)
    parser.add_argument("--port", type=int, default=8799)
    parser.add_argument("--upstream", default=UPSTREAM)
    parser.add_argument("--auth-env", default="OPENROUTER_API_KEY")
    args = parser.parse_args()
    if not os.environ.get(args.auth_env):
        raise SystemExit(f"Falta {args.auth_env}")
    CONFIG["model"] = args.model
    CONFIG["upstream"] = args.upstream
    CONFIG["auth_env"] = args.auth_env
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"[proxy] {args.model} en http://127.0.0.1:{args.port}/v1", file=sys.stderr, flush=True)
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
