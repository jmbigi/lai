#!/usr/bin/env python3
"""Entrena un clasificador DeBERTa-v3-small para selección de tools (Tool RAG).

Basado en TinyAgent (DeBERTa tool RAG): multi-label classification de 16 herramientas.
Entrada: user query → salida: vector de 16 probabilidades (sigmoid).
Uso: seleccionar tools con prob > 0.5, reducir prompt size ~2x, recall ~0.998.

Dataset: reutiliza data/toolcall/train.jsonl (multi-label).
Modelo: microsoft/deberta-v3-small (80M params, CPU-friendly).
"""

import json
import torch
import torch.nn as nn
from torch.utils.data import Dataset, DataLoader
from transformers import AutoTokenizer, AutoModel, get_linear_schedule_with_warmup
from pathlib import Path
from sklearn.metrics import f1_score, precision_score, recall_score
import numpy as np

# Tools de LAI (orden fijo para multi-label)
LAI_TOOLS = [
    "read_file", "write_file", "edit", "replace_lines", "grep",
    "find_files", "list_dir", "run_command", "bash", "run_python",
    "apply_patch", "repo_map", "todo", "load_tools", "git_add", "git_commit"
]
TOOL2IDX = {t: i for i, t in enumerate(LAI_TOOLS)}
NUM_LABELS = len(LAI_TOOLS)

class ToolCallDataset(Dataset):
    def __init__(self, jsonl_path, tokenizer, max_len=512):
        self.examples = []
        with open(jsonl_path) as f:
            for line in f:
                ex = json.loads(line)
                # Extraer tools del completion
                try:
                    data = json.loads(ex["completion"])
                    tool_calls = data.get("tool_calls", [])
                    tools_used = [tc.get("tool") for tc in tool_calls if tc.get("tool")]
                except:
                    tools_used = []
                
                # Multi-hot label
                labels = np.zeros(NUM_LABELS, dtype=np.float32)
                for t in tools_used:
                    if t in TOOL2IDX:
                        labels[TOOL2IDX[t]] = 1.0
                
                self.examples.append({
                    "text": ex["prompt"].replace("Usuario: ", "").replace("\nAsistente: ", ""),
                    "labels": labels
                })
        
        self.tokenizer = tokenizer
        self.max_len = max_len
    
    def __len__(self):
        return len(self.examples)
    
    def __getitem__(self, idx):
        ex = self.examples[idx]
        encoding = self.tokenizer(
            ex["text"],
            truncation=True,
            max_length=self.max_len,
            padding="max_length",
            return_tensors="pt"
        )
        return {
            "input_ids": encoding["input_ids"].squeeze(0),
            "attention_mask": encoding["attention_mask"].squeeze(0),
            "labels": torch.tensor(ex["labels"], dtype=torch.float32)
        }

class DeBERTaToolClassifier(nn.Module):
    def __init__(self, model_name="microsoft/deberta-v3-small", num_labels=NUM_LABELS, dropout=0.1):
        super().__init__()
        self.deberta = AutoModel.from_pretrained(model_name, use_safetensors=True)
        hidden_size = self.deberta.config.hidden_size
        self.dropout = nn.Dropout(dropout)
        self.classifier = nn.Linear(hidden_size, num_labels)
    
    def forward(self, input_ids, attention_mask):
        outputs = self.deberta(input_ids=input_ids, attention_mask=attention_mask)
        # Usar [CLS] token (primer token)
        cls_output = outputs.last_hidden_state[:, 0]
        cls_output = self.dropout(cls_output)
        logits = self.classifier(cls_output)
        return logits

def train_epoch(model, loader, optimizer, scheduler, device, epoch):
    model.train()
    total_loss = 0
    criterion = nn.BCEWithLogitsLoss()
    
    for batch in loader:
        input_ids = batch["input_ids"].to(device)
        attention_mask = batch["attention_mask"].to(device)
        labels = batch["labels"].to(device)
        
        optimizer.zero_grad()
        logits = model(input_ids, attention_mask)
        loss = criterion(logits, labels)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        optimizer.step()
        scheduler.step()
        
        total_loss += loss.item()
    
    return total_loss / len(loader)

