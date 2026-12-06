#!/usr/bin/env python3
"""
Prepare specialist training datasets from target repositories.

Extracts code patterns, common tasks, and repository-specific conventions
from Django, SciPy, SymPy, and PyData (pandas/numpy) repositories.
Outputs JSONL format compatible with llama-finetune.
"""

import os
import json
import subprocess
import tempfile
import shutil
from pathlib import Path
from typing import List, Dict, Any
import argparse

# Repository configurations
REPOS = {
    "django": {
        "url": "https://github.com/django/django.git",
        "branch": "stable/5.0.x",
        "patterns": ["*.py"],
        "exclude_dirs": ["tests", "docs", ".git", "__pycache__", "build", "dist", "*.egg-info"],
        "focus_areas": ["orm", "views", "forms", "middleware", "auth", "admin", "db"],
    },
    "scipy": {
        "url": "https://github.com/scipy/scipy.git",
        "branch": "main",
        "patterns": ["*.py", "*.pyx", "*.pxd"],
        "exclude_dirs": ["tests", "doc", ".git", "__pycache__", "build", "dist", "*.egg-info", ".github"],
        "focus_areas": ["optimize", "signal", "stats", "interpolate", "linalg", "sparse", "fft", "special"],
    },
    "sympy": {
        "url": "https://github.com/sympy/sympy.git",
        "branch": "master",
        "patterns": ["*.py"],
        "exclude_dirs": ["tests", "doc", ".git", "__pycache__", "build", "dist", "*.egg-info", "examples", "benchmarks"],
        "focus_areas": ["core", "simplify", "solvers", "calculus", "algebra", "functions", "series", "matrices"],
    },
    "pandas": {
        "url": "https://github.com/pandas-dev/pandas.git",
        "branch": "main",
        "patterns": ["*.py", "*.pyx"],
        "exclude_dirs": ["tests", "doc", ".git", "__pycache__", "build", "dist", "*.egg-info", "pandas/_libs"],
        "focus_areas": ["core", "io", "plotting", "tseries", "arrays", "dtypes", "indexing", "reshape"],
    },
    "numpy": {
        "url": "https://github.com/numpy/numpy.git",
        "branch": "main",
        "patterns": ["*.py", "*.pyx", "*.pxd"],
        "exclude_dirs": ["tests", "doc", ".git", "__pycache__", "build", "dist", "*.egg-info", "numpy/_core/tests"],
        "focus_areas": ["core", "linalg", "fft", "random", "polynomial", "fft", "lib"],
    },
}

# Training sample templates for different task types
TASK_TEMPLATES = [
    {
        "type": "code_completion",
        "prompt_template": "Complete the following {language} code:\n\n```{language}\n{context}\n```",
    },
    {
        "type": "function_implementation",
        "prompt_template": "Implement a {language} function that {description}:\n\n```{language}\n{signature}\n```",
    },
    {
        "type": "bug_fix",
        "prompt_template": "Fix the bug in this {language} code:\n\n```{language}\n{buggy_code}\n```\n\nError: {error_message}",
    },
    {
        "type": "refactoring",
        "prompt_template": "Refactor this {language} code to improve {goal}:\n\n```{language}\n{code}\n```",
    },
    {
        "type": "explanation",
        "prompt_template": "Explain what this {language} code does:\n\n```{language}\n{code}\n```",
    },
]

def should_exclude(path: Path, exclude_dirs: List[str]) -> bool:
    """Check if a path should be excluded based on exclude patterns."""
    parts = path.parts
    for exclude in exclude_dirs:
        if exclude in parts:
            return True
        # Handle glob patterns
        if '*' in exclude:
            import fnmatch
            if any(fnmatch.fnmatch(part, exclude) for part in parts):
                return True
    return False

