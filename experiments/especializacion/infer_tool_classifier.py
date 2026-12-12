#!/usr/bin/env python3
"""Inference script for DeBERTa-v3-small Tool Classifier.

Loads the trained model and classifies user queries into LAI tools.
Returns JSON with tool probabilities and selected tools.
"""

import json
import sys
import torch
import numpy as np
from pathlib import Path
from transformers import AutoTokenizer
from train_tool_classifier import DeBERTaToolClassifier, LAI_TOOLS

def load_model(model_path, device):
    """Load the trained model and tokenizer."""
    tokenizer = AutoTokenizer.from_pretrained(model_path)
    model = DeBERTaToolClassifier()
    state_dict = torch.load(model_path / "best_model.pt", map_location=device)
    model.load_state_dict(state_dict)
    model.to(device)
    model.eval()
    return model, tokenizer

def classify_query(model, tokenizer, query, device, threshold=0.5, max_len=256):
    """Classify a single query into tool probabilities."""
    encoding = tokenizer(
        query,
        truncation=True,
        max_length=max_len,
        padding="max_length",
        return_tensors="pt"
    )
    input_ids = encoding["input_ids"].to(device)
    attention_mask = encoding["attention_mask"].to(device)
    
    with torch.no_grad():
        logits = model(input_ids, attention_mask)
        probs = torch.sigmoid(logits).cpu().numpy()[0]
    
    # Build result
    probabilities = {tool: float(probs[i]) for i, tool in enumerate(LAI_TOOLS)}
    selected = [tool for i, tool in enumerate(LAI_TOOLS) if probs[i] >= threshold]
    above_threshold = [tool for i, tool in enumerate(LAI_TOOLS) if probs[i] >= threshold]
    
    # Always include at least read_file
    if not selected:
        selected = ["read_file"]
    
    return {
        "tools": selected,
        "probabilities": probabilities,
        "above_threshold": above_threshold
    }

def main():
    if len(sys.argv) < 2:
        print("Usage: python infer_tool_classifier.py <query> [threshold] [model_path]", file=sys.stderr)
        sys.exit(1)
    
    query = sys.argv[1]
    threshold = float(sys.argv[2]) if len(sys.argv) > 2 else 0.5
    model_path = Path(sys.argv[3]) if len(sys.argv) > 3 else Path("/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier")
    
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    
    try:
        model, tokenizer = load_model(model_path, device)
        result = classify_query(model, tokenizer, query, device, threshold)
        print(json.dumps(result))
    except Exception as e:
        print(json.dumps({"error": str(e)}), file=sys.stderr)
        sys.exit(1)

if __name__ == "__main__":
    main()