def evaluate(model, loader, device, threshold=0.5):
    model.eval()
    all_preds = []
    all_labels = []
    
    with torch.no_grad():
        for batch in loader:
            input_ids = batch["input_ids"].to(device)
            attention_mask = batch["attention_mask"].to(device)
            labels = batch["labels"].to(device)
            
            logits = model(input_ids, attention_mask)
            probs = torch.sigmoid(logits)
            preds = (probs > threshold).float()
            
            all_preds.append(preds.cpu().numpy())
            all_labels.append(labels.cpu().numpy())
    
    all_preds = np.vstack(all_preds)
    all_labels = np.vstack(all_labels)
    
    # Métricas multi-label
    micro_f1 = f1_score(all_labels, all_preds, average="micro", zero_division=0)
    macro_f1 = f1_score(all_labels, all_preds, average="macro", zero_division=0)
    micro_prec = precision_score(all_labels, all_preds, average="micro", zero_division=0)
    micro_rec = recall_score(all_labels, all_preds, average="micro", zero_division=0)
    
    # Per-label metrics
    per_label_f1 = f1_score(all_labels, all_preds, average=None, zero_division=0)
    
    return {
        "micro_f1": micro_f1,
        "macro_f1": macro_f1,
        "micro_precision": micro_prec,
        "micro_recall": micro_rec,
        "per_label_f1": dict(zip(LAI_TOOLS, per_label_f1.tolist()))
    }

def main():
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--train-data", default="/home/kubuntu/lai/data/toolcall/train.jsonl")
    parser.add_argument("--val-data", default="/home/kubuntu/lai/data/toolcall/val.jsonl")
    parser.add_argument("--out", default="out/deberta_tool_classifier")
    parser.add_argument("--epochs", type=int, default=5)
    parser.add_argument("--batch-size", type=int, default=16)
    parser.add_argument("--lr", type=float, default=2e-5)
    parser.add_argument("--max-len", type=int, default=256)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()
    
    torch.manual_seed(args.seed)
    np.random.seed(args.seed)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"Device: {device}")
    
    # Tokenizer & Model
    tokenizer = AutoTokenizer.from_pretrained("microsoft/deberta-v3-small")
    model = DeBERTaToolClassifier().to(device)
    
    # Data
    train_ds = ToolCallDataset(args.train_data, tokenizer, args.max_len)
    val_ds = ToolCallDataset(args.val_data, tokenizer, args.max_len)
    train_loader = DataLoader(train_ds, batch_size=args.batch_size, shuffle=True, num_workers=0)
    val_loader = DataLoader(val_ds, batch_size=args.batch_size, shuffle=False, num_workers=0)
    
    print(f"Train: {len(train_ds)}, Val: {len(val_ds)}")
    print(f"Model params: {sum(p.numel() for p in model.parameters()):,}")
    print(f"Trainable: {sum(p.numel() for p in model.parameters() if p.requires_grad):,}")
    
    # Optimizer
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=0.01)
    total_steps = len(train_loader) * args.epochs
    scheduler = get_linear_schedule_with_warmup(optimizer, num_warmup_steps=int(0.1*total_steps), num_training_steps=total_steps)
    
    out_path = Path(args.out)
    out_path.mkdir(parents=True, exist_ok=True)
    
    best_f1 = 0
    for epoch in range(args.epochs):
        train_loss = train_epoch(model, train_loader, optimizer, scheduler, device, epoch)
        metrics = evaluate(model, val_loader, device)
        
        print(f"Epoch {epoch+1}/{args.epochs} - Loss: {train_loss:.4f} - "
              f"Micro F1: {metrics['micro_f1']:.4f} - Macro F1: {metrics['macro_f1']:.4f} - "
              f"Prec: {metrics['micro_precision']:.4f} - Rec: {metrics['micro_recall']:.4f}")
        
        # Guardar mejor
        if metrics["micro_f1"] > best_f1:
            best_f1 = metrics["micro_f1"]
            torch.save(model.state_dict(), out_path / "best_model.pt")
            tokenizer.save_pretrained(out_path)
            print(f"  → Mejor modelo guardado (Micro F1: {best_f1:.4f})")
    
    # Evaluación final
    model.load_state_dict(torch.load(out_path / "best_model.pt"))
    final_metrics = evaluate(model, val_loader, device)
    print(f"\n=== FINAL (best Micro F1: {best_f1:.4f}) ===")
    for k, v in final_metrics.items():
        if k != "per_label_f1":
            print(f"  {k}: {v:.4f}")
    print("\nPer-label F1:")
    for tool, f1 in final_metrics["per_label_f1"].items():
        print(f"  {tool}: {f1:.4f}")
    
    # Guardar métricas
    import json
    with (out_path / "metrics.json").open("w") as f:
        json.dump(final_metrics, f, indent=2)

if __name__ == "__main__":
    main()
