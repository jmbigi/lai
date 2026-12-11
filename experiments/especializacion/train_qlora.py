#!/usr/bin/env python3
"""Entrena un adaptador LoRA con cuantización 4-bit (QLoRA) para 4-8 GB VRAM/RAM.

Protocolo QLoRA 4-bit (REQ-053):
- Cuantización 4-bit NF4 (bitsandbytes)
- r=16, alpha=32 (LoRA)
- Batch efectivo ≥8 via gradient accumulation
- 4-bit NF4 quantization (bitsandbytes)
- Gradient checkpointing activado
- Target: 4-8 GB VRAM/RAM
- CPU/GPU compatible

Referencias:
- Dettmers et al. (2023) QLoRA: arXiv:2305.14314
- Dettmers et al. (2024) BitDistiller: ACL 2024
- Minitron (NVIDIA, NeurIPS 2024)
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
from peft import LoraConfig, TaskType, get_peft_model
from transformers import (
    AutoModelForCausalLM,
    AutoTokenizer,
    Trainer,
    TrainingArguments,
    BitsAndBytesConfig,
)

HERE = Path(__file__).resolve().parent


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")

    # Device selection
    if args.device == "auto":
        device = "cuda" if torch.cuda.is_available() else "cpu"
    else:
        device = args.device
    
    use_cuda = device == "cuda" and torch.cuda.is_available()
    
    if use_cuda:
        print(f"Using CUDA: {torch.cuda.get_device_name(0)}")
        print(f"VRAM: {torch.cuda.get_device_properties(0).total_memory / 1024**3:.1f} GB")
    else:
        print("Using CPU")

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

    # BitsAndBytes 4-bit config
    bnb_config = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type=args.quant_type,
        bnb_4bit_use_double_quant=args.double_quant,
        bnb_4bit_compute_dtype=torch.bfloat16 if use_cuda else torch.float32,
    )

    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        quantization_config=bnb_config,
        device_map="auto" if use_cuda else "cpu",
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    model.config.use_cache = False
    model.gradient_checkpointing_enable(
        gradient_checkpointing_kwargs={"use_reentrant": False}
    )

    lora = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        bias="none",
        target_modules=[
            "q_proj",
            "k_proj",
            "v_proj",
            "o_proj",
            "gate_proj",
            "up_proj",
            "down_proj",
        ],
    )
    model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=1,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=not use_cuda,
        fp16=False,
        bf16=use_cuda,
        gradient_checkpointing=True,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.qlora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "cuda_available": use_cuda,
        "model": str(model_path),
        "model_safetensors_sha256": sha256_file(model_path / "model.safetensors") if (model_path / "model.safetensors").exists() else "N/A",
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "config": {
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "gradient_accumulation_steps": args.grad_accum,
            "effective_batch_size": args.grad_accum,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
            "quantization": "4bit",
            "quant_type": args.quant_type,
            "double_quant": args.double_quant,
            "device": "cuda" if use_cuda else "cpu",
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
        "vram_gb": round(torch.cuda.max_memory_allocated() / 1024**3, 2) if use_cuda else 0,
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu", "auto"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")

    # Device selection
    if args.device == "auto":
        device = "cuda" if torch.cuda.is_available() else "cpu"
    else:
        device = args.device
    
    use_cuda = device == "cuda" and torch.cuda.is_available()
    
    if use_cuda:
        print(f"Using CUDA: {torch.cuda.get_device_name(0)}")
        print(f"VRAM: {torch.cuda.get_device_properties(0).total_memory / 1024**3:.1f} GB")
    else:
        print("Using CPU")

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

    # BitsAndBytes 4-bit config
    bnb_config = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type=args.quant_type,
        bnb_4bit_use_double_quant=args.double_quant,
        bnb_4bit_compute_dtype=torch.bfloat16 if use_cuda else torch.float32,
    )

    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        quantization_config=bnb_config,
        device_map="auto" if use_cuda else "cpu",
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    model.config.use_cache = False
    model.gradient_checkpointing_enable(
        gradient_checkpointing_kwargs={"use_reentrant": False}
    )

    lora = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        bias="none",
        target_modules=[
            "q_proj",
            "k_proj",
            "v_proj",
            "o_proj",
            "gate_proj",
            "up_proj",
            "down_proj",
        ],
    )
    model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=1,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=not use_cuda,
        fp16=False,
        bf16=use_cuda,
        gradient_checkpointing=True,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.qlora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "cuda_available": use_cuda,
        "model": str(model_path),
        "model_safetensors_sha256": sha256_file(model_path / "model.safetensors") if (model_path / "model.safetensors").exists() else "N/A",
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "config": {
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "gradient_accumulation_steps": args.grad_accum,
            "effective_batch_size": args.grad_accum,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
            "quantization": "4bit",
            "quant_type": args.quant_type,
            "double_quant": args.double_quant,
            "device": "cuda" if use_cuda else "cpu",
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
        "vram_gb": round(torch.cuda.max_memory_allocated() / 1024**3, 2) if use_cuda else 0,
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu", "auto"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")

    # Device selection
    if args.device == "auto":
        device = "cuda" if torch.cuda.is_available() else "cpu"
    else:
        device = args.device
    
    use_cuda = device == "cuda" and torch.cuda.is_available()
    
    if use_cuda:
        print(f"Using CUDA: {torch.cuda.get_device_name(0)}")
        print(f"VRAM: {torch.cuda.get_device_properties(0).total_memory / 1024**3:.1f} GB")
    else:
        print("Using CPU")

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

    # BitsAndBytes 4-bit config
    bnb_config = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type=args.quant_type,
        bnb_4bit_use_double_quant=args.double_quant,
        bnb_4bit_compute_dtype=torch.bfloat16 if use_cuda else torch.float32,
    )

    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        quantization_config=bnb_config,
        device_map="auto" if use_cuda else "cpu",
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    model.config.use_cache = False
    model.gradient_checkpointing_enable(
        gradient_checkpointing_kwargs={"use_reentrant": False}
    )

    lora = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        bias="none",
        target_modules=[
            "q_proj",
            "k_proj",
            "v_proj",
            "o_proj",
            "gate_proj",
            "up_proj",
            "down_proj",
        ],
    )
    model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=1,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=not use_cuda,
        fp16=False,
        bf16=use_cuda,
        gradient_checkpointing=True,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.qlora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "cuda_available": use_cuda,
        "model": str(model_path),
        "model_safetensors_sha256": sha256_file(model_path / "model.safetensors") if (model_path / "model.safetensors").exists() else "N/A",
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "config": {
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "gradient_accumulation_steps": args.grad_accum,
            "effective_batch_size": args.grad_accum,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
            "quantization": "4bit",
            "quant_type": args.quant_type,
            "double_quant": args.double_quant,
            "device": "cuda" if use_cuda else "cpu",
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
        "vram_gb": round(torch.cuda.max_memory_allocated() / 1024**3, 2) if use_cuda else 0,
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu", "auto"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")

    # Device selection
    if args.device == "auto":
        device = "cuda" if torch.cuda.is_available() else "cpu"
    else:
        device = args.device
    
    use_cuda = device == "cuda" and torch.cuda.is_available()
    
    if use_cuda:
        print(f"Using CUDA: {torch.cuda.get_device_name(0)}")
        print(f"VRAM: {torch.cuda.get_device_properties(0).total_memory / 1024**3:.1f} GB")
    else:
        print("Using CPU")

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

    # BitsAndBytes 4-bit config
    bnb_config = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type=args.quant_type,
        bnb_4bit_use_double_quant=args.double_quant,
        bnb_4bit_compute_dtype=torch.bfloat16 if use_cuda else torch.float32,
    )

    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        quantization_config=bnb_config,
        device_map="auto" if use_cuda else "cpu",
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    model.config.use_cache = False
    model.gradient_checkpointing_enable(
        gradient_checkpointing_kwargs={"use_reentrant": False}
    )

    lora = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        bias="none",
        target_modules=[
            "q_proj",
            "k_proj",
            "v_proj",
            "o_proj",
            "gate_proj",
            "up_proj",
            "down_proj",
        ],
    )
    model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=1,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=not use_cuda,
        fp16=False,
        bf16=use_cuda,
        gradient_checkpointing=True,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.qlora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "cuda_available": use_cuda,
        "model": str(model_path),
        "model_safetensors_sha256": sha256_file(model_path / "model.safetensors") if (model_path / "model.safetensors").exists() else "N/A",
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "config": {
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "gradient_accumulation_steps": args.grad_accum,
            "effective_batch_size": args.grad_accum,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
            "quantization": "4bit",
            "quant_type": args.quant_type,
            "double_quant": args.double_quant,
            "device": "cuda" if use_cuda else "cpu",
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
        "vram_gb": round(torch.cuda.max_memory_allocated() / 1024**3, 2) if use_cuda else 0,
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu", "auto"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    train_path = Path(args.train).resolve()
    out_path = Path(args.out).resolve()

    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not train_path.exists():
        raise SystemExit(f"dataset no encontrado: {train_path}")

    # Device selection
    if args.device == "auto":
        device = "cuda" if torch.cuda.is_available() else "cpu"
    else:
        device = args.device
    
    use_cuda = device == "cuda" and torch.cuda.is_available()
    
    if use_cuda:
        print(f"Using CUDA: {torch.cuda.get_device_name(0)}")
        print(f"VRAM: {torch.cuda.get_device_properties(0).total_memory / 1024**3:.1f} GB")
    else:
        print("Using CPU")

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

    # BitsAndBytes 4-bit config
    bnb_config = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type=args.quant_type,
        bnb_4bit_use_double_quant=args.double_quant,
        bnb_4bit_compute_dtype=torch.bfloat16 if use_cuda else torch.float32,
    )

    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        quantization_config=bnb_config,
        device_map="auto" if use_cuda else "cpu",
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    model.config.use_cache = False
    model.gradient_checkpointing_enable(
        gradient_checkpointing_kwargs={"use_reentrant": False}
    )

    lora = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        bias="none",
        target_modules=[
            "q_proj",
            "k_proj",
            "v_proj",
            "o_proj",
            "gate_proj",
            "up_proj",
            "down_proj",
        ],
    )
    model = get_peft_model(model, lora)
    model.enable_input_require_grads()
    model.print_trainable_parameters()

    out_path.mkdir(parents=True, exist_ok=True)
    training_args = TrainingArguments(
        output_dir=str(out_path / "trainer"),
        num_train_epochs=args.epochs,
        max_steps=args.max_steps,
        per_device_train_batch_size=1,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.lr,
        warmup_steps=args.warmup_steps,
        lr_scheduler_type="cosine",
        logging_steps=1,
        save_strategy="no",
        report_to=[],
        use_cpu=not use_cuda,
        fp16=False,
        bf16=use_cuda,
        gradient_checkpointing=True,
        optim="adamw_torch",
        dataloader_num_workers=0,
        remove_unused_columns=False,
        seed=args.seed,
        data_seed=args.seed,
        label_names=["labels"],
    )

    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=dataset,
        data_collator=make_collator(tokenizer.pad_token_id),
    )

    started = time.perf_counter()
    result = trainer.train()
    runtime = time.perf_counter() - started

    model.save_pretrained(out_path)
    tokenizer.save_pretrained(out_path)

    process = psutil.Process()
    mem = process.memory_info()
    metrics = {
        "schema": "lai.qlora_training.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.node(),
        "platform": platform.platform(),
        "python": sys.version,
        "torch": torch.__version__,
        "cuda_available": use_cuda,
        "model": str(model_path),
        "model_safetensors_sha256": sha256_file(model_path / "model.safetensors") if (model_path / "model.safetensors").exists() else "N/A",
        "train": str(train_path),
        "train_sha256": sha256_file(train_path),
        "samples": len(records),
        "config": {
            "rank": args.rank,
            "alpha": args.alpha,
            "dropout": args.dropout,
            "learning_rate": args.lr,
            "warmup_steps": args.warmup_steps,
            "epochs": args.epochs,
            "max_steps": args.max_steps,
            "max_seq_len": args.max_seq_len,
            "gradient_accumulation_steps": args.grad_accum,
            "effective_batch_size": args.grad_accum,
            "seed": args.seed,
            "threads": torch.get_num_threads(),
            "quantization": "4bit",
            "quant_type": args.quant_type,
            "double_quant": args.double_quant,
            "device": "cuda" if use_cuda else "cpu",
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
        "vram_gb": round(torch.cuda.max_memory_allocated() / 1024**3, 2) if use_cuda else 0,
    }
    with (out_path / "metrics.json").open("w", encoding="utf-8") as handle:
        json.dump(metrics, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print(json.dumps(metrics, indent=2, ensure_ascii=False))
    return 0


def read_jsonl(path: Path) -> list[dict]:
    rows: list[dict] = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if "prompt" not in row or "completion" not in row:
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


class TokenizedDataset(torch.utils.data.Dataset):
    def __init__(self, records: list[dict], tokenizer, max_seq_len: int) -> None:
        self.rows = [
            self._tokenize(record, tokenizer, max_seq_len) for record in records
        ]

    @staticmethod
    def _tokenize(record: dict, tokenizer, max_seq_len: int) -> dict:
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
        "--out",
        default="experiments/especializacion/adapter-qlora-r16",
        help="directorio donde guardar el adaptador",
    )
    parser.add_argument("--epochs", type=float, default=1.0)
    parser.add_argument("--max-steps", type=int, default=-1)
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=int, default=32)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--lr", type=float, default=2e-4)
    parser.add_argument("--warmup-steps", type=int, default=1)
    parser.add_argument("--max-seq-len", type=int, default=512)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--device", choices=["cuda", "cpu", "auto"], default="auto")
    parser.add_argument("--quant-type", choices=["nf4", "fp4"], default="nf4")
    parser.add_argument("--double-quant", action="store_true", default=True)
    return parser.parse_args()


if __name__ == "__main__":
    raise SystemExit(main())