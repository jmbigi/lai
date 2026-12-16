#!/usr/bin/env python3
"""
LoRA/QLoRA training script for LAI using Hugging Face PEFT.

Called as subprocess from LAI training pipeline.
Uses standard HF PEFT + transformers + bitsandbytes for QLoRA.
Exports adapter as GGUF for llama.cpp.

Usage:
    python lora_train.py \
        --model /path/to/model.gguf \
        --data /path/to/train.jsonl \
        --output /path/to/adapter.gguf \
        --rank 16 --alpha 32 --qlora --epochs 3
"""

import argparse
import json
import random
import sys
from pathlib import Path

import numpy as np
import torch

# Add current directory to path for imports
sys.path.insert(0, str(Path(__file__).parent))


def parse_args():
    parser = argparse.ArgumentParser(description="LoRA/QLoRA training for LAI")
    parser.add_argument("--model", type=Path, required=True, help="Base model path (GGUF or HF)")
    parser.add_argument("--data", type=Path, required=True, help="Training data (JSONL)")
    parser.add_argument("--output", type=Path, required=True, help="Output adapter path (GGUF)")
    parser.add_argument("--rank", type=int, default=16)
    parser.add_argument("--alpha", type=float, default=32.0)
    parser.add_argument("--dropout", type=float, default=0.05)
    parser.add_argument("--target-modules", type=str, default="q_proj,k_proj,v_proj,o_proj,gate_proj,up_proj,down_proj")
    parser.add_argument("--learning-rate", type=float, default=2e-4)
    parser.add_argument("--epochs", type=int, default=3)
    parser.add_argument("--batch-size", type=int, default=1)
    parser.add_argument("--grad-accum", type=int, default=16)
    parser.add_argument("--max-seq-len", type=int, default=2048)
    parser.add_argument("--warmup-steps", type=int, default=100)
    parser.add_argument("--weight-decay", type=float, default=0.01)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--qlora", action="store_true")
    parser.add_argument("--quant-bits", type=int, default=4)
    parser.add_argument("--device", type=str, default="cpu", choices=["cpu", "cuda", "mps"])
    parser.add_argument("--val-data", type=Path, default=None)
    parser.add_argument("--log-interval", type=int, default=10)
    parser.add_argument("--save-interval", type=int, default=1)
    return parser.parse_args()


def load_jsonl_data(path: Path) -> list[tuple[str, str]]:
    """Load JSONL data as (prompt, completion) pairs."""
    data = []
    with path.open() as f:
        for raw_line in f:
            line = raw_line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue
            messages = obj.get("messages")
            if messages:
                prompt = "\n".join(
                    f"{m.get('role', 'user')}: {m.get('content', '')}"
                    for m in messages
                )
                completion = ""
            else:
                prompt = obj.get("prompt", "")
                completion = obj.get("completion", "")
            if prompt:
                data.append((prompt, completion))
    return data


def load_training_data(path: Path) -> list[tuple[str, str]]:
    """Load JSONL samples or FIM-preformatted plain text.

    El backend Rust pre-formatea el dataset con tokens <fim_*> cuando FIM está
    habilitado y pasa un .txt; en ese caso cada línea ya es el texto completo.
    """
    if path.suffix.lower() == ".txt":
        with path.open() as f:
            return [(line.rstrip("\n"), "") for line in f if line.strip()]
    return load_jsonl_data(path)


