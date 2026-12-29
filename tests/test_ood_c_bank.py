"""Tests del banco OOD-C de transferencia (T6-13, Reglas 15/22/26).

El banco completo se valida con `--validate-all` (270 tareas: el stub debe
fallar y la referencia pasar). Este test fija la estructura determinista, la
disjuncion con las familias ya entrenadas/OOD y ejecuta una muestra estricta
del gate stub/referencia para que CI detecte tareas vacuas sin 540 subprocess.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
GEN = HERE.parent / "experiments" / "ai_curriculum" / "generate_ood_c.py"

spec = importlib.util.spec_from_file_location("generate_ood_c", GEN)
mod = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(mod)


def test_bank_is_3_families_x_3_seeds_x_30_270_tasks():
    tasks = mod.build()
    assert len(tasks) == 270
    assert set(mod.FAMILIES) == {"adam_step", "clip_grad_norm", "cosine_lr_schedule"}
    seeds = {t["seed_bank"] for t in tasks}
    assert seeds == {42, 84, 126}
    for family in mod.FAMILIES:
        for seed in seeds:
            assert sum(
                1 for t in tasks if t["family"] == family and t["seed_bank"] == seed
            ) == 30


def test_ids_unique_and_group_ood_c():
    tasks = mod.build()
    ids = [t["id"] for t in tasks]
    assert len(ids) == len(set(ids))
    assert all(t["group"] == "ood_c" for t in tasks)
    assert all(t["id"].startswith(t["family"] + "-c") for t in tasks)


def test_families_disjoint_from_trained_and_ood():
    # 12 del curriculo IA avanzada + OOD/OOD-B (linear/relu/sgd/mlp/softmax/layernorm)
    assert set(mod.FAMILIES).isdisjoint(mod.USED_FAMILIES)
    ood_existing = {
        "linear_forward", "relu_backward", "sgd_step", "mlp_forward",
        "softmax", "layernorm_forward",
    }
    assert set(mod.FAMILIES).isdisjoint(ood_existing)


def test_each_task_has_stub_prompt_and_hidden_check():
    for t in mod.build():
        assert t["files"], t["id"]
        filename, stub = next(iter(t["files"].items()))
        assert filename.endswith(".py")
        assert "return None" in stub
        assert "Implementa" in t["task"] and t["family"] in t["task"]
        assert "HIDDEN_OK" in t["check"]
        assert f"from {filename[:-3]} import {t['family']} as f" in t["check"]


def test_stratified_sample_stub_fails_reference_passes():
    tasks = mod.build()
    bad_stub, bad_ref, details = mod.validate(tasks, limit=9)
    assert bad_stub == 0, f"stubs que pasan: {details}"
    assert bad_ref == 0, f"referencias que fallan: {details}"
