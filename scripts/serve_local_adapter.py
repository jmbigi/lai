#!/usr/bin/env python3
"""Servidor OpenAI-compatible local para servir el adaptador LoRA de lai (Regla 39).

Sirve la base HF local + adaptador PEFT entrenado por el proyecto en
`http://127.0.0.1:<puerto>/v1/chat/completions` para que el arnés de lai
(`lai auto ... --no-native-tools`) lo use como modelo local.

Reglas aplicadas:
- Regla 0/4: sin nube, sin API keys, solo loopback (127.0.0.1).
- Regla 14: `--max-new-tokens` acotado por defecto (512).
- Regla 19/26: modelo local pequeño (base qwen2.5-coder-0.5b + LoRA r16).

Uso (venv con torch/peft instalados):
    venv/Scripts/python.exe scripts/serve_local_adapter.py --base models/... --adapter experiments/...

Endpoints:
    GET  /health                -> {"status": "ok"}
    GET  /v1/models             -> lista OpenAI de un modelo
    GET  /props                 -> {"default_generation_settings": {"n_ctx": ...}}
    POST /v1/chat/completions   -> respuesta OpenAI (JSON plano, sin SSE)
"""

from __future__ import annotations

import argparse
import json
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MODEL = None
TOKENIZER = None
LOCK = threading.Lock()
ARGS = None


def load_model(base: str, adapter: str | None):
    """Carga base HF + adaptador LoRA (merge y descarte del modulo PEFT)."""
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    print(f"[server] cargando tokenizer: {base}", flush=True)
    tokenizer = AutoTokenizer.from_pretrained(base, trust_remote_code=True)
    print(f"[server] cargando modelo base: {base}", flush=True)
    model = AutoModelForCausalLM.from_pretrained(base, torch_dtype=torch.float32)
    if adapter:
        from peft import PeftModel

        print(f"[server] aplicando adaptador: {adapter}", flush=True)
        model = PeftModel.from_pretrained(model, adapter, is_trainable=False)
        print("[server] merge_and_unload...", flush=True)
        model = model.merge_and_unload()
    model.eval()
    return model, tokenizer


def generate(model, tokenizer, messages, max_tokens: int, temperature: float) -> str:
    """Aplica el chat template, genera y devuelve solo el texto nuevo."""
    import torch

    prompt = tokenizer.apply_chat_template(
        messages, tokenize=False, add_generation_prompt=True
    )
    inputs = tokenizer(prompt, return_tensors="pt")
    do_sample = temperature is not None and temperature > 0.0
    gen_kwargs = {
        "max_new_tokens": max_tokens,
        "do_sample": do_sample,
        "pad_token_id": tokenizer.eos_token_id,
    }
    if do_sample:
        gen_kwargs["temperature"] = temperature
    with LOCK:
        with torch.no_grad():
            output = model.generate(**inputs, **gen_kwargs)
    new_tokens = output[0][inputs["input_ids"].shape[1] :]
    return tokenizer.decode(new_tokens, skip_special_tokens=True)


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def _send_json(self, code: int, payload: dict) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, fmt, *args):  # noqa: A003 - silencioso por defecto
        if ARGS and ARGS.verbose:
            sys.stderr.write("[http] " + (fmt % args) + "\n")

    def do_GET(self):  # noqa: N802
        path = self.path.split("?")[0]
        if path in ("/health", "/v1/health"):
            self._send_json(200, {"status": "ok"})
        elif path in ("/v1/models", "/models"):
            self._send_json(
                200,
                {
                    "object": "list",
                    "data": [
                        {
                            "id": ARGS.model_name,
                            "object": "model",
                            "owned_by": "lai-local",
                        }
                    ],
                },
            )
        elif path == "/props":
            self._send_json(
                200,
                {
                    "default_generation_settings": {
                        "n_ctx": ARGS.n_ctx,
                    }
                },
            )
        else:
            self._send_json(404, {"error": {"message": f"ruta no soportada: {path}"}})

    def do_POST(self):  # noqa: N802
        path = self.path.split("?")[0]
        if path not in ("/v1/chat/completions", "/chat/completions"):
            self._send_json(404, {"error": {"message": f"ruta no soportada: {path}"}})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length)
            request = json.loads(raw.decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            self._send_json(400, {"error": {"message": f"body invalido: {exc}"}})
            return

        messages = request.get("messages") or []
        if not messages:
            self._send_json(400, {"error": {"message": "messages vacio"}})
            return
        max_tokens = request.get("max_tokens") or request.get("max_completion_tokens")
        max_tokens = int(max_tokens) if max_tokens else ARGS.max_new_tokens
        max_tokens = max(1, min(max_tokens, ARGS.max_new_tokens))
        temperature = request.get("temperature")
        temperature = float(temperature) if temperature is not None else 0.0

        started = time.time()
        try:
            text = generate(MODEL, TOKENIZER, messages, max_tokens, temperature)
        except Exception as exc:  # noqa: BLE001
            self._send_json(500, {"error": {"message": f"generacion fallo: {exc}"}})
            return
        elapsed = time.time() - started
        prompt_chars = sum(len(str(m.get("content") or "")) for m in messages)
        print(
            f"[server] chars_prompt={prompt_chars} chars_out={len(text)} "
            f"max_tokens={max_tokens} t={elapsed:.1f}s",
            flush=True,
        )
        self._send_json(
            200,
            {
                "id": f"chatcmpl-{int(time.time() * 1000)}",
                "object": "chat.completion",
                "created": int(time.time()),
                "model": ARGS.model_name,
                "choices": [
                    {
                        "index": 0,
                        "message": {"role": "assistant", "content": text},
                        "finish_reason": "stop",
                    }
                ],
                "usage": {
                    "prompt_tokens": 0,
                    "completion_tokens": 0,
                    "total_tokens": 0,
                },
            },
        )


def main() -> int:
    global MODEL, TOKENIZER, ARGS
    parser = argparse.ArgumentParser(description="Servidor local OpenAI-compatible (Regla 39)")
    parser.add_argument("--base", required=True, help="Directorio HF de la base")
    parser.add_argument("--adapter", default=None, help="Directorio del adaptador LoRA")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--max-new-tokens", type=int, default=512)
    parser.add_argument("--n-ctx", type=int, default=8192)
    parser.add_argument("--model-name", default="lai-adapter-local")
    parser.add_argument("--verbose", action="store_true")
    ARGS = parser.parse_args()

    if ARGS.host not in ("127.0.0.1", "localhost"):
        print("[server] rechazado: solo loopback (Regla 4)", file=sys.stderr)
        return 2

    MODEL, TOKENIZER = load_model(ARGS.base, ARGS.adapter)
    server = ThreadingHTTPServer((ARGS.host, ARGS.port), Handler)
    print(
        f"[server] listo en http://{ARGS.host}:{ARGS.port}/v1 "
        f"(modelo={ARGS.model_name}, max_new_tokens={ARGS.max_new_tokens})",
        flush=True,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