def main():
    args = parse_args()

    # Set seeds for reproducibility
    random.seed(args.seed)
    np.random.seed(args.seed)  # noqa: NPY002  # semilla global para librerías que usan numpy
    torch.manual_seed(args.seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(args.seed)

    print(f"🔧 LoRA Training (Python/PEFT): rank={args.rank}, alpha={args.alpha}, "
          f"qlora={args.qlora}, epochs={args.epochs}, device={args.device}")

    # Check dependencies
    try:
        import bitsandbytes  # noqa: F401  # verifica que la dependencia QLoRA existe
        from peft import LoraConfig, TaskType, get_peft_model, prepare_model_for_kbit_training
        from transformers import AutoModelForCausalLM, AutoTokenizer, Trainer, TrainingArguments
    except ImportError as e:
        print(f"❌ Missing dependency: {e}")
        print("Install with: pip install transformers peft bitsandbytes accelerate safetensors")
        sys.exit(1)

    # Load tokenizer
    print(f"📝 Loading tokenizer from {args.model}...")
    tokenizer = AutoTokenizer.from_pretrained(
        str(args.model),
        trust_remote_code=True,
        use_fast=True,
    )
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token

    # Load model
    print(f"📦 Loading model from {args.model}...")
    if args.qlora:
        # QLoRA: load in 4-bit with bitsandbytes
        from transformers import BitsAndBytesConfig
        bnb_cfg = BitsAndBytesConfig(
            load_in_4bit=True,
            bnb_4bit_compute_dtype=torch.bfloat16,
            bnb_4bit_use_double_quant=True,
            bnb_4bit_quant_type="nf4",
        )
        model = AutoModelForCausalLM.from_pretrained(
            str(args.model),
            quantization_config=bnb_cfg,
            device_map="auto" if args.device == "cuda" else None,
            trust_remote_code=True,
            torch_dtype=torch.bfloat16,
        )
        model = prepare_model_for_kbit_training(model)
    else:
        # Regular LoRA
        model = AutoModelForCausalLM.from_pretrained(
            str(args.model),
            device_map="auto" if args.device == "cuda" else None,
            trust_remote_code=True,
            torch_dtype=torch.bfloat16 if args.device == "cuda" else torch.float32,
        )

    # Apply LoRA
    print(f"📦 Applying LoRA (rank={args.rank}, alpha={args.alpha}, "
          f"target_modules={args.target_modules.split(',')})...")
    target_modules = [m.strip() for m in args.target_modules.split(",")]

    lora_config = LoraConfig(
        r=args.rank,
        lora_alpha=args.alpha,
        lora_dropout=args.dropout,
        target_modules=target_modules,
        bias="none",
        task_type=TaskType.CAUSAL_LM,
    )
    model = get_peft_model(model, lora_config)
    model.print_trainable_parameters()

    # Load data
    print(f"📚 Loading training data from {args.data}...")
    train_data = load_training_data(args.data)
    print(f"   Loaded {len(train_data)} examples")

    # Prepare dataset
    from torch.utils.data import Dataset

    class TextDataset(Dataset):
        def __init__(self, data, tokenizer, max_len):
            self.data = data
            self.tokenizer = tokenizer
            self.max_len = max_len

        def __len__(self):
            return len(self.data)

        def __getitem__(self, idx):
            prompt, completion = self.data[idx]
            text = prompt + ((" " + completion) if completion else "") + tokenizer.eos_token
            enc = self.tokenizer(
                text,
                truncation=True,
                max_length=self.max_len,
                padding="max_length",
                return_tensors="pt",
            )
            return {
                "input_ids": enc["input_ids"].squeeze(0),
                "attention_mask": enc["attention_mask"].squeeze(0),
                "labels": enc["input_ids"].squeeze(0).clone(),
            }

    train_dataset = TextDataset(train_data, tokenizer, args.max_seq_len)
    val_dataset = None
    if args.val_data:
        val_data = load_training_data(args.val_data)
        val_dataset = TextDataset(val_data, tokenizer, args.max_seq_len)

    # Training arguments
    training_args = TrainingArguments(
        output_dir=str(args.output.parent / "checkpoints"),
        num_train_epochs=args.epochs,
        per_device_train_batch_size=args.batch_size,
        gradient_accumulation_steps=args.grad_accum,
        learning_rate=args.learning_rate,
        weight_decay=args.weight_decay,
        warmup_steps=args.warmup_steps,
        logging_steps=args.log_interval,
        save_strategy="epoch" if args.save_interval > 0 else "no",
        save_total_limit=2,
        remove_unused_columns=False,
        report_to="none",
        seed=args.seed,
        fp16=False,
        bf16=args.device == "cuda" and torch.cuda.is_bf16_supported(),
        dataloader_pin_memory=False,
    )

    # Trainer
    trainer = Trainer(
        model=model,
        args=training_args,
        train_dataset=train_dataset,
        eval_dataset=val_dataset,
        tokenizer=tokenizer,
    )

    # Train
    print("🚀 Starting training...")
    train_result = trainer.train()

    # Save adapter
    print(f"💾 Saving LoRA adapter to {args.output}...")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    model.save_pretrained(str(args.output))
    tokenizer.save_pretrained(str(args.output))

    # Export to GGUF for llama.cpp
    print("🔄 Converting to GGUF for llama.cpp...")
    try:
        import llama_cpp  # noqa: F401  # verifica la dependencia opcional
        # Note: llama_cpp doesn't directly support saving LoRA as GGUF
        # We need to use llama.cpp's convert script or similar
        # For now, save as HF format; conversion can be done separately
        print("⚠️  Saved as HF PEFT format. Convert to GGUF with:")
        print(f"   python -m llama_cpp.convert_lora_to_gguf {args.output} {args.output}.gguf")
    except ImportError:
        print("⚠️  llama_cpp not installed. Adapter saved in HF PEFT format.")

    # Print loss
    if train_result.training_loss is not None:
        print(f"📊 Final training loss: {train_result.training_loss:.4f}")

    print("✅ Training complete!")
    return 0


if __name__ == "__main__":
    sys.exit(main())
