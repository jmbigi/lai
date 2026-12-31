#!/usr/bin/env python3
"""Entrena un adaptador LoRA real en CPU para el experimento de especialización.

Motivación (Regla 0 y Regla 17): el pipeline anterior dependía de
``llama-finetune``, que hace *full fine-tune* y no produce un adaptador LoRA
(ADR-0011). Este script usa PyTorch/transformers/PEFT locales, pesos abiertos y
un adaptador separado; no usa servicios cloud ni API keys.

El objetivo es medir, no decorar: guarda el adaptador, el historial de pérdida y
las métricas de tiempo/RAM en ``metrics.json``.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

import psutil
import torch
from datasets import Dataset
from peft import LoraConfig, PeftModel, TaskType, get_peft_model
from transformers import (
    AutoModelForCausalLM,
    AutoTokenizer,
    Trainer,
    TrainingArguments,
)

HERE = Path(__file__).resolve().parent


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def model_fingerprint(path: Path) -> tuple[str, dict[str, str]]:
    """SHA-256 combinado de todos los shards safetensors del modelo base.

    Qwen2.5-3B se distribuye en dos shards; asumir `model.safetensors` hacía
    fallar el guardado de métricas después de entrenar. El hash combinado es
    estable e independiente del orden del sistema de ficheros.
    """
    shards = sorted(path.glob("*.safetensors"))
    if not shards:
        raise SystemExit(f"no hay safetensors en {path}")
    hashes = {shard.name: sha256_file(shard) for shard in shards}
    combined = hashlib.sha256(
        "".join(f"{name}:{digest}" for name, digest in sorted(hashes.items())).encode("utf-8")
    ).hexdigest()
    return combined, hashes


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            has_messages = isinstance(row.get("messages"), list) and row["messages"]
            if not has_messages and ("prompt" not in row or "completion" not in row):
                raise ValueError(
                    f"{path}:{line_no}: falta prompt/completion o messages"
                )
            rows.append(row)
    return rows


def multiturn_labels(tokenizer, messages, max_seq_len):
    """Etiquetas multi-turno: solo los turnos `assistant` reciben gradiente.

    Motivo (2026-12-25): MenteE Code 3B aplico perdida a todos los roles y su
    HumanEval cayo de 94,0 % a 50,0 %. En trayectorias, las salidas de
    herramientas son contexto, no objetivo. Aqui se enmascaran con -100.
    """
    full_text = tokenizer.apply_chat_template(messages, tokenize=False)
    full_ids = tokenizer(full_text, add_special_tokens=False)["input_ids"]
    labels = [-100] * len(full_ids)
    spans = 0
    for index, message in enumerate(messages):
        if message.get("role") != "assistant":
            continue
        prefix = tokenizer.apply_chat_template(
            messages[:index], tokenize=False, add_generation_prompt=True
        )
        upto = tokenizer.apply_chat_template(messages[: index + 1], tokenize=False)
        prefix_ids = tokenizer(prefix, add_special_tokens=False)["input_ids"]
        upto_ids = tokenizer(upto, add_special_tokens=False)["input_ids"]
        if upto_ids[: len(prefix_ids)] != prefix_ids:
            continue
        start = min(len(prefix_ids), len(full_ids))
        end = min(len(upto_ids), len(full_ids))
        if start < end:
            labels[start:end] = full_ids[start:end]
            spans += 1
    if len(full_ids) > max_seq_len:
        full_ids = full_ids[:max_seq_len]
        labels = labels[:max_seq_len]
    if spans == 0 or all(label == -100 for label in labels):
        raise ValueError("trayectoria sin turnos assistant utilizables")
    return {
        "input_ids": full_ids,
        "labels": labels,
        "attention_mask": [1] * len(full_ids),
    }


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = []
        self.skipped_truncated = 0
        for record in records:
            try:
                self.rows.append(self._tokenize(record, tokenizer, max_seq_len))
            except ValueError as exc:
                if "completamente truncada" not in str(exc):
                    raise
                # Fila demasiado larga para la ventana: se omite y se cuenta,
                # en vez de abortar todo el entrenamiento por una sola fila.
                self.skipped_truncated += 1

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
        if isinstance(record.get("messages"), list) and record["messages"]:
            return multiturn_labels(tokenizer, record["messages"], max_seq_len)
        messages = [{"role": "user", "content": record["prompt"]}]

        prompt_text = tokenizer.apply_chat_template(
            messages, tokenize=False, add_generation_prompt=True
        )
        full_text = tokenizer.apply_chat_template(
            messages
            + [{"role": "assistant", "content": record["completion"]}],
            tokenize=False,
        )
        prompt_ids = tokenizer(prompt_text, add_special_tokens=False)["input_ids"]
        full_ids = tokenizer(full_text, add_special_tokens=False)["input_ids"]

        if full_ids[: len(prompt_ids)] != prompt_ids:
            # El template puede normalizar espacios. Si el prefijo no coincide,
            # se conserva la respuesta completa y se enmascara solo el prompt
            # reconocible; nunca se entrena sobre tokens de respuesta perdidos.
            prompt_ids = []

        if len(full_ids) > max_seq_len:
            full_ids = full_ids[:max_seq_len]
        prompt_len = min(len(prompt_ids), len(full_ids))
        labels = [-100] * prompt_len + full_ids[prompt_len:]
        if all(label == -100 for label in labels):
            raise ValueError("la respuesta quedó completamente truncada")
        return {
            "input_ids": full_ids,
            "labels": labels,
            "attention_mask": [1] * len(full_ids),
        }

    def __len__(self) -> int:
        return len(self.rows)

    def __getitem__(self, index: int) -> dict:
        return self.rows[index]


def make_collator(pad_token_id: int):
    def collate(batch: list[dict]) -> dict:
        width = max(len(row["input_ids"]) for row in batch)
        input_ids = []
        labels = []
        attention_mask = []
        for row in batch:
            pad = width - len(row["input_ids"])
            input_ids.append(row["input_ids"] + [pad_token_id] * pad)
            labels.append(row["labels"] + [-100] * pad)
            attention_mask.append(row["attention_mask"] + [0] * pad)
        return {
            "input_ids": torch.tensor(input_ids, dtype=torch.long),
            "labels": torch.tensor(labels, dtype=torch.long),
            "attention_mask": torch.tensor(attention_mask, dtype=torch.long),
        }

    return collate


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--model",
        default="models/qwen2.5-coder-0.5b-instruct",
        help="ruta local al modelo base (pesos abiertos)",
    )
    parser.add_argument(
        "--train",
        default="experiments/especializacion/data/train.jsonl",
        help="JSONL con prompt/completion",
    )
    parser.add_argument(
        "--val",
        default=None,
        help="JSONL de validación (split disjunto por familia) para early stopping",
    )
    parser.add_argument(
        "--out",
        default="experiments/especializacion/adapter-lora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument(
        "--target-modules",
        default="q_proj,k_proj,v_proj,o_proj,gate_proj,up_proj,down_proj",
        help="Módulos que reciben LoRA, separados por coma (default: todas las lineales)",
    )
    parser.add_argument(
        "--layers-to-transform",
        default="",
        help=(
            "Capas transformer que reciben LoRA: '16-23', '12,14,16' o vacío "
            "para todas. Permite la ablación de capas del servicio (Regla 30)"
        ),
    )
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument(
        "--batch-size",
        type=int,
        default=1,
        help="filas por micro-batch en CPU/GPU (por defecto 1)",
    )
    parser.add_argument(
        "--no-gradient-checkpointing",
        action="store_true",
        help="desactiva checkpointing de gradientes (más rápido, más RAM)",
    )
    parser.add_argument(
        "--eval-steps",
        type=int,
        default=0,
        help="Evaluar cada N pasos (0 = por época). Implica guardar checkpoints.",
    )
    parser.add_argument(
        "--save-steps",
        type=int,
        default=0,
        help="Guardar checkpoint cada N pasos (0 = por época).",
    )
    parser.add_argument(
        "--eval-max-samples",
        type=int,
        default=0,
        help="Usar solo los primeros N ejemplos de validación (0 = todos).",
    )
    parser.add_argument(
        "--early-stopping-patience",
        type=int,
        default=1,
        help="Paciencia de early stopping sobre eval_loss.",
    )
    parser.add_argument(
        "--eval-batch-size",
        type=int,
        default=1,
        help=(
            "Batch de evaluación; 1 evita OOM en GPUs de 8 GB al evaluar "
            "secuencias largas (el batch de train ya es 1)"
        ),
    )
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument(
        "--device",
        choices=["cpu", "cuda"],
        default="cpu",
        help="cpu (defecto histórico) o cuda si hay GPU local disponible",
    )
    parser.add_argument(
        "--resume-adapter",
        default=None,
        help="Continuar entrenando desde un adaptador LoRA existente (incremental)",
    )
    parser.add_argument(
        "--load-in-4bit",
        action="store_true",
        help="QLoRA: carga el modelo base en 4-bit NF4 (para 3B en GPUs de 8 GB)",
    )
    parser.add_argument(
        "--trainable-only",
        action="store_true",
        help=(
            "Construye el modelo+LoRA y emite trainable_params/total_params "
            "sin entrenar (preflight de capacidad del servicio)"
        ),
    )
    return parser.parse_args()


def parse_layers(spec: str) -> list[int] | None:
    """Convierte '16-23' o '12,14,16' en índices; vacío significa todas."""
    spec = spec.strip()
    if not spec:
        return None
    layers: set[int] = set()
    for raw_chunk in spec.split(","):
        chunk = raw_chunk.strip()
        if not chunk:
            raise SystemExit(
                "--layers-to-transform inválido: tramo vacío "
                f"en {spec!r} (usa '16-23' o '12,14,16')"
            )
        try:
            if "-" in chunk:
                start, end = chunk.split("-", 1)
                first, last = int(start), int(end)
                if first < 0 or last < first:
                    raise ValueError(chunk)
                layers.update(range(first, last + 1))
            else:
                value = int(chunk)
                if value < 0:
                    raise ValueError(chunk)
                layers.add(value)
        except ValueError as exc:
            raise SystemExit(
                "--layers-to-transform inválido: "
                f"{chunk!r} (usa '16-23' o '12,14,16')"
            ) from exc
    return sorted(layers) if layers else None


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")
    if args.batch_size < 1:
        raise SystemExit("--batch-size debe ser >= 1")
    if args.grad_accum < 1:
        raise SystemExit("--grad-accum debe ser >= 1")

    torch.set_num_threads(max(1, args.threads))
    torch.manual_seed(args.seed)
    os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")

    records = read_jsonl(train_path)
    tokenizer = AutoTokenizer.from_pretrained(model_path, trust_remote_code=False)
    if tokenizer.pad_token_id is None:
        tokenizer.pad_token = tokenizer.eos_token
    tokenizer.padding_side = "right"

    dataset = TokenizedDataset(records, tokenizer, args.max_seq_len)
    if len(dataset) == 0:
        raise SystemExit("dataset vacío")

    if args.load_in_4bit and args.device != "cuda":
        raise SystemExit("--load-in-4bit requiere --device cuda")
    if args.load_in_4bit:
        from transformers import BitsAndBytesConfig

        quant = BitsAndBytesConfig(
            load_in_4bit=True,
            bnb_4bit_quant_type="nf4",
            bnb_4bit_compute_dtype=torch.float16,
            bnb_4bit_use_double_quant=True,
        )
        model = AutoModelForCausalLM.from_pretrained(
            model_path,
            quantization_config=quant,
            dtype=torch.float16,
            device_map={"": 0},
            low_cpu_mem_usage=True,
            trust_remote_code=False,
        )
        from peft import prepare_model_for_kbit_training

        model = prepare_model_for_kbit_training(model)
    else:
        model = AutoModelForCausalLM.from_pretrained(
            model_path,
            dtype=torch.float32 if args.device == "cpu" else torch.float16,
            low_cpu_mem_usage=True,
            trust_remote_code=False,
        )
        if args.device == "cuda":
            if not torch.cuda.is_available():
                raise SystemExit("--device cuda pero torch.cuda.is_available() es False")
            model = model.to("cuda")
            torch.cuda.init()
    use_gradient_checkpointing = not args.no_gradient_checkpointing
    model.config.use_cache = False
    if use_gradient_checkpointing:
        model.gradient_checkpointing_enable(
            gradient_checkpointing_kwargs={"use_reentrant": False}
        )

    target_modules = [
        module.strip() for module in args.target_modules.split(",") if module.strip()
    ]
    if not target_modules:
        raise SystemExit("--target-modules no puede quedar vacío")
    layers_to_transform = parse_layers(args.layers_to_transform)
    lora_kwargs = {
        "task_type": TaskType.CAUSAL_LM,
        "r": args.rank,
        "lora_alpha": args.alpha,
        "lora_dropout": args.dropout,
        "bias": "none",
        "target_modules": target_modules,
    }
    if layers_to_transform is not None:
        lora_kwargs["layers_to_transform"] = layers_to_transform
        lora_kwargs["layers_pattern"] = "layers"
    lora = LoraConfig(**lora_kwargs)
    if args.resume_adapter:
        resume_path = Path(args.resume_adapter).resolve()
        if not resume_path.exists():
            raise SystemExit(f"adaptador a reanudar no encontrado: {resume_path}")
        model = PeftModel.from_pretrained(model, str(resume_path), is_trainable=True)
    else:
        model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()
    if args.trainable_only:
        trainable = sum(p.numel() for p in model.parameters() if p.requires_grad)
        total = sum(p.numel() for p in model.parameters())
        print(
            json.dumps(
                {"trainable_params": int(trainable), "total_params": int(total)},
                ensure_ascii=False,
            )
        )
        return 0

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=args.batch_size,
        per_device_eval_batch_size=max(1, args.eval_batch_size),
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=args.device == "cpu",
        fp16=args.device == "cuda",
        bf16=False,
        gradient_checkpointing=use_gradient_checkpointing,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    val_dataset = None
    if args.val:
        val_rows = read_jsonl(Path(args.val).resolve())
        if args.eval_max_samples > 0:
            val_rows = val_rows[: args.eval_max_samples]
        val_dataset = TokenizedDataset(val_rows, tokenizer, args.max_seq_len)
        step = args.eval_steps or args.save_steps
        if step > 0:
            training_args.eval_strategy = "steps"
            training_args.eval_steps = step
            training_args.save_strategy = "steps"
            training_args.save_steps = step
        else:
            training_args.eval_strategy = "epoch"
            training_args.save_strategy = "epoch"
        training_args.save_total_limit = 3
        training_args.load_best_model_at_end = True
        training_args.metric_for_best_model = "eval_loss"
        training_args.greater_is_better = False
        from transformers import EarlyStoppingCallback

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        eval_dataset=val_dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
        callbacks=(
            [EarlyStoppingCallback(early_stopping_patience=max(1, args.early_stopping_patience))]
            if args.val
            else None
        ),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.lora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "model": str(model_path),
        "model_safetensors_sha256": model_fingerprint(model_path)[0],
        "model_safetensors_files": model_fingerprint(model_path)[1],
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "samples_used": len(dataset),
        "skipped_truncated": dataset.skipped_truncated,
        "config": {
            "resume_adapter": args.resume_adapter,
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "target_modules": target_modules,
            "layers_to_transform": layers_to_transform,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "per_device_train_batch_size": args.batch_size,
            "gradient_accumulation_steps": args.grad_accum,
            "eval_batch_size": max(1, args.eval_batch_size),
            "eval_steps": args.eval_steps,
            "save_steps": args.save_steps,
            "eval_max_samples": args.eval_max_samples,
            "effective_batch_size": args.batch_size * args.grad_accum,
            "gradient_checkpointing": use_gradient_checkpointing,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
        },
        "trainable_params": int(
            sum(p.numel() for p in model.parameters() if p.requires_grad)
        ),
        "total_params": int(sum(p.numel() for p in model.parameters())),
        "train_runtime_s": round(runtime, 3),
        "train_loss": float(result.training_loss),
        "log_history": trainer.state.log_history,
        "peak_rss_mb": round(
            getattr(mem, "peak_wset", mem.rss) / (1024 * 1024), 1
        ),
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
