#!/usr/bin/env python3
"""Evalúa el LoRA de clasificación de tool calls en el conjunto de test.

Métricas:
- Exact match de tool_calls (orden + args)
- Tool-level precision/recall/F1 (multi-label)
- JSON parsability rate
- Latencia de inferencia en CPU
"""

import json
import time
import torch
from pathlib import Path
from transformers import AutoTokenizer, AutoModelForCausalLM
from peft import PeftModel

def load_model(base_model_path: str, lora_path: str):
    tokenizer = AutoTokenizer.from_pretrained(base_model_path, trust_remote_code=True)
    model = AutoModelForCausalLM.from_pretrained(
        base_model_path, trust_remote_code=True, dtype="auto", device_map="cpu"
    )
    model = PeftModel.from_pretrained(model, lora_path)
    model = model.merge_and_unload()
    model.eval()
    return tokenizer, model

def generate(model, tokenizer, prompt: str, max_new_tokens: int = 512) -> str:
    inputs = tokenizer(prompt, return_tensors="pt")
    with torch.no_grad():
        outputs = model.generate(
            **inputs,
            max_new_tokens=max_new_tokens,
            do_sample=False,
            pad_token_id=tokenizer.eos_token_id,
        )
    generated = outputs[0][inputs.input_ids.shape[1]:]
    return tokenizer.decode(generated, skip_special_tokens=True)

def parse_tool_calls(text: str):
    """Extrae tool_calls del JSON generado."""
    try:
        data = json.loads(text)
        return data.get("tool_calls", [])
    except json.JSONDecodeError:
        # Intentar extraer JSON parcial
        import re
        match = re.search(r'\{.*\}', text, re.DOTALL)
        if match:
            try:
                data = json.loads(match.group())
                return data.get("tool_calls", [])
            except:
                pass
        return []

def eval_tool_level(pred_calls, true_calls):
    """Precision/Recall/F1 a nivel de tool (multi-label)."""
    pred_names = {c.get("tool") for c in pred_calls if c.get("tool")}
    true_names = {c.get("tool") for c in true_calls if c.get("tool")}
    
    if not true_names and not pred_names:
        return 1.0, 1.0, 1.0
    if not true_names:
        return 0.0, 0.0, 0.0
    
    tp = len(pred_names & true_names)
    fp = len(pred_names - true_names)
    fn = len(true_names - pred_names)
    
    prec = tp / (tp + fp) if (tp + fp) > 0 else 0.0
    rec = tp / (tp + fn) if (tp + fn) > 0 else 0.0
    f1 = 2 * prec * rec / (prec + rec) if (prec + rec) > 0 else 0.0
    return prec, rec, f1

def eval_exact_match(pred_calls, true_calls):
    """Match exacto de secuencia de tool calls (incluye args)."""
    if len(pred_calls) != len(true_calls):
        return False
    for p, t in zip(pred_calls, true_calls):
        if p.get("tool") != t.get("tool"):
            return False
        # Comparar args (orden de claves no importa)
        if p.get("args") != t.get("args"):
            return False
    return True

def main():
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--base-model", default="~/models/hf/Qwen2.5-0.5B-Instruct")
    parser.add_argument("--lora-path", default="out/toolcall_lora_qwen0.5b")
    parser.add_argument("--test-data", default="/home/kubuntu/lai/data/toolcall/test.jsonl")
    parser.add_argument("--max-samples", type=int, default=None)
    args = parser.parse_args()
    
    base_model = Path(args.base_model).expanduser()
    lora_path = Path(args.lora_path)
    test_path = Path(args.test_data)
    
    print(f"Cargando modelo base: {base_model}")
    print(f"Cargando LoRA: {lora_path}")
    tokenizer, model = load_model(str(base_model), str(lora_path))
    
    # Cargar test data
    test_examples = []
    with test_path.open() as f:
        for line in f:
            ex = json.loads(line)
            test_examples.append(ex)
    
    if args.max_samples:
        test_examples = test_examples[:args.max_samples]
    
    print(f"Evaluando {len(test_examples)} ejemplos...")
    
    results = {
        "exact_match": 0,
        "tool_prec_sum": 0.0,
        "tool_rec_sum": 0.0,
        "tool_f1_sum": 0.0,
        "json_parsable": 0,
        "latencies": [],
        "details": []
    }
    
    for i, ex in enumerate(test_examples):
        prompt = ex["prompt"]
        true_completion = ex["completion"]
        true_calls = parse_tool_calls(true_completion)
        
        start = time.perf_counter()
        generated = generate(model, tokenizer, prompt)
        latency = time.perf_counter() - start
        
        pred_calls = parse_tool_calls(generated)
        
        exact = eval_exact_match(pred_calls, true_calls)
        prec, rec, f1 = eval_tool_level(pred_calls, true_calls)
        json_ok = 1 if pred_calls != [] or true_calls == [] else 0  # simple check
        
        results["exact_match"] += exact
        results["tool_prec_sum"] += prec
        results["tool_rec_sum"] += rec
        results["tool_f1_sum"] += f1
        results["json_parsable"] += json_ok
        results["latencies"].append(latency)
        results["details"].append({
            "index": i,
            "prompt": prompt[:100] + "..." if len(prompt) > 100 else prompt,
            "true_calls": true_calls,
            "pred_calls": pred_calls,
            "exact_match": exact,
            "tool_prec": prec,
            "tool_rec": rec,
            "tool_f1": f1,
            "latency_s": latency
        })
        
        if (i + 1) % 10 == 0:
            print(f"  {i+1}/{len(test_examples)} - EM: {results['exact_match']/(i+1):.3f}, F1: {results['tool_f1_sum']/(i+1):.3f}, lat: {sum(results['latencies'])/(i+1):.3f}s")
    
    n = len(test_examples)
    summary = {
        "n_samples": n,
        "exact_match_rate": results["exact_match"] / n,
        "tool_precision": results["tool_prec_sum"] / n,
        "tool_recall": results["tool_rec_sum"] / n,
        "tool_f1": results["tool_f1_sum"] / n,
        "json_parsable_rate": results["json_parsable"] / n,
        "avg_latency_s": sum(results["latencies"]) / n,
        "median_latency_s": sorted(results["latencies"])[n // 2],
        "details": results["details"]
    }
    
    print("\n=== RESUMEN ===")
    print(f"Exact Match Rate: {summary['exact_match_rate']:.3f}")
    print(f"Tool Precision:   {summary['tool_precision']:.3f}")
    print(f"Tool Recall:      {summary['tool_recall']:.3f}")
    print(f"Tool F1:          {summary['tool_f1']:.3f}")
    print(f"JSON Parsable:    {summary['json_parsable_rate']:.3f}")
    print(f"Avg Latency:      {summary['avg_latency_s']:.3f}s")
    print(f"Median Latency:   {summary['median_latency_s']:.3f}s")
    
    # Guardar resultados
    out_path = lora_path / "eval_results.json"
    with out_path.open("w") as f:
        json.dump(summary, f, indent=2, ensure_ascii=False)
    print(f"\nResultados guardados en: {out_path}")
    
    return summary

if __name__ == "__main__":
    main()
