#!/usr/bin/env python3
"""Genera dataset sintético para clasificación de intención de tool call de LAI.

Basado en:
- TinyAgent (DeBERTa tool RAG): clasificación multi-label de 16 herramientas
- DispatchQA: generación sintética query→function_call con teacher LLM
- Salesforce XLAM Function Calling dataset (60k samples)

Objetivo: clasificación multi-label (qué tools invocar) + args JSON.
Modelo base: Qwen2.5-0.5B-Instruct (ya en models/).
Entrenamiento: LoRA r=16, CPU, ~1000-2000 ejemplos.
"""

import json
import random
from pathlib import Path

# Definición de tools de LAI (subconjunto representativo)
LAI_TOOLS = [
    {
        "name": "read_file",
        "description": "Leer archivo o rango de líneas (1-based). Números de línea por defecto.",
        "params": ["path", "start_line", "end_line", "max_lines", "numbered", "allow_sensitive_read"],
        "category": "lectura",
        "examples": [
            "lee el archivo src/main.rs",
            "muéstrame las líneas 10-50 de config.yaml",
            "lee completo el archivo README.md"
        ]
    },
    {
        "name": "write_file",
        "description": "Escribir/crear archivo completo con verificación tree-sitter antes de escribir.",
        "params": ["path", "content", "allow_shrink", "allow_manifest_overwrite"],
        "category": "escritura",
        "examples": [
            "crea un nuevo archivo solution.py con la función chunk",
            "reescribe completamente el archivo config.toml",
            "sobrescribe lib.rs con la nueva implementación"
        ]
    },
    {
        "name": "edit",
        "description": "Editar archivo reemplazando fragmento exacto (old_string → new_string).",
        "params": ["path", "old_string", "new_string", "replace_all", "allow_shrink"],
        "category": "edición",
        "examples": [
            "cambia 'old_value' por 'new_value' en config.yaml",
            "reemplaza la función add por la nueva versión en math.py"
        ]
    },
    {
        "name": "replace_lines",
        "description": "Reemplazar rango de líneas 1-based con contenido nuevo. Determinístico.",
        "params": ["path", "start_line", "end_line", "new_content", "allow_manifest_overwrite"],
        "category": "edición",
        "examples": [
            "reemplaza líneas 10-20 de main.rs con nuevo código",
            "inserta import al inicio del archivo (end_line = start_line - 1)"
        ]
    },
    {
        "name": "grep",
        "description": "Buscar patrón literal o regex en archivos, saltando build/VCS.",
        "params": ["pattern", "path", "regex", "case_insensitive", "glob", "max_results"],
        "category": "búsqueda",
        "examples": [
            "busca 'TODO' en todo el proyecto",
            "encuentra llamadas a 'unwrap()' en archivos .rs",
            "busca regex 'fn\\s+\\w+' en src/"
        ]
    },
    {
        "name": "find_files",
        "description": "Encontrar archivos por glob pattern (ej. src/**/*.rs).",
        "params": ["pattern", "path", "max_results"],
        "category": "búsqueda",
        "examples": [
            "lista todos los archivos .py en tests/",
            "encuentra todos los Cargo.toml del workspace"
        ]
    },
    {
        "name": "list_dir",
        "description": "Listar directorio ordenado (directorios terminan en '/').",
        "params": ["path"],
        "category": "exploración",
        "examples": [
            "muestra el contenido de src/",
            "lista el directorio raíz del proyecto"
        ]
    },
    {
        "name": "run_command",
        "description": "Ejecutar comando shell con sandbox opcional (bubblewrap).",
        "params": ["command", "cwd", "timeout", "sandbox", "sandbox_network", "allow_manifest_overwrite"],
        "category": "ejecución",
        "examples": [
            "ejecuta 'cargo test' en el directorio del proyecto",
            "corre 'python -m pytest tests/' con sandbox"
        ]
    },
    {
        "name": "bash",
        "description": "Ejecutar un comando shell (alias de run_command).",
        "params": ["command", "cwd", "timeout", "sandbox", "sandbox_network", "allow_manifest_overwrite"],
        "category": "ejecución",
        "examples": [
            "bash 'ls -la'",
            "bash 'grep -r TODO src/'"
        ]
    },
    {
        "name": "run_python",
        "description": "Ejecutar código Python en archivo temporal con sandbox opcional.",
        "params": ["code", "timeout", "sandbox", "sandbox_network"],
        "category": "ejecución",
        "examples": [
            "ejecuta script Python para validar JSON",
            "corre test rápido con python -c '...'"
        ]
    },
    {
        "name": "apply_patch",
        "description": "Aplicar unified diff a archivo existente (git apply --check primero).",
        "params": ["path", "patch", "allow_manifest_overwrite"],
        "category": "edición",
        "examples": [
            "aplica parche diff.patch al repositorio",
            "aplica cambios de revisión con unified diff"
        ]
    },
    {
        "name": "repo_map",
        "description": "Mapa de símbolos del repo (Python/Rust/JS/TS/Go/C/C++) con caché SHA-256.",
        "params": ["path", "max_chars", "query"],
        "category": "análisis",
        "examples": [
            "genera mapa de símbolos del proyecto",
            "busca símbolos relacionados con 'auth' en el repo"
        ]
    },
    {
        "name": "todo",
        "description": "Mantener lista de tareas corta (max 20). Acciones: set|add|done|list|clear.",
        "params": ["action", "items", "text", "index"],
        "category": "planificación",
        "examples": [
            "crea lista de tareas: ['leer repo', 'implementar fix', 'test']",
            "marca tarea 2 como completada"
        ]
    },
    {
        "name": "load_tools",
        "description": "Cargar tools adicionales bajo demanda (grep, find_files, repo_map, etc.).",
        "params": ["tools"],
        "category": "meta",
        "examples": [
            "carga tools: grep, find_files, repo_map",
            "necesito apply_patch y git_diff"
        ]
    },
]

