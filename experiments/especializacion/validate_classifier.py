#!/usr/bin/env python3
"""Validate the classifier on validation set."""

import json
import torch
import numpy as np
from pathlib import Path
from sklearn.metrics import f1_score, precision_score, recall_score
from transformers import AutoTokenizer
from train_tool_classifier import DeBERTaToolClassifier, LAI_TOOLS, ToolCallDataset

def main():
    model_path = Path("/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier")
    val_data = Path("/home/kubuntu/lai/data/toolcall/val.jsonl")
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    
    tokenizer = AutoTokenizer.from_pretrained(model_path)
    model = DeBERTaToolClassifier()
    state_dict = torch.load(model_path / "best_model.pt", map_location=device)
    model.load_state_dict(state_dict)
    model.to(device)
    model.eval()
    
    val_ds = ToolCallDataset(val_data, tokenizer, 256)
    val_loader = torch.utils.data.DataLoader(val_ds, batch_size=16, shuffle=False, num_workers=0)
    
    all_preds = []
    all_labels = []
    
    with torch.no_grad():
        for batch in val_loader:
            input_ids = batch["input_ids"].to(device)
            attention_mask = batch["attention_mask"].to(device)
            labels = batch["labels"].to(device)
            
            logits = model(input_ids, attention_mask)
            probs = torch.sigmoid(logits)
            preds = (probs > 0.5).float()
            
            all_preds.append(preds.cpu().numpy())
            all_labels.append(labels.cpu().numpy())
    
    all_preds = np.vstack(all_preds)
    all_labels = np.vstack(all_labels)
    
    print(f"Predictions shape: {all_preds.shape}")
    print(f"Labels shape: {all_labels.shape}")
    print(f"Positive labels: {all_labels.sum()}")
    print(f"Positive preds: {all_preds.sum()}")
    
    # Per sample
    for i in range(min(5, len(all_preds))):
        print(f"\nSample {i}:")
        true_tools = [LAI_TOOLS[j] for j in range(16) if all_labels[i, j] > 0.5]
        pred_tools = [LAI_TOOLS[j] for j in range(16) if all_preds[i, j] > 0.5]
        print(f"  True: {true_tools}")
        print(f"  Pred: {pred_tools}")
    
    micro_f1 = f1_score(all_labels, all_preds, average="micro", zero_division=0)
    macro_f1 = f1_score(all_labels, all_preds, average="macro", zero_division=0)
    micro_prec = precision_score(all_labels, all_preds, average="micro", zero_division=0)
    micro_rec = recall_score(all_labels, all_preds, average="micro", zero_division=0)
    
    print(f"\nMicro F1: {micro_f1:.4f}")
    print(f"Macro F1: {macro_f1:.4f}")
    print(f"Micro Precision: {micro_prec:.4f}")
    print(f"Micro Recall: {micro_rec:.4f}")

if __name__ == "__main__":
    main()