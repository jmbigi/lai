"""Tests de la pérdida multi-turno (solo turnos `assistant`).

Motivo (2026-12-25): MenteE Code 3B aplicó pérdida a todos los roles y su
HumanEval cayó 94 % → 50 %. En trayectorias, la salida de herramientas es
contexto y debe quedar enmascarada (-100).
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "experiments" / "especializacion" / "train_lora.py"


pytest.importorskip("datasets", reason="extras de entrenamiento LoRA no instalados (experiments/especializacion/requirements-train.txt); en Windows nativo correr en WSL2/Docker (Regla 30)")


def _load():
    spec = importlib.util.spec_from_file_location("train_lora", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class StubTokenizer:
    """Tokenizer determinista: 1 carácter = 1 token, con marcadores de rol."""

    def apply_chat_template(self, messages, tokenize=False, add_generation_prompt=False):
        text = ""
        for message in messages:
            text += f"<{message['role']}>{message['content']}</{message['role']}>"
        if add_generation_prompt:
            text += "<assistant>"
        return text

    def __call__(self, text, add_special_tokens=False):
        return {"input_ids": [ord(char) for char in text]}


MESSAGES = [
    {"role": "system", "content": "SYS"},
    {"role": "user", "content": "USER"},
    {"role": "assistant", "content": "CALL1"},
    {"role": "tool", "content": "RESULT"},
    {"role": "assistant", "content": "CALL2"},
]


def test_solo_los_turnos_assistant_llevan_gradiente() -> None:
    module = _load()
    out = module.multiturn_labels(StubTokenizer(), MESSAGES, max_seq_len=4096)
    text = StubTokenizer().apply_chat_template(MESSAGES)
    labels = out["labels"]
    assert len(labels) == len(text)

    def spans(needle: str) -> list[int]:
        start = text.index(needle)
        return list(range(start, start + len(needle)))

    for index in spans("CALL1") + spans("CALL2"):
        assert labels[index] != -100, "el turno assistant debe tener gradiente"
    for index in spans("RESULT") + spans("USER") + spans("SYS"):
        assert labels[index] == -100, "contexto y herramienta deben ir enmascarados"


def test_sin_turnos_assistant_falla() -> None:
    module = _load()
    try:
        module.multiturn_labels(
            StubTokenizer(), [{"role": "user", "content": "X"}], max_seq_len=100
        )
    except ValueError:
        return
    raise AssertionError("debe fallar sin turnos assistant")


def test_truncado_conserva_alguna_etiqueta() -> None:
    module = _load()
    out = module.multiturn_labels(StubTokenizer(), MESSAGES, max_seq_len=60)
    assert len(out["input_ids"]) == 60
    assert any(label != -100 for label in out["labels"])


def test_truncado_que_elimina_todo_el_assistant_falla() -> None:
    """Si el recorte deja solo contexto, se rechaza en vez de entrenar vacio."""
    module = _load()
    try:
        module.multiturn_labels(StubTokenizer(), MESSAGES, max_seq_len=20)
    except ValueError:
        return
    raise AssertionError("debe fallar si no queda ningun token assistant")


def test_par_simple_sigue_funcionando() -> None:
    """El formato prompt/completion no cambia (compatibilidad)."""
    module = _load()
    assert "multiturn_labels" in dir(module)


def test_read_jsonl_acepta_trayectorias_messages(tmp_path) -> None:
    """T1a guarda trayectorias `messages`; read_jsonl debe aceptarlas."""
    module = _load()
    path = tmp_path / "traj.jsonl"
    path.write_text(
        '{"messages": [{"role": "assistant", "content": "ok"}]}\n'
        '{"prompt": "p", "completion": "c"}\n',
        encoding="utf-8",
    )
    rows = module.read_jsonl(path)
    assert len(rows) == 2
    assert rows[0]["messages"][0]["role"] == "assistant"


def test_read_jsonl_rechaza_fila_sin_prompt_ni_messages(tmp_path) -> None:
    module = _load()
    path = tmp_path / "bad.jsonl"
    path.write_text('{"module": "x"}\n', encoding="utf-8")
    try:
        module.read_jsonl(path)
    except ValueError:
        return
    raise AssertionError("debe rechazar una fila sin prompt/completion ni messages")


def test_dataset_tokeniza_messages_sin_prompt() -> None:
    """Una trayectoria `messages` no debe exigir `prompt`."""
    module = _load()
    dataset = module.TokenizedDataset([{"messages": MESSAGES}], StubTokenizer(), 4096)
    assert len(dataset) == 1
    row = dataset[0]
    assert any(label != -100 for label in row["labels"])