# Categorías para balanceo
CATEGORIES = {
    "lectura": ["read_file"],
    "escritura": ["write_file"],
    "edición": ["edit", "replace_lines", "apply_patch"],
    "búsqueda": ["grep", "find_files"],
    "exploración": ["list_dir", "repo_map"],
    "ejecución": ["run_command", "bash", "run_python"],
    "planificación": ["todo"],
    "meta": ["load_tools"],
}

def generate_single_tool_examples(tool, n=50):
    """Genera ejemplos para una sola herramienta."""
    examples = []
    for _ in range(n):
        ex_template = random.choice(tool["examples"])
        # Variaciones simples
        prompt = ex_template
        # Completion: tool name + args JSON simulados
        if tool["name"] == "read_file":
            completion = json.dumps({
                "tool": "read_file",
                "args": {"path": "src/main.rs", "start_line": 1, "end_line": 50, "numbered": True}
            }, ensure_ascii=False)
        elif tool["name"] == "write_file":
            completion = json.dumps({
                "tool": "write_file",
                "args": {"path": "solution.py", "content": "def chunk(items, size):\n    ...\n"}
            }, ensure_ascii=False)
        elif tool["name"] == "edit":
            completion = json.dumps({
                "tool": "edit",
                "args": {"path": "config.yaml", "old_string": "debug: false", "new_string": "debug: true"}
            }, ensure_ascii=False)
        elif tool["name"] == "replace_lines":
            completion = json.dumps({
                "tool": "replace_lines",
                "args": {"path": "main.rs", "start_line": 10, "end_line": 20, "new_content": "// nuevo código\n"}
            }, ensure_ascii=False)
        elif tool["name"] == "grep":
            completion = json.dumps({
                "tool": "grep",
                "args": {"pattern": "TODO", "path": ".", "regex": False, "case_insensitive": True}
            }, ensure_ascii=False)
        elif tool["name"] == "find_files":
            completion = json.dumps({
                "tool": "find_files",
                "args": {"pattern": "src/**/*.rs", "path": "."}
            }, ensure_ascii=False)
        elif tool["name"] == "list_dir":
            completion = json.dumps({
                "tool": "list_dir",
                "args": {"path": "src/"}
            }, ensure_ascii=False)
        elif tool["name"] == "run_command":
            completion = json.dumps({
                "tool": "run_command",
                "args": {"command": "cargo test", "cwd": ".", "timeout": 300, "sandbox": True}
            }, ensure_ascii=False)
        elif tool["name"] == "bash":
            completion = json.dumps({
                "tool": "bash",
                "args": {"command": "ls -la", "cwd": "."}
            }, ensure_ascii=False)
        elif tool["name"] == "run_python":
            completion = json.dumps({
                "tool": "run_python",
                "args": {"code": "print('hello')", "timeout": 60, "sandbox": True}
            }, ensure_ascii=False)
        elif tool["name"] == "apply_patch":
            completion = json.dumps({
                "tool": "apply_patch",
                "args": {"path": ".", "patch": "diff --git a/file b/file\n..."}
            }, ensure_ascii=False)
        elif tool["name"] == "repo_map":
            completion = json.dumps({
                "tool": "repo_map",
                "args": {"path": ".", "max_chars": 8000, "query": "auth"}
            }, ensure_ascii=False)
        elif tool["name"] == "todo":
            completion = json.dumps({
                "tool": "todo",
                "args": {"action": "set", "items": ["leer repo", "implementar fix", "test"]}
            }, ensure_ascii=False)
        elif tool["name"] == "load_tools":
            completion = json.dumps({
                "tool": "load_tools",
                "args": {"tools": ["grep", "find_files", "repo_map"]}
            }, ensure_ascii=False)
        else:
            continue
        
        examples.append({
            "prompt": f"Usuario: {prompt}\nAsistente: ",
            "completion": completion
        })
    return examples