def extract_functions_and_classes(file_path: Path) -> List[Dict[str, Any]]:
    """Extract function and class definitions from a Python file."""
    import ast
    
    try:
        content = file_path.read_text(encoding='utf-8')
        tree = ast.parse(content)
    except Exception:
        return []
    
    results = []
    
    for node in ast.walk(tree):
        if isinstance(node, ast.FunctionDef):
            # Get function signature
            args = []
            for arg in node.args.args:
                arg_str = arg.arg
                if arg.annotation:
                    arg_str += f": {ast.unparse(arg.annotation)}"
                args.append(arg_str)
            
            # Get return type
            returns = ""
            if node.returns:
                returns = f" -> {ast.unparse(node.returns)}"
            
            signature = f"def {node.name}({', '.join(args)}){returns}"
            
            # Get docstring
            docstring = ast.get_docstring(node) or ""
            
            # Get body (first few lines)
            body_lines = []
            for stmt in node.body[:5]:
                try:
                    body_lines.append(ast.unparse(stmt))
                except Exception:
                    pass
            body = "\n    ".join(body_lines) if body_lines else "    ..."
            
            results.append({
                "type": "function",
                "name": node.name,
                "signature": signature,
                "docstring": docstring,
                "body_preview": body,
                "line_start": node.lineno,
                "line_end": node.end_lineno,
            })
        
        elif isinstance(node, ast.ClassDef):
            # Get class definition
            bases = [ast.unparse(base) for base in node.bases] if node.bases else []
            class_def = f"class {node.name}"
            if bases:
                class_def += f"({', '.join(bases)})"
            
            # Get methods
            methods = []
            for item in node.body:
                if isinstance(item, ast.FunctionDef):
                    methods.append(item.name)
            
            docstring = ast.get_docstring(node) or ""
            
            results.append({
                "type": "class",
                "name": node.name,
                "signature": class_def,
                "bases": bases,
                "methods": methods,
                "docstring": docstring,
                "line_start": node.lineno,
                "line_end": node.end_lineno,
            })
    
    return results

def generate_training_samples(
    repo_name: str,
    repo_path: Path,
    focus_areas: List[str],
    max_samples: int = 5000
) -> List[Dict[str, Any]]:
    """Generate training samples from a repository."""
    samples = []
    
    # Find all Python files
    py_files = []
    for pattern in ["*.py", "*.pyx", "*.pxd"]:
        py_files.extend(repo_path.rglob(pattern))
    
    # Filter by focus areas and exclude dirs
    filtered_files = []
    for f in py_files:
        rel = f.relative_to(repo_path)
        if any(focus in str(rel) for focus in focus_areas):
            # Check exclude dirs
            if not any(part.startswith('.') or part in ['tests', 'test', 'doc', 'docs', 'examples', 'benchmarks', 'build', 'dist'] for part in rel.parts):
                filtered_files.append(f)
    
    # Extract code elements
    all_elements = []
    for f in filtered_files[:200]:  # Limit files for speed
        try:
            elements = extract_functions_and_classes(f)
            for elem in elements:
                elem['file'] = str(f.relative_to(repo_path))
                all_elements.append(elem)
        except Exception:
            pass
    
    # Generate samples from extracted elements
    import random
    random.shuffle(all_elements)
    
    for elem in all_elements[:max_samples]:
        # Code completion sample
        if elem['type'] == 'function' and elem['body_preview']:
            context_lines = elem['body_preview'].split('\n')
            if len(context_lines) > 2:
                # Use first half as context, second as completion
                split_idx = len(context_lines) // 2
                context = '\n    '.join(context_lines[:split_idx])
                completion = '\n    '.join(context_lines[split_idx:])
                
                samples.append({
                    "prompt": f"Complete the following Python code:\n\n```python\n{context}\n    ",
                    "completion": f"\n    {completion}",
                    "metadata": {
                        "repo": repo_name,
                        "type": "code_completion",
                        "function": elem['name'],
                        "file": elem['file'],
                    }
                })
        
        # Function implementation sample
        if elem['type'] == 'function' and elem['docstring']:
            # Create a task from docstring
            task_desc = elem['docstring'][:200]
            samples.append({
                "prompt": f"Implement a Python function that {task_desc}:\n\n```python\n{elem['signature']}\n```",
                "completion": elem['body_preview'] if elem['body_preview'] else "    pass",
                "metadata": {
                    "repo": repo_name,
                    "type": "function_implementation",
                    "function": elem['name'],
                    "file": elem['file'],
                }
            })
        
        # Explanation sample
        if elem['type'] in ['function', 'class'] and elem['docstring']:
            samples.append({
                "prompt": f"Explain what this Python {elem['type']} does:\n\n```python\n{elem['signature']}\n    {elem['docstring'][:300]}\n```",
                "completion": f"This {elem['type']} {elem['docstring'][:500]}",
                "metadata": {
                    "repo": repo_name,
                    "type": "explanation",
                    "name": elem['name'],
                    "file": elem['file'],
                }
            })
    
    return samples[:max_samples]

