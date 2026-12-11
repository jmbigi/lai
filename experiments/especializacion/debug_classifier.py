#!/usr/bin/env python3
"""Debug the DeBERTa classifier."""

import torch
import numpy as np
from pathlib import Path
from transformers import AutoTokenizer
from train_tool_classifier import DeBERTaToolClassifier, LAI_TOOLS

def main():
    model_path = Path("/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier")
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    
    tokenizer = AutoTokenizer.from_pretrained(model_path)
    model = DeBERTaToolClassifier()
    state_dict = torch.load(model_path / "best_model.pt", map_location=device)
    model.load_state_dict(state_dict)
    model.to(device)
    model.eval()
    
    query = "muestra el contenido de src/"
    encoding = tokenizer(
        query,
        truncation=True,
        max_length=256,
        padding="max_length",
        return_tensors="pt"
    )
    input_ids = encoding["input_ids"].to(device)
    attention_mask = encoding["attention_mask"].to(device)
    
    with torch.no_grad():
        logits = model(input_ids, attention_mask)
        print(f"Raw logits: {logits[0].cpu().numpy()}")
        probs = torch.sigmoid(logits).cpu().numpy()[0]
        print(f"Probabilities: {probs}")
        print(f"Max prob: {probs.max()}")
        print(f"Argmax: {probs.argmax()} -> {LAI_TOOLS[probs.argmax()]}")
        
        # Also test with training format
        query2 = "Usuario: muestra el contenido de src/\nAsistente: "
        encoding2 = tokenizer(
            query2,
            truncation=True,
            max_length=256,
            padding="max_length",
            return_tensors="pt"
        )
        logits2 = model(encoding2["input_ids"].to(device), encoding2["attention_mask"].to(device))
        print(f"\nWith Usuario/Asistente format:")
        print(f"Raw logits: {logits2[0].cpu().numpy()}")
        probs2 = torch.sigmoid(logits2).cpu().numpy()[0]
        print(f"Probabilities: {probs2}")
        print(f"Max prob: {probs2.max()}")
        print(f"Argmax: {probs2.argmax()} -> {LAI_TOOLS[probs2.argmax()]}")

if __name__ == "__main__":
    main()