def generate_multi_tool_examples(n=200):
    """Genera ejemplos que requieren múltiples tools en secuencia."""
    examples = []
    multi_patterns = [
        # leer → editar
        ("lee el archivo src/config.rs y cambia el puerto a 8080", 
         ["read_file", "edit"]),
        # buscar → leer → escribir
        ("busca 'TODO' en el proyecto, lee el archivo encontrado y añade un comentario",
         ["grep", "read_file", "edit"]),
        # listar → leer varios → escribir resumen
        ("lista src/, lee los archivos .rs y crea un resumen en SUMMARY.md",
         ["list_dir", "read_file", "write_file"]),
        # grep → replace_lines
        ("busca todas las llamadas a unwrap() y reemplázalas con expect('msg')",
         ["grep", "replace_lines"]),
        # todo → leer → editar → test
        ("plan: leer main.rs, corregir bug, ejecutar tests",
         ["todo", "read_file", "edit", "run_command"]),
    ]
    
    for _ in range(n):
        prompt_text, tools = random.choice(multi_patterns)
        # Completion: secuencia de tools
        tool_calls = []
        for t in tools:
            if t == "read_file":
                tool_calls.append({"tool": "read_file", "args": {"path": "src/main.rs", "numbered": True}})
            elif t == "edit":
                tool_calls.append({"tool": "edit", "args": {"path": "src/main.rs", "old_string": "foo", "new_string": "bar"}})
            elif t == "grep":
                tool_calls.append({"tool": "grep", "args": {"pattern": "TODO", "path": "."}})
            elif t == "write_file":
                tool_calls.append({"tool": "write_file", "args": {"path": "SUMMARY.md", "content": "# Resumen\n..."}})
            elif t == "list_dir":
                tool_calls.append({"tool": "list_dir", "args": {"path": "src/"}})
            elif t == "run_command":
                tool_calls.append({"tool": "run_command", "args": {"command": "cargo test", "sandbox": True}})
            elif t == "replace_lines":
                tool_calls.append({"tool": "replace_lines", "args": {"path": "src/main.rs", "start_line": 10, "end_line": 10, "new_content": "expect(\"msg\")"}})
            elif t == "todo":
                tool_calls.append({"tool": "todo", "args": {"action": "set", "items": ["leer", "fix", "test"]}})
        
        completion = json.dumps({"tool_calls": tool_calls}, ensure_ascii=False)
        examples.append({
            "prompt": f"Usuario: {prompt_text}\nAsistente: ",
            "completion": completion
        })
    return examples

def generate_negative_examples(n=100):
    """Ejemplos negativos: queries que NO requieren tools o son ambiguas."""
    negatives = [
        "hola, ¿cómo estás?",
        "explícame qué es un árbol binario",
        "gracias por la ayuda",
        "¿qué tiempo hace hoy?",
        "cuéntame un chiste",
        "¿cuál es la capital de Francia?",
        "dame un consejo de programación genérico",
    ]
    examples = []
    for _ in range(n):
        prompt_text = random.choice(negatives)
        completion = json.dumps({"tool_calls": [], "response": "Esta consulta no requiere herramientas. Puedo responder directamente."}, ensure_ascii=False)
        examples.append({
            "prompt": f"Usuario: {prompt_text}\nAsistente: ",
            "completion": completion
        })
    return examples

def main():
    out_dir = Path("data/toolcall")
    out_dir.mkdir(parents=True, exist_ok=True)
    
    all_examples = []
    
    # Single-tool examples (balanceado por categoría)
    for tool in LAI_TOOLS:
        n = 30 if tool["category"] in ["lectura", "escritura", "edición"] else 20
        all_examples.extend(generate_single_tool_examples(tool, n))
    
    # Multi-tool examples
    all_examples.extend(generate_multi_tool_examples(300))
    
    # Negative examples
    all_examples.extend(generate_negative_examples(200))
    
    # Shuffle
    random.seed(42)
    random.shuffle(all_examples)
    
    # Split train/val/test
    total = len(all_examples)
    train_end = int(total * 0.8)
    val_end = int(total * 0.9)
    
    train = all_examples[:train_end]
    val = all_examples[train_end:val_end]
    test = all_examples[val_end:]
    
    # Save
    for split_name, split_data in [("train", train), ("val", val), ("test", test)]:
        out_path = out_dir / f"{split_name}.jsonl"
        with out_path.open("w", encoding="utf-8") as f:
            for ex in split_data:
                f.write(json.dumps(ex, ensure_ascii=False) + "\n")
        print(f"{split_name}: {len(split_data)} ejemplos → {out_path}")
    
    # También guardar combined para train_lora.py que espera train.jsonl
    combined_path = out_dir / "train.jsonl"
    with combined_path.open("w", encoding="utf-8") as f:
        for ex in train:
            f.write(json.dumps(ex, ensure_ascii=False) + "\n")
    print(f"Combined train: {len(train)} → {combined_path}")
    
    print(f"\nTotal: {total} ejemplos")
    print(f"Distribución single/multi/neg: {sum(1 for t in LAI_TOOLS for _ in range(20))} / 300 / 200")

if __name__ == "__main__":
    main()