def clone_repo(repo_config: Dict, target_dir: Path) -> bool:
    """Clone a repository if not already present."""
    repo_name = repo_config['name'] if 'name' in repo_config else list(REPOS.keys())[0]
    
    # Find the repo config
    for name, config in REPOS.items():
        if name == repo_name or config.get('url') == repo_config.get('url'):
            repo_config = config
            break
    
    target_path = target_dir / repo_name
    
    if target_path.exists():
        print(f"Repository {repo_name} already exists at {target_path}")
        # Try to update
        try:
            subprocess.run(['git', 'fetch', 'origin'], cwd=target_path, check=True, capture_output=True)
            subprocess.run(['git', 'checkout', repo_config['branch']], cwd=target_path, check=True, capture_output=True)
            subprocess.run(['git', 'pull', 'origin', repo_config['branch']], cwd=target_path, check=True, capture_output=True)
            return True
        except subprocess.CalledProcessError:
            print(f"Failed to update {repo_name}, using existing version")
            return True
    
    print(f"Cloning {repo_name} from {repo_config['url']}...")
    try:
        subprocess.run([
            'git', 'clone', '--depth', '1', '--branch', repo_config['branch'],
            repo_config['url'], str(target_path)
        ], check=True, capture_output=True, timeout=300)
        return True
    except subprocess.CalledProcessError as e:
        print(f"Failed to clone {repo_name}: {e}")
        return False
    except subprocess.TimeoutExpired:
        print(f"Timeout cloning {repo_name}")
        return False

def main():
    parser = argparse.ArgumentParser(description="Prepare specialist training datasets")
    parser.add_argument('--output-dir', default='/home/kubuntu/lai/datasets', help='Output directory')
    parser.add_argument('--repos', nargs='+', choices=list(REPOS.keys()), default=list(REPOS.keys()), help='Repositories to process')
    parser.add_argument('--max-samples', type=int, default=3000, help='Max samples per repo')
    parser.add_argument('--skip-clone', action='store_true', help='Skip cloning, use existing repos')
    parser.add_argument('--cache-dir', default='/tmp/lai_repos', help='Cache directory for cloned repos')
    
    args = parser.parse_args()
    
    output_dir = Path(args.output_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    
    cache_dir = Path(args.cache_dir)
    cache_dir.mkdir(parents=True, exist_ok=True)
    
    all_samples = []
    
    for repo_name in args.repos:
        if repo_name not in REPOS:
            print(f"Unknown repo: {repo_name}")
            continue
        
        repo_config = REPOS[repo_name].copy()
        repo_config['name'] = repo_name
        
        print(f"\n{'='*60}")
        print(f"Processing {repo_name}...")
        print(f"{'='*60}")
        
        # Clone or update repo
        if not args.skip_clone:
            success = clone_repo(repo_config, cache_dir)
            if not success:
                print(f"Skipping {repo_name} due to clone failure")
                continue
        
        repo_path = cache_dir / repo_name
        if not repo_path.exists():
            print(f"Repo path not found: {repo_path}")
            continue
        
        # Generate samples
        print(f"Generating training samples for {repo_name}...")
        samples = generate_training_samples(
            repo_name=repo_name,
            repo_path=repo_path,
            focus_areas=repo_config['focus_areas'],
            max_samples=args.max_samples
        )
        
        print(f"Generated {len(samples)} samples for {repo_name}")
        
        # Save repo-specific dataset
        repo_output = output_dir / f"{repo_name}_train.jsonl"
        with open(repo_output, 'w') as f:
            for sample in samples:
                f.write(json.dumps(sample) + '\n')
        print(f"Saved to {repo_output}")
        
        all_samples.extend(samples)
    
    # Save combined dataset
    combined_output = output_dir / "combined_train.jsonl"
    with open(combined_output, 'w') as f:
        for sample in all_samples:
            f.write(json.dumps(sample) + '\n')
    
    print(f"\n{'='*60}")
    print(f"Total samples: {len(all_samples)}")
    print(f"Combined dataset saved to {combined_output}")
    
    # Also create a version in the format expected by llama-finetune (plain text)
    # For llama-finetune, we need plain text with samples separated by newlines
    text_output = output_dir / "combined_finetune.txt"
    with open(text_output, 'w') as f:
        for sample in all_samples:
            # Combine prompt and completion as single training text
            text = sample['prompt'] + "\n" + sample['completion'] + "\n"
            f.write(text)
    
    print(f"Finetune text format saved to {text_output}")

if __name__ == '__main__':
    main()