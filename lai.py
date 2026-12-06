#!/usr/bin/env python3
"""
lai - Local AI Code Assistant
A comprehensive CLI tool for reviewing, repairing, and improving any code project
using local LLMs (Qwen3-8B via llama.cpp)
"""

import argparse
import fnmatch
import glob
import http.server
import ipaddress
import json
import os
import re
import shutil
import subprocess
import sys
import time
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Generator, List, Optional
from urllib.parse import urlparse

import httpx

# Make sibling modules importable no matter where the CLI is launched from.
# Console-script installs run with sys.path[0] set to the bin directory, so
# `lai` used to fail with ModuleNotFoundError outside the repo checkout.
_THIS_DIR = Path(__file__).resolve().parent
for _path in (_THIS_DIR, _THIS_DIR / "scripts"):
    if str(_path) not in sys.path:
        sys.path.insert(0, str(_path))

from code_completion import get_completer  # noqa: E402, I001
from lai_agents import get_orchestrator  # noqa: E402
from lai_automode import AutoMode  # noqa: E402
from lai_tools import ToolRegistry  # noqa: E402
from rag_local import get_rag  # noqa: E402
from deguro import DiscoveredModel  # noqa: E402


LOCAL_HOSTS = {"localhost", "127.0.0.1", "::1", "0.0.0.0"}


def analyze_project_context(project_path: str = None) -> str:
    """Analyze the project and return context including README, AGENTS.md, structure, etc."""
    if project_path is None:
        project_path = os.getcwd()
    
    project_path = os.path.abspath(project_path)
    context_parts = []
    
    context_parts.append(f"=== PROJECT CONTEXT: {os.path.basename(project_path)} ===")
    context_parts.append(f"Path: {project_path}")
    context_parts.append("")
    
    # Read README files
    readme_files = ["README.md", "README.txt", "README.rst", "readme.md", "readme.txt"]
    for readme in readme_files:
        readme_path = os.path.join(project_path, readme)
        if os.path.exists(readme_path):
            try:
                with open(readme_path, "r", encoding="utf-8", errors="ignore") as f:
                    content = f.read()[:5000]  # Limit to 5000 chars
                context_parts.append(f"=== {readme} ===")
                context_parts.append(content)
                context_parts.append("")
                break  # Only read the first README found
            except Exception:
                pass
    
    # Read AGENTS.md if exists
    agents_path = os.path.join(project_path, "AGENTS.md")
    if os.path.exists(agents_path):
        try:
            with open(agents_path, "r", encoding="utf-8", errors="ignore") as f:
                content = f.read()[:5000]
            context_parts.append("=== AGENTS.md ===")
            context_parts.append(content)
            context_parts.append("")
        except Exception:
            pass
    
    # Read CLAUDE.md if exists (for Claude Code compatibility)
    claude_path = os.path.join(project_path, "CLAUDE.md")
    if os.path.exists(claude_path):
        try:
            with open(claude_path, "r", encoding="utf-8", errors="ignore") as f:
                content = f.read()[:5000]
            context_parts.append("=== CLAUDE.md ===")
            context_parts.append(content)
            context_parts.append("")
        except Exception:
            pass
    
    # Get project structure (key files)
    key_files = [
        "pyproject.toml", "setup.py", "setup.cfg", "requirements.txt",
        "Cargo.toml", "go.mod", "package.json", "pom.xml",
        "Dockerfile", "docker-compose.yml", "docker-compose.yaml",
        "Makefile", "makefile",
        ".gitignore", ".env.example",
    ]
    
    context_parts.append("=== KEY PROJECT FILES ===")
    for kf in key_files:
        kf_path = os.path.join(project_path, kf)
        if os.path.exists(kf_path):
            try:
                with open(kf_path, "r", encoding="utf-8", errors="ignore") as f:
                    content = f.read()[:2000]
                context_parts.append(f"--- {kf} ---")
                context_parts.append(content)
                context_parts.append("")
            except Exception:
                pass
    
    # Get directory structure (top level)
    context_parts.append("=== PROJECT STRUCTURE (top level) ===")
    try:
        entries = sorted(os.listdir(project_path))
        for entry in entries:
            if entry.startswith("."):
                continue
            full = os.path.join(project_path, entry)
            if os.path.isdir(full):
                # Count Python files in directory
                py_count = 0
                for root, dirs, files in os.walk(full):
                    dirs[:] = [
                        d
                        for d in dirs
                        if not d.startswith(".")
                        and d not in ("__pycache__", "node_modules", ".git", "venv", "env", ".venv")
                    ]
                    for f in files:
                        if f.endswith(".py"):
                            py_count += 1
                context_parts.append(f"📁 {entry}/ ({py_count} .py files)")
            else:
                context_parts.append(f"📄 {entry}")
    except Exception:
        context_parts.append("Could not read directory structure")

    context_parts.append("")
    context_parts.append("=== END PROJECT CONTEXT ===")

    return "\n".join(context_parts)


def get_version() -> str:
    """Read version from pyproject.toml (single source of truth)."""
    try:
        import tomllib
    except ImportError:
        import tomli as tomllib
    pyproject = Path(__file__).parent / "pyproject.toml"
    if pyproject.exists():
        with open(pyproject, "rb") as f:
            data = tomllib.load(f)
            return data.get("project", {}).get("version", "0.0.0")
    return "0.0.0"


def is_local_url(base_url: str) -> bool:
    """Return True only for loopback/private hosts.

    Rule 4: anything generated by LAI must be produced by a local model.
    This guard prevents accidental use of a public OpenAI-compatible endpoint.
    """
    if not isinstance(base_url, str) or not base_url:
        return False
    try:
        host = (urlparse(base_url).hostname or "").strip().lower()
    except ValueError:
        return False
    if not host:
        return False
    if host in LOCAL_HOSTS or host.endswith(".local"):
        return True
    try:
        ip = ipaddress.ip_address(host)
    except ValueError:
        return False
    return ip.is_loopback or ip.is_private


# ============================================================================
# GLOBAL STATE & CONFIGURATION
# ============================================================================

SERVICES = {
    "llama.cpp": {
        "port": 8080,
        "health_path": "/health",
        "script": "/home/kubuntu/llama.cpp-bin/llama-b12567/llama-server",
        "args": None,
        "cwd": None,
        "running": False,
    },
    "gateway": {
        "port": 8081,
        "health_path": "/health",
        "script": "/home/kubuntu/curso-ia/modelo-local/gateway-go/gateway",
        "args": [],
        "cwd": "/home/kubuntu/curso-ia/modelo-local/gateway-go",
        "running": False,
    },
    "ollama": {
        "port": 11434,
        "health_path": "/api/tags",
        "script": "/usr/bin/ollama",
        "args": ["serve"],
        "cwd": None,
        "running": False,
    },
}

MODEL = "qwen3-8b"
BASE_URL = "http://localhost:8080/v1"
TEMP = 0.7
MAX_TOKENS = 4096
STREAM = True
THINKING = True
TOOLS_ENABLED = True
AUTO_MODE = False
YOLO = False
VERBOSE = 0
QUIET = False

# ============================================================================
# SERVICE MANAGEMENT
# ============================================================================


def check_service(port: int, health_path: str = "/health") -> bool:
    """Check a local service using its real health endpoint.

    Ollama exposes /api/tags, not /health. A TCP fallback keeps `lai status`
    useful for other local servers that do not implement a health route.
    """
    try:
        response = httpx.get(f"http://127.0.0.1:{port}{health_path}", timeout=1)
        if response.status_code == 200:
            return True
    except Exception:
        # Fixed: was bare pass
        pass
    try:
        import socket

        with socket.create_connection(("127.0.0.1", port), timeout=0.5):
            return True
    except OSError:
        return False


def start_service(name: str):
    """Start a local service if it is not already running."""
    if name not in SERVICES:
        return False

    service = SERVICES[name]
    port = service["port"]
    health_path = service.get("health_path", "/health")
    if service.get("running") or check_service(port, health_path):
        service["running"] = True
        return True

    script = service.get("script")
    if not script or not os.path.exists(script):
        print(f"No executable found for {name}: {script}")
        return False

    if name == "llama.cpp":
        model = os.environ.get("LAI_LLAMA_MODEL", "").strip()
        if not model or not os.path.isfile(model):
            print("llama.cpp is not running.")
            print("Set LAI_LLAMA_MODEL=/path/to/model.gguf to allow `lai start` to launch it.")
            return False
        args = [
            "--host",
            "127.0.0.1",
            "--port",
            str(port),
            "-m",
            model,
            "-c",
            os.environ.get("LAI_CONTEXT", "32768"),
            "-ngl",
            os.environ.get("LAI_NGL", "99"),
            "--reasoning-format",
            "none",
        ]
    else:
        args = list(service.get("args") or [])

    print(f"Starting {name} on port {port}...")
    try:
        subprocess.Popen(
            [script] + args,
            cwd=service.get("cwd"),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        for _ in range(20):
            time.sleep(0.5)
            if check_service(port, health_path):
                service["running"] = True
                print(f"{name} started successfully on port {port}")
                return True
        print(f"Failed to start {name} (port {port}). Check its logs.")
        return False
    except Exception as e:
        print(f"Error starting {name}: {e}")
        return False


def check_services():
    """Check all services status."""
    for name, service in SERVICES.items():
        service["running"] = check_service(service["port"], service.get("health_path", "/health"))
    return SERVICES


def get_stopped_services() -> list[str]:
    """Return the names of services that are not running."""
    check_services()
    return [name for name, service in SERVICES.items() if not service["running"]]


def prompt_start_stopped_services() -> dict[str, bool]:
    """Detect stopped services and ask the user whether to start each one.

    Returns a dict mapping service name -> True if started, False if skipped/unavailable.
    """
    stopped = get_stopped_services()
    if not stopped:
        return {}

    results: dict[str, bool] = {}
    for name in stopped:
        service = SERVICES[name]
        script = service.get("script")
        can_start = bool(script and os.path.exists(script))

        print(f"⚠️  Servicio '{name}' está APAGADO (puerto {service['port']}).")
        if not can_start:
            print(f"   No se encontró ejecutable para iniciarlo: {script}")
            results[name] = False
            continue

        if name == "llama.cpp":
            model = os.environ.get("LAI_LLAMA_MODEL", "").strip()
            if not model or not os.path.isfile(model):
                print("   Para iniciarlo, define LAI_LLAMA_MODEL=/path/to/model.gguf")
                results[name] = False
                continue

        try:
            resp = input(f"   ¿Iniciar '{name}' ahora? [s/N]: ").strip().lower()
        except (EOFError, KeyboardInterrupt):
            print("   Operación cancelada por el usuario.")
            results[name] = False
            continue

        if resp in ("s", "si", "sí", "y", "yes"):
            results[name] = start_service(name)
        else:
            print(f"   '{name}' permanecerá apagado.")
            results[name] = False

    return results


def auto_start_services(interactive: bool = True) -> dict[str, bool]:
    """Auto-start all configured services if not running.

    When interactive=True, asks the user before starting each stopped service.
    Returns a dict mapping service name -> True if started, False if skipped.
    """
    check_services()
    all_running = all(service["running"] for service in SERVICES.values())
    if all_running:
        print("Todos los servicios locales están en ejecución.")
        return {}

    if interactive:
        print("Se detectaron servicios detenidos.")
        return prompt_start_stopped_services()

    print("Checking and starting local services...")
    results: dict[str, bool] = {}
    for name, service in SERVICES.items():
        health_path = service.get("health_path", "/health")
        if check_service(service["port"], health_path):
            service["running"] = True
            print(f'{name} already running on port {service["port"]}')
            results[name] = True
        else:
            results[name] = start_service(name)
    return results
    return check_services()


# ============================================================================
# TOOL REGISTRY
# ============================================================================


class Message:
    role: str
    content: str
    tool_calls: Optional[List[Dict]] = None
    tool_call_id: Optional[str] = None


@dataclass
class Session:
    id: str
    messages: List[Dict] = field(default_factory=list)
    created_at: float = field(default_factory=time.time)
    updated_at: float = field(default_factory=time.time)


class SessionManager:
    def __init__(self, history_dir: str = None):
        if history_dir is None:
            history_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sessions")
        self.history_dir = history_dir
        os.makedirs(history_dir, exist_ok=True)

    def create_session(self, session_id: Optional[str] = None) -> str:
        if session_id is None:
            session_id = str(uuid.uuid4())
        session_path = os.path.join(self.history_dir, f"{session_id}.json")
        if not os.path.exists(session_path):
            self._save_session(session_id, [])
        return session_id

    def get_session(self, session_id: str) -> List[Dict]:
        session_path = os.path.join(self.history_dir, f"{session_id}.json")
        if os.path.exists(session_path):
            with open(session_path, "r", encoding="utf-8") as f:
                return json.load(f)
        return []

    def save_session(self, session_id: str, messages: List[Dict]):
        self._save_session(session_id, messages)

    def _save_session(self, session_id: str, messages: List[Dict]):
        session_path = os.path.join(self.history_dir, f"{session_id}.json")
        with open(session_path, "w", encoding="utf-8") as f:
            json.dump(messages, f, indent=2, ensure_ascii=False)

    def list_sessions(self) -> List[str]:
        if not os.path.exists(self.history_dir):
            return []
        return [f.replace(".json", "") for f in os.listdir(self.history_dir) if f.endswith(".json")]

    def delete_session(self, session_id: str):
        session_path = os.path.join(self.history_dir, f"{session_id}.json")
        if os.path.exists(session_path):
            os.remove(session_path)


# ============================================================================
# THINKING MANAGEMENT
# ============================================================================


@dataclass
class ThinkingBlock:
    content: str
    start_time: float
    end_time: Optional[float] = None
    tokens: int = 0


class ThinkingManager:
    def __init__(self, enabled: bool = True):
        self.enabled = enabled
        self.thinking_blocks: List[ThinkingBlock] = []

    def extract_reasoning(self, content: str) -> tuple[str, str]:
        """Extract reasoning content from model response."""
        if not self.enabled:
            return "", content

        patterns = [
            r"<thinking>\s*(.*?)\s*</thinking>",  # Qwen3 standard
            r"questions\s*(.*?)\s*回答",  # DeepSeek style (questions...回答)
            r"questions\s*(.*?)\s*</thinking>",  # questions... with </thinking>
            r"think\s*(.*?)\s*</thinking>",  # think... with </thinking>
            r"\|begin_thinking\|(.*?)\|end_thinking\|",  # Some models
        ]

        for pattern in patterns:
            matches = list(re.finditer(pattern, content, re.DOTALL))
            if matches:
                match = matches[-1]
                thinking = match.group(1).strip()
                clean_content = re.sub(pattern, "", content, flags=re.DOTALL).strip()

                block = ThinkingBlock(
                    content=thinking,
                    start_time=time.time() - 1,
                    end_time=time.time(),
                    tokens=len(thinking) // 4,
                )
                self.thinking_blocks.append(block)
                return thinking, clean_content

        return "", content

    def format_thinking_for_display(self, thinking: str, content: str) -> str:
        if self.enabled and thinking:
            return f"\033[93m<thinking>\n{thinking}\n</thinking>\033[0m\n\n{content}"
        return content

    def get_thinking_summary(self) -> Dict[str, Any]:
        total_tokens = sum(b.tokens for b in self.thinking_blocks)
        return {
            "blocks": len(self.thinking_blocks),
            "total_tokens": total_tokens,
            "blocks_detail": [
                {"tokens": b.tokens, "preview": b.content[:100]} for b in self.thinking_blocks
            ],
        }

    def clear(self):
        self.thinking_blocks.clear()


# ============================================================================
# AUTO MODE
# ============================================================================


# ============================================================================
# MAIN LAI CLASS
# ============================================================================


class LAI:
    def __init__(
        self,
        model: str = "qwen3-8b",
        base_url: str = "http://localhost:8080/v1",
        api_key: Optional[str] = None,
        allow_remote: bool = False,
    ):
        self.model = model
        self.base_url = base_url
        self.api_key = api_key
        self.allow_remote = allow_remote
        self.yolo = False
        self.harness = None
        self.thinking = True
        self.stream = True
        self.tools = ToolRegistry()
        self.auto_mode = None
        self.session_manager = SessionManager()
        self.current_session_id: Optional[str] = None
        self.thinking_manager = ThinkingManager()
        self.conversation_history: List[Dict] = []
        self.last_error: Optional[str] = None
        self.temp: float = 0.7
        self.max_tokens: int = 4096
        self.history_max_tokens: int = 12000  # ~48000 chars / 4
        self.lang: str = "es"
        # --- Ahorro: costo estimado, token budget y fallback ---
        self.token_budget: int = 50000  # tokens máximos por sesión
        self.total_prompt_tokens: int = 0
        self.total_completion_tokens: int = 0
        self.estimated_cost_usd: float = 0.0
        self.request_count: int = 0
        self.rate_limit_per_min: int = 60
        self.fallback_url: Optional[str] = "http://localhost:11434/v1"
        self._request_timestamps: List[float] = []

    def _trim_history(self) -> None:
        """Trim conversation history to stay within token budget.

        Keeps the most recent messages, removing oldest first.
        Uses rough token estimation: ~4 chars per token.
        """
        if not self.conversation_history:
            return

        total_tokens = 0
        for msg in self.conversation_history:
            content = msg.get("content", "")
            total_tokens += len(content) // 4

        if total_tokens <= self.history_max_tokens:
            return

        # Remove oldest messages (but keep system messages if possible)
        while total_tokens > self.history_max_tokens and len(self.conversation_history) > 1:
            removed = self.conversation_history.pop(0)
            content = removed.get("content", "")
            total_tokens -= len(content) // 4

    # --- Ahorro: token budget, costo estimado, rate limiting, fallback ---
    def _enforce_token_budget(self, estimated_prompt_tokens: int) -> bool:
        """Retorna False si el prompt excede el token budget de la sesión."""
        projected = self.total_prompt_tokens + estimated_prompt_tokens
        return projected <= self.token_budget

    def _estimate_and_track_cost(self, prompt_tokens: int, completion_tokens: int) -> None:
        """Acumula tokens y estima costo en USD (referencia: precios cloud locales-equivalentes).

        Precios aproximados (entrada/salida por 1M tokens, modelo Qwen-8B clase):
        - Local (llama.cpp): $0.00 (costo real es electricidad/hardware)
        - Cloud equivalente:  $0.35 / $1.00  (referencia de ahorro)
        """
        self.total_prompt_tokens += prompt_tokens
        self.total_completion_tokens += completion_tokens
        # Costo cloud equivalente ahorrado al usar modelo local
        saved = (prompt_tokens * 0.35 + completion_tokens * 1.00) / 1_000_000
        self.estimated_cost_usd += saved

    def _check_rate_limit(self) -> bool:
        """Retorna False si se excede el rate limit por minuto."""
        now = time.time()
        # Mantener solo timestamps del último minuto
        self._request_timestamps = [t for t in self._request_timestamps if now - t < 60.0]
        if len(self._request_timestamps) >= self.rate_limit_per_min:
            return False
        self._request_timestamps.append(now)
        return True

    def _get_active_url(self) -> str:
        """Retorna la URL activa, con fallback a ollama si está configurado."""
        return self.base_url

    def get_cost_summary(self) -> Dict:
        """Retorna un resumen de ahorro y costo estimado de la sesión."""
        total_tokens = self.total_prompt_tokens + self.total_completion_tokens
        return {
            "requests": self.request_count,
            "prompt_tokens": self.total_prompt_tokens,
            "completion_tokens": self.total_completion_tokens,
            "total_tokens": total_tokens,
            "token_budget": self.token_budget,
            "budget_used_pct": (
                round((total_tokens / self.token_budget) * 100, 1) if self.token_budget else 0.0
            ),
            "estimated_cost_usd": round(self.estimated_cost_usd, 4),
            "estimated_cost_saved_usd": round(self.estimated_cost_usd, 4),
            "rate_limit_per_min": self.rate_limit_per_min,
            "lang": self.lang,
        }

    async def _chat(
        self,
        prompt: str,
        stream: bool = True,
        thinking: bool = True,
        temp: float = 0.7,
        max_tokens: int = 4096,
    ) -> str:
        """Chat with the model with proper streaming support."""
        try:
            if thinking:
                prompt = f"<thinking>\n{prompt}\n</thinking>\n\nProvide the solution."

            headers = {}
            if self.api_key:
                headers["Authorization"] = f"Bearer {self.api_key}"

            async with httpx.AsyncClient(timeout=120, headers=headers) as client:
                payload = {
                    "model": self.model,
                    "messages": [{"role": "user", "content": prompt}],
                    "max_tokens": max_tokens,
                    "temperature": temp,
                    "stream": stream,
                }

                if stream:
                    content_buffer = []
                    async with client.stream(
                        "POST", f"{self.base_url}/chat/completions", json=payload
                    ) as resp:
                        async for line in resp.aiter_lines():
                            if line.startswith("data: "):
                                data = line[6:]
                                if data.strip() == "[DONE]":
                                    break
                                try:
                                    data = json.loads(data)
                                    content = (
                                        data.get("choices", [{}])[0]
                                        .get("delta", {})
                                        .get("content", "")
                                    )
                                    if content:
                                        print(content, end="", flush=True)
                                        content_buffer.append(content)
                                except Exception:
                                    # Fixed: was bare pass
                                    pass
                        print()
                        return "".join(content_buffer)
                else:
                    resp = await client.post(
                        f"{self.base_url}/chat/completions", json=payload, timeout=120
                    )
                    data = resp.json()
                    message = data.get("choices", [{}])[0].get("message", {})
                    content = message.get("content", "") or ""
                    if not content:
                        content = message.get("reasoning_content", "") or ""
                    return content
        except Exception as e:
            return f"Error: {e}"

    def chat(
        self,
        prompt: str,
        stream: bool = True,
        thinking: bool = True,
        temp: float = 0.7,
        max_tokens: int = 4096,
    ) -> str:
        """Chat with the model using conversation history.

        Delegates to chat_messages() for native tool calling and reasoning support.
        Handles conversation history trimming and streaming display.
        """
        # Rule 4: LAI output must always be generated by a local model.
        # Allow remote endpoints only if --allow-remote is set.
        if not is_local_url(self.base_url) and not self.allow_remote:
            message = (
                "Error: LAI requires a local model endpoint (Rule 4). "
                f"Refusing non-local base_url: {self.base_url}. "
                "Use --allow-remote to bypass (not recommended for production)."
            )
            print(message, file=sys.stderr)
            return message

        # Ahorro: rate limiting local
        if not self._check_rate_limit():
            return f"Error: Rate limit excedido (máx. {self.rate_limit_per_min} req/min). Espera e intenta de nuevo."

        # Ahorro: token budget enforcement
        estimated_prompt_tokens = len(prompt) // 4
        if not self._enforce_token_budget(estimated_prompt_tokens):
            return (
                f"Error: Token budget excedido ({self.total_prompt_tokens}/"
                f"{self.token_budget} tokens). Limpia el historial o reduce el contexto."
            )

        # Trim history before adding new message
        self._trim_history()

        # Add user message to history
        self.conversation_history.append({"role": "user", "content": prompt})

        try:
            # Prepare messages with history
            messages = self._ensure_system_prompt(self.conversation_history.copy())

            # Get tool schemas for native tool calling
            tool_schemas = self.tools.get_tools_schema()

            if stream:
                # Streaming: print chunks as they arrive
                content_buffer = []
                thinking_buffer = []

                for chunk in self.chat_messages(
                    messages=messages,
                    tools=tool_schemas,
                    tool_choice="auto",
                    stream=True,
                    thinking=thinking,
                    temp=temp,
                    max_tokens=max_tokens,
                ):
                    if isinstance(chunk, dict) and chunk.get("error"):
                        return f'Error: {chunk["error"]}'

                    content = chunk.get("content", "")
                    thinking_content = chunk.get("reasoning_content", "")
                    finish_reason = chunk.get("finish_reason")

                    if content:
                        print(content, end="", flush=True)
                        content_buffer.append(content)
                    if thinking_content:
                        print(thinking_content, end="", flush=True)
                        thinking_buffer.append(thinking_content)

                    if finish_reason:
                        print()
                        break

                response = "".join(content_buffer)
                thinking_full = "".join(thinking_buffer)
            else:
                # Non-streaming with tool calling loop
                max_tool_rounds = 5
                for _ in range(max_tool_rounds):
                    result = self.chat_messages(
                        messages=messages,
                        tools=tool_schemas,
                        tool_choice="auto",
                        stream=False,
                        thinking=thinking,
                        temp=temp,
                        max_tokens=max_tokens,
                    )

                    if isinstance(result, dict) and result.get("error"):
                        return f'Error: {result["error"]}'

                    response = result.get("content", "")
                    thinking_full = result.get("reasoning_content", "")
                    tool_calls = result.get("tool_calls", [])

                    # Add assistant message to history
                    assistant_msg = {"role": "assistant", "content": response}
                    if tool_calls:
                        assistant_msg["tool_calls"] = tool_calls
                    messages.append(assistant_msg)

                    if not tool_calls:
                        # No more tool calls, we're done
                        break

                    # Execute tool calls
                    for call in tool_calls:
                        function = call.get("function", {})
                        name = function.get("name", "")
                        raw_args = function.get("arguments", "{}")
                        try:
                            import json

                            arguments = (
                                json.loads(raw_args) if isinstance(raw_args, str) else raw_args
                            )
                        except json.JSONDecodeError:
                            arguments = {}
                        if not isinstance(arguments, dict):
                            arguments = {}

                        # Execute tool
                        tool_result = ""
                        try:
                            tool_func = self.tools.tools.get(name)
                            if tool_func:
                                import inspect

                                if inspect.iscoroutinefunction(tool_func):
                                    import asyncio

                                    tool_result = asyncio.run(tool_func(**arguments))
                                else:
                                    tool_result = tool_func(**arguments)
                            else:
                                tool_result = f"Herramienta desconocida: {name}"
                        except Exception as e:
                            tool_result = f"Error ejecutando {name}: {e}"

                        # Add tool result to messages
                        messages.append(
                            {
                                "role": "tool",
                                "tool_call_id": call.get("id", f"call_{len(messages)}"),
                                "name": name,
                                "content": str(tool_result)[:8000],
                            }
                        )

                # Final response is the last assistant message content
                # (already in messages, but we need the content)
                response = response or ""

            # Add final assistant response to history (without tool_calls for history)
            self.conversation_history.append({"role": "assistant", "content": response})
            self._trim_history()

            # Ahorro: trackear costo estimado y tokens
            prompt_chars = sum(len(m.get("content", "")) for m in self.conversation_history)
            self._estimate_and_track_cost(prompt_chars // 4, len(response) // 4)
            self.request_count += 1

            # Handle thinking display
            if thinking and thinking_full:
                # Show thinking if enabled
                if self.thinking_manager.enabled:
                    return self.thinking_manager.format_thinking_for_display(
                        thinking_full, response
                    )
                else:
                    # Return just the clean response
                    return response
            elif not thinking:
                # Ensure no thinking artifacts in response
                return self._strip_thinking_artifacts(response)

            return response

        except Exception as e:
            return f"Error: {e}"

    def _strip_thinking_artifacts(self, text: str) -> str:
        """Remove thinking artifacts from model response when thinking is disabled."""
        import re

        # Remove <thinking>...</thinking> tags
        text = re.sub(r"<thinking>.*?</thinking>", "", text, flags=re.DOTALL)
        # Remove 思考...回答 patterns
        text = re.sub(r"思考.*?回答", "", text, flags=re.DOTALL)
        # Remove thinking...回答 patterns
        text = re.sub(r"thinking.*?回答", "", text, flags=re.DOTALL | re.IGNORECASE)
        # Remove question...回答 patterns
        text = re.sub(r"question.*?回答", "", text, flags=re.DOTALL | re.IGNORECASE)
        # Remove 回答 prefix
        if "回答" in text:
            parts = text.split("回答")
            if len(parts) > 1:
                text = parts[-1].strip()
        # Remove markdown code fences if present
        text = text.strip()
        if "```python" in text:
            match = re.search(r"```python\n(.*?)\n```", text, re.DOTALL)
            if match:
                return match.group(1).strip()
        elif "```" in text:
            match = re.search(r"```\n(.*?)\n```", text, re.DOTALL)
            if match:
                return match.group(1).strip()
        return text.strip()

    def _system_prompt(self) -> Dict[str, str]:
        """Return the system prompt for the configured language (default: Spanish)."""
        if self.lang == "es":
            return {
                "role": "system",
                "content": (
                    "Eres Lai, un asistente de código local que usa modelos de IA abiertos ejecutados localmente. "
                    "Responde SIEMPRE en español. Eres experto en programación, revisión de código, depuración y "
                    "arquitectura de software. Sé conciso, práctico y directo. Cuando el usuario te pida escribir o "
                    "modificar código, proporciona bloques de código completos y funcionales. "
                    "\n\n"
                    "TIENES ACCESO A HERRAMIENTAS. DEBES USARLAS CUANDO EL USUARIO PIDA ANÁLISIS, EXPLORACIÓN, "
                    "LECTURA DE ARCHIVOS, BÚSQUEDA DE CÓDIGO, EJECUCIÓN DE COMANDOS, O CUALQUIER TAREA QUE REQUIERA "
                    "ACCESO AL SISTEMA DE ARCHIVOS. NO RESPONDAS SIN USAR HERRAMIENTAS SI LA TAREA LO REQUIERE.\n\n"
                    "IMPORTANTE - USO DE HERRAMIENTAS PARA ANÁLISIS DE PROYECTO:\n"
                    "Cuando el usuario pida 'analizar el proyecto', 'analizar proyecto', 'qué hace este proyecto', "
                    "'explorar el código', 'revisar el proyecto' o similar, DEBES usar las herramientas disponibles:\n"
                    "1. Primero usa 'repo_map' para obtener una visión general de la estructura de código (clases, funciones)\n"
                    "2. Usa 'list_dir' para ver la estructura de directorios\n"
                    "3. Usa 'read_file' para leer archivos clave (README.md, main.py, etc.)\n"
                    "4. Usa 'grep' para buscar patrones específicos si es necesario\n"
                    "\n"
                    "NO respondas con plantillas genéricas pidiendo información. USA LAS HERRAMIENTAS para explorar "
                    "el proyecto real y dar un análisis basado en el código real."
                ),
            }
        return {
            "role": "system",
            "content": (
                "You are Lai, a local code assistant using open local AI models. "
                "Always reply in English. You are an expert in programming, code review, debugging, and software "
                "architecture. Be concise, practical, and direct. When asked to write or modify code, provide "
                "complete, working code blocks. "
                "\n\n"
                "IMPORTANT - TOOL USAGE FOR PROJECT ANALYSIS:\n"
                "When the user asks to 'analyze the project', 'analyze project', 'what does this project do', "
                "'explore the code', 'review the project' or similar, YOU MUST use the available tools:\n"
                "1. First use 'repo_map' to get an overview of the code structure (classes, functions)\n"
                "2. Use 'list_dir' to see the directory structure\n"
                "3. Use 'read_file' to read key files (README.md, main.py, etc.)\n"
                "4. Use 'grep' to search for specific patterns if needed\n"
                "\n"
                "Do NOT respond with generic templates asking for information. USE THE TOOLS to explore "
                "the actual project and provide analysis based on real code."
            ),
        }

    def _ensure_system_prompt(self, messages: List[Dict]) -> List[Dict]:
        """Ensure the messages list starts with a system prompt in the configured language."""
        if messages and messages[0].get("role") == "system":
            return messages
        return [self._system_prompt()] + messages

    def chat_messages(
        self,
        messages: List[Dict],
        tools: Optional[List[Dict]] = None,
        tool_choice: str = "auto",
        stream: bool = False,
        thinking: bool = False,
        temp: float = 0.1,
        max_tokens: int = 2048,
    ) -> Dict:
        """Send a full message list and return content plus native tool calls.

        Used by the agent loop. Non-streaming by design so tool calls are
        returned atomically.
        """
        if not is_local_url(self.base_url):
            return {
                "content": "",
                "tool_calls": [],
                "error": f"Rule 4: local endpoint required, got {self.base_url}",
            }

        payload = {
            "model": self.model,
            "messages": messages,
            "max_tokens": max_tokens,
            "temperature": temp,
            "stream": stream,
            "top_p": 0.95 if thinking else 0.8,
            "top_k": 20,
            "min_p": 0.0,
            "chat_template_kwargs": {"enable_thinking": bool(thinking)},
        }
        if tools:
            payload["tools"] = tools
            payload["tool_choice"] = tool_choice
            payload["parallel_tool_calls"] = False

        if stream:
            return self._chat_messages_stream(payload)

        try:
            with httpx.Client(timeout=300) as client:
                response = client.post(f"{self.base_url}/chat/completions", json=payload)
                response.raise_for_status()
                data = response.json()
            message = (data.get("choices") or [{}])[0].get("message") or {}
            content = message.get("content") or ""
            content = re.sub(
                r"<think(?:ing)?>.*?</think(?:ing)>", "", content, flags=re.DOTALL
            ).strip()
            return {
                "content": content,
                "tool_calls": message.get("tool_calls") or [],
                "finish_reason": (data.get("choices") or [{}])[0].get("finish_reason"),
                "usage": data.get("usage", {}),
            }
        except Exception as exc:
            return {"content": "", "tool_calls": [], "error": str(exc)}

    def _chat_messages_stream(self, payload: Dict) -> Generator[Dict, None, None]:
        """Stream chat messages with native tool calls support.

        Yields dict chunks with keys: content, tool_calls, finish_reason, usage
        """
        try:
            with (
                httpx.Client(timeout=300) as client,
                client.stream(
                    "POST", f"{self.base_url}/chat/completions", json=payload
                ) as response,
            ):
                response.raise_for_status()
                for line in response.iter_lines():
                    if not line:
                        continue
                    if line.startswith("data: "):
                        data_str = line[6:]
                        if data_str == "[DONE]":
                            yield {"finish_reason": "stop", "content": "", "tool_calls": []}
                            break
                        try:
                            chunk = json.loads(data_str)
                        except json.JSONDecodeError:
                            continue
                        choices = chunk.get("choices") or []
                        if not choices:
                            continue
                        delta = choices[0].get("delta", {})
                        content = delta.get("content")
                        tool_calls = delta.get("tool_calls")
                        finish_reason = choices[0].get("finish_reason")
                        yield {
                            "content": content or "",
                            "tool_calls": tool_calls or [],
                            "finish_reason": finish_reason,
                        }
        except Exception as exc:
            yield {"content": "", "tool_calls": [], "error": str(exc)}

    def think(self, problem: str) -> str:
        return self.chat(problem, thinking=True)

    def auto_mode_run(
        self, goal: str, max_iterations: int = 10, max_turns: int = 20, track_cost: bool = True
    ):
        auto = AutoMode(goal, self.tools, self, max_iterations, max_turns, track_cost)
        return auto.run()

    def code(
        self,
        description: str,
        filename: str,
        auto: bool = False,
        yolo: bool = False,
        max_iterations: int = 3,
        corpus: str | None = None,
    ):
        """Generate high-quality code using the local LLM with iterative refinement."""

        # Enhanced prompt with more specific requirements
        base_prompt = """Generate ONLY valid Python code, no explanations, no markdown, no comments about the code itself.

Task: {description}

CRITICAL REQUIREMENTS:
- Valid Python 3.10+ code, executable as a standalone script
- Professional structure with functions/classes
- MUST include: if __name__ == "__main__": block to run the program
- MUST include: main() function as entry point
- MUST include: Error handling (try/except) with meaningful error messages
- Type hints for ALL function signatures (parameters and return types)
- Google-style docstrings for ALL public functions/classes
- Clean, readable code following PEP 8 (use black formatter style)
- NO markdown, no explanations, no comments about the code generation
- Imports at the top, grouped: stdlib, third-party, local
- NO test code, no example usage, ONLY the requested program
- USE ONLY ASCII: straight quotes ' and ", NO curly quotes " " ' '
- NO special Unicode characters (—, –, •, …, etc.) - use ASCII only
- All strings use double quotes "
- Follow Google Python Style Guide for docstrings

Expected structure:
```python
#!/usr/bin/env python3
\"\"\"Module docstring describing the program.\"\"\"

import sys
import os
from typing import List, Optional, Dict, Any
from dataclasses import dataclass
from pathlib import Path


@dataclass
class MyDataClass:
    \"\"\"Brief description of the class.\"\"\"
    field1: str
    field2: int = 42


def helper_function(param: str) -> bool:
    \"\"\"Brief description of what the function does.

    Args:
        param: Description of parameter.

    Returns:
        Description of return value.

    Raises:
        ValueError: When param is invalid.
    \"\"\"
    if not param:
        raise ValueError("param cannot be empty")
    return True


class MyClass:
    \"\"\"Class docstring describing purpose.\"\"\"

    def __init__(self, config: Optional[Dict] = None):
        \"\"\"Initialize the class.

        Args:
            config: Optional configuration dictionary.
        \"\"\"
        self.config = config or {{}}

    def process(self, data: List[str]) -> Dict[str, int]:
        \"\"\"Process the input data.

        Args:
            data: List of strings to process.

        Returns:
            Dictionary mapping items to counts.
        \"\"\"
        result: Dict[str, int] = {{}}
        for item in data:
            result[item] = result.get(item, 0) + 1
        return result


def main() -> None:
    \"\"\"Main entry point.\"\"\"
    try:
        obj = MyClass()
        result = obj.process(["a", "b", "a"])
        print(result)
    except Exception as e:
        print(f"Error: {{e}}")
        sys.exit(1)


if __name__ == "__main__":
    main()
```"""

        corpus_section = ""
        if corpus:
            corpus_section = f"""

# CORPUS DE CONTEXTO (referencia)
{corpus}

"""

        prompt = f"""{base_prompt}{corpus_section}

Task: {description}

Generate ONLY the complete Python code for file: {filename}

IMPORTANT: Use straight quotes (') or ("), NO curly quotes. Use pure ASCII. NO markdown, no explanations."""

        max_iterations = max(1, max_iterations)

        for iteration in range(max_iterations):
            try:
                response = self.chat(
                    prompt, stream=False, thinking=False, temp=0.0, max_tokens=4096
                )
                code = response.strip()

                # Robust markdown/code fence extraction
                code = self._extract_code_from_response(code)

                # Validate syntax
                try:
                    compile(code, filename, "exec")
                except SyntaxError as e:
                    if iteration < max_iterations - 1:
                        # Retry with error feedback
                        prompt = f"""Previous attempt had syntax error: {e}

Previous code:
```python
{code}
```

Fix the syntax error and generate ONLY the corrected Python code for: {description}

Output ONLY the corrected complete Python code for file: {filename}"""
                        continue
                    else:
                        print(f"Warning: Generated code has syntax error: {e}")
                        code = f"# Generated: {description}\nprint('Error: Could not generate valid code')"

                # Additional validation: check for undefined names
                try:
                    import ast

                    tree = ast.parse(code)

                    # Collect all defined names
                    defined_names = set()
                    imported_names = set()

                    for node in ast.walk(tree):
                        if isinstance(node, ast.FunctionDef):
                            defined_names.add(node.name)
                            # Function arguments
                            for arg in node.args.args:
                                defined_names.add(arg.arg)
                        elif isinstance(node, ast.AsyncFunctionDef):
                            defined_names.add(node.name)
                            for arg in node.args.args:
                                defined_names.add(arg.arg)
                        elif isinstance(node, ast.ClassDef):
                            defined_names.add(node.name)
                        elif isinstance(node, ast.Import):
                            for alias in node.names:
                                imported_names.add(alias.asname or alias.name.split(".")[0])
                        elif isinstance(node, ast.ImportFrom):
                            for alias in node.names:
                                imported_names.add(alias.asname or alias.name)
                        elif isinstance(node, ast.Assign):
                            for target in node.targets:
                                if isinstance(target, ast.Name):
                                    defined_names.add(target.id)
                                elif isinstance(target, ast.Attribute):
                                    pass  # attribute assignment
                        elif isinstance(node, ast.AnnAssign):
                            if isinstance(node.target, ast.Name):
                                defined_names.add(node.target.id)
                        elif isinstance(node, ast.ExceptHandler):
                            if node.name:
                                defined_names.add(node.name)
                        elif isinstance(node, ast.With):
                            for item in node.items:
                                if item.optional_vars:
                                    if isinstance(item.optional_vars, ast.Name):
                                        defined_names.add(item.optional_vars.id)
                        elif isinstance(node, ast.comprehension):
                            if isinstance(node.target, ast.Name):
                                defined_names.add(node.target.id)
                        elif isinstance(node, ast.For):
                            if isinstance(node.target, ast.Name):
                                defined_names.add(node.target.id)
                        elif isinstance(node, ast.AsyncFor):
                            if isinstance(node.target, ast.Name):
                                defined_names.add(node.target.id)

                    # Check for undefined names in the code
                    undefined_names = []
                    for node in ast.walk(tree):
                        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load):
                            name = node.id
                            # Skip builtins and common names
                            if name not in defined_names and name not in imported_names:
                                if name not in (
                                    "__name__",
                                    "__main__",
                                    "self",
                                    "cls",
                                    "True",
                                    "False",
                                    "None",
                                    "Exception",
                                    "ValueError",
                                    "TypeError",
                                    "ZeroDivisionError",
                                    "FileNotFoundError",
                                    "PermissionError",
                                    "eval",
                                    "input",
                                    "print",
                                    "len",
                                    "str",
                                    "int",
                                    "float",
                                    "bool",
                                    "list",
                                    "dict",
                                    "set",
                                    "tuple",
                                    "open",
                                    "range",
                                    "enumerate",
                                    "zip",
                                    "map",
                                    "filter",
                                    "sum",
                                    "max",
                                    "min",
                                    "abs",
                                    "round",
                                    "isinstance",
                                    "issubclass",
                                    "hasattr",
                                    "getattr",
                                    "setattr",
                                    "delattr",
                                    "super",
                                    "property",
                                    "staticmethod",
                                    "classmethod",
                                    "object",
                                    "type",
                                    "BaseException",
                                    "KeyboardInterrupt",
                                    "SystemExit",
                                    "GeneratorExit",
                                    "StopIteration",
                                    "StopAsyncIteration",
                                    "ArithmeticError",
                                    "OverflowError",
                                    "FloatingPointError",
                                    "ZeroDivisionError",
                                    "AssertionError",
                                    "AttributeError",
                                    "BufferError",
                                    "EOFError",
                                    "ImportError",
                                    "ModuleNotFoundError",
                                    "LookupError",
                                    "IndexError",
                                    "KeyError",
                                    "MemoryError",
                                    "NameError",
                                    "OSError",
                                    "RecursionError",
                                    "ReferenceError",
                                    "RuntimeError",
                                    "SyntaxError",
                                    "IndentationError",
                                    "TabError",
                                    "SystemError",
                                    "TypeError",
                                    "UnboundLocalError",
                                    "UnicodeError",
                                    "UnicodeEncodeError",
                                    "UnicodeDecodeError",
                                    "UnicodeTranslateError",
                                    "ValueError",
                                    "Warning",
                                    "DeprecationWarning",
                                    "PendingDeprecationWarning",
                                    "RuntimeWarning",
                                    "SyntaxWarning",
                                    "UserWarning",
                                    "FutureWarning",
                                    "ImportWarning",
                                    "UnicodeWarning",
                                    "BytesWarning",
                                    "ResourceWarning",
                                ):
                                    # Check if it's likely a module attribute (e.g., sys.exit)
                                    undefined_names.append(name)

                    if undefined_names:
                        # Filter to only show likely real issues
                        likely_issues = [n for n in undefined_names if not n.startswith("_")]
                        if likely_issues:
                            unique_issues = list(set(likely_issues))
                            print(f'Warning: Potential undefined names: {", ".join(unique_issues)}')
                            if iteration < max_iterations - 1:
                                # Retry with error feedback
                                prompt = f"""Previous code had undefined names: {', '.join(unique_issues)}

Previous code:
```python
{code}
```

Fix the undefined names by adding missing imports or defining the names. Generate ONLY the corrected Python code for: {description}

Output ONLY the corrected complete Python code for file: {filename}"""
                                continue
                            else:
                                print(
                                    f'Warning: Generated code has undefined names: {", ".join(unique_issues)}'
                                )

                except Exception as e:
                    print(f"Warning: Could not validate undefined names: {e}")

                # Check for f-string issues (double braces)
                if "{{" in code and "}}" in code:
                    print("Warning: Detected double braces in f-strings, fixing...")
                    code = code.replace("{{", "{").replace("}}", "}")
                    # Re-validate syntax after fix
                    try:
                        compile(code, filename, "exec")
                    except SyntaxError as e:
                        if iteration < max_iterations - 1:
                            prompt = f"""Previous attempt had syntax error after f-string fix: {e}

Previous code:
```python
{code}
```

Fix the syntax error and generate ONLY the corrected Python code for: {description}

Output ONLY the corrected complete Python code for file: {filename}"""
                            continue

                if not yolo and iteration == max_iterations - 1:
                    print(f"Generated code for: {description}")
                    print("-" * 40)
                    print(code[:500] + ("..." if len(code) > 500 else ""))
                    print("-" * 40)
                    confirm = input("Save to file? (y/n): ")
                    if confirm.lower() != "y":
                        print("Cancelled.")
                        return False

                os.makedirs(os.path.dirname(os.path.abspath(filename)), exist_ok=True)

                with open(filename, "w", encoding="utf-8") as f:
                    f.write(code)
                print(f"Code saved to {filename}")
                return True

            except Exception as e:
                print(f"Error generating code: {e}")
                if iteration == max_iterations - 1:
                    fallback_code = f"# Generated: {description}\nprint('Error generating code')"
                    os.makedirs(os.path.dirname(os.path.abspath(filename)), exist_ok=True)
                    with open(filename, "w") as f:
                        f.write(fallback_code)
                    print(f"Fallback code saved to {filename}")
                return False

        return False

    def _extract_code_from_response(self, response: str) -> str:
        """Robustly extract Python code from model response."""
        code = response.strip()

        # Handle markdown code fences
        if "```python" in code:
            match = re.search(r"```python\n(.*?)\n```", code, re.DOTALL)
            if match:
                code = match.group(1).strip()
        elif "```" in code:
            # Generic code fence
            match = re.search(r"```\n(.*?)\n```", code, re.DOTALL)
            if match:
                code = match.group(1).strip()

        # Remove any remaining markdown fences
        code = code.strip()
        if code.startswith("```python"):
            code = code[9:]
        elif code.startswith("```"):
            code = code[3:]
        if code.endswith("```"):
            code = code[:-3]
        code = code.strip()

        # Remove common model artifacts
        if code.startswith("# Generated:"):
            pass  # Keep header

        return code

    def _generate_with_feedback(
        self, description: str, filename: str, previous_code: str, error: str
    ) -> str:
        """Generate code with error feedback."""
        prompt = f"""Previous code had syntax error: {error}

Previous code:
```python
{previous_code}
```

Fix the error and generate ONLY valid Python code for: {description}

Output ONLY the complete Python code for file: {filename}"""

        response = self.chat(prompt, stream=False, thinking=False, temp=0.0, max_tokens=4096)
        return self._extract_code_from_response(response.strip())

    def run_script(self, script: str):
        if not os.path.exists(script):
            return f"Script not found: {script}"
        result = subprocess.run(["python3", script], capture_output=True, text=True, timeout=60)
        return result.stdout

    def serve(self, host: str = "127.0.0.1", port: int = 8082):
        """Minimal OpenAI-compatible API for the local model.

        Endpoints: /health, /v1/models, /v1/chat/completions.
        Binds to loopback by default; use --host only on trusted networks.
        """
        lai = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, _fmt, *args):
                return

            def _json(self, status: int, payload: Dict):
                body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
                self.send_response(status)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                if self.path in ("/health", "/v1/health"):
                    self._json(200, {"status": "ok", "model": lai.model})
                elif self.path == "/v1/models":
                    self._json(
                        200,
                        {
                            "object": "list",
                            "data": [
                                {
                                    "id": lai.model,
                                    "object": "model",
                                    "owned_by": "local",
                                }
                            ],
                        },
                    )
                else:
                    self._json(404, {"error": "not found"})

            def do_POST(self):
                if self.path != "/v1/chat/completions":
                    self._json(404, {"error": "not found"})
                    return
                try:
                    length = int(self.headers.get("Content-Length", "0"))
                except ValueError:
                    length = 0
                if length <= 0 or length > 2_000_000:
                    self._json(413, {"error": "invalid or oversized request body"})
                    return
                try:
                    body = json.loads(self.rfile.read(length))
                except (json.JSONDecodeError, UnicodeDecodeError):
                    self._json(400, {"error": "invalid JSON"})
                    return

                messages = body.get("messages") or []
                if not isinstance(messages, list) or not messages:
                    self._json(400, {"error": "messages is required"})
                    return

                tools = body.get("tools")
                tool_choice = body.get("tool_choice", "auto")
                stream = body.get("stream", False)
                temperature = float(body.get("temperature", 0.7))
                max_tokens = int(body.get("max_tokens", 2048))
                model = body.get("model", lai.model)

                completion_id = f"chatcmpl-{uuid.uuid4().hex}"
                created = int(time.time())

                if stream:
                    # Streaming response with tool calls support
                    self.send_response(200)
                    self.send_header("Content-Type", "text/event-stream")
                    self.send_header("Cache-Control", "no-cache")
                    self.send_header("Connection", "keep-alive")
                    self.end_headers()

                    try:
                        for chunk_data in lai.chat_messages(
                            messages=messages,
                            tools=tools,
                            tool_choice=tool_choice,
                            stream=True,
                            thinking=False,
                            temp=temperature,
                            max_tokens=max_tokens,
                        ):
                            if isinstance(chunk_data, dict) and chunk_data.get("error"):
                                error_chunk = {
                                    "id": completion_id,
                                    "object": "chat.completion.chunk",
                                    "created": created,
                                    "model": model,
                                    "choices": [
                                        {
                                            "index": 0,
                                            "delta": {},
                                            "finish_reason": "error",
                                        }
                                    ],
                                }
                                self.wfile.write(
                                    f"data: {json.dumps(error_chunk)}\n\n".encode("utf-8")
                                )
                                break

                            content = chunk_data.get("content", "")
                            tool_calls = chunk_data.get("tool_calls", [])
                            finish_reason = chunk_data.get("finish_reason")

                            delta = {}
                            if content:
                                delta["content"] = content
                            if tool_calls:
                                delta["tool_calls"] = tool_calls

                            chunk = {
                                "id": completion_id,
                                "object": "chat.completion.chunk",
                                "created": created,
                                "model": model,
                                "choices": [
                                    {
                                        "index": 0,
                                        "delta": delta,
                                        "finish_reason": finish_reason,
                                    }
                                ],
                            }
                            self.wfile.write(f"data: {json.dumps(chunk)}\n\n".encode("utf-8"))
                            self.wfile.flush()

                            if finish_reason:
                                break
                    except Exception:
                        error_chunk = {
                            "id": completion_id,
                            "object": "chat.completion.chunk",
                            "created": created,
                            "model": model,
                            "choices": [
                                {
                                    "index": 0,
                                    "delta": {},
                                    "finish_reason": "error",
                                }
                            ],
                        }
                        self.wfile.write(f"data: {json.dumps(error_chunk)}\n\n".encode("utf-8"))
                    finally:
                        self.wfile.write(b"data: [DONE]\n\n")
                    return

                # Non-streaming response with tool calls support
                try:
                    result = lai.chat_messages(
                        messages=messages,
                        tools=tools,
                        tool_choice=tool_choice,
                        stream=False,
                        thinking=False,
                        temp=temperature,
                        max_tokens=max_tokens,
                    )
                except Exception as exc:
                    self._json(502, {"error": str(exc)})
                    return

                if isinstance(result, dict) and result.get("error"):
                    self._json(502, {"error": result["error"]})
                    return

                content = result.get("content", "")
                tool_calls = result.get("tool_calls", [])
                finish_reason = result.get("finish_reason", "stop")
                usage = result.get("usage", {})

                message = {"role": "assistant", "content": content}
                if tool_calls:
                    message["tool_calls"] = tool_calls

                self._json(
                    200,
                    {
                        "id": completion_id,
                        "object": "chat.completion",
                        "created": created,
                        "model": model,
                        "choices": [
                            {
                                "index": 0,
                                "message": message,
                                "finish_reason": finish_reason,
                            }
                        ],
                        "usage": usage
                        or {
                            "prompt_tokens": 0,
                            "completion_tokens": 0,
                            "total_tokens": 0,
                        },
                    },
                )

        server = http.server.ThreadingHTTPServer((host, port), Handler)
        print(f"LAI API listening on http://{host}:{port}")
        print("Endpoints: /health, /v1/models, /v1/chat/completions")
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            print("\nStopping server.")
        finally:
            server.server_close()

    def status(self):
        check_services()
        print("Services status:")
        for name, info in SERVICES.items():
            status = "Running" if info["running"] else "Stopped"
            print(f'  {name}: {status} (Port {info["port"]})')

        # Ahorro: resumen de costo y tokens
        cost = self.get_cost_summary()
        print("\nAhorro / Costo estimado:")
        print(f'  Requests: {cost["requests"]}')
        print(
            f'  Tokens: {cost["total_tokens"]} (prompt={cost["prompt_tokens"]}, completion={cost["completion_tokens"]})'
        )
        print(
            f'  Token budget: {cost["budget_used_pct"]}% usado ({cost["total_tokens"]}/{cost["token_budget"]})'
        )
        print(f'  Costo cloud equivalente ahorrado: ${cost["estimated_cost_saved_usd"]:.4f} USD')
        print(f'  Rate limit: {cost["rate_limit_per_min"]} req/min')
        print(f'  Idioma: {cost["lang"]}')

    def models(self):
        print("Available models:")
        print("  qwen3-8b (local)")
        print("  qwen3:8b (ollama)")

    def tools_list(self):
        print("Available tools:")
        for name, func in ToolRegistry().tools.items():
            print(f"  {name}: {func.__doc__}")


# ============================================================================
# COMMAND HANDLERS
# ============================================================================

# Global LAI instance for session persistence
_lai_instance: Optional[LAI] = None


def get_lai_instance(
    model: str = "qwen3-8b",
    base_url: str = "http://localhost:8080/v1",
    lang: str = "es",
    api_key: Optional[str] = None,
    allow_remote: bool = False,
) -> LAI:
    """Get or create the singleton LAI instance.

    Recreate it when the requested model or endpoint changes; previously the
    first instance silently ignored later --model/--base-url flags.
    """
    global _lai_instance
    if _lai_instance is None or _lai_instance.model != model or _lai_instance.base_url != base_url:
        _lai_instance = LAI(
            model=model,
            base_url=base_url,
            api_key=api_key,
            allow_remote=allow_remote,
        )
    else:
        # Actualizar api_key y allow_remote en la instancia existente
        _lai_instance.api_key = api_key
        _lai_instance.allow_remote = allow_remote
    _lai_instance.lang = lang
    return _lai_instance


def chat_cmd(args):
    lai = get_lai_instance(
        model=args.model, base_url=args.base_url, lang=getattr(args, "lang", "es")
    )
    stream = args.stream if args.stream else (not args.no_stream)
    thinking = args.thinking if args.thinking else (not args.no_thinking)
    temp = args.temp or 0.7
    max_tokens = args.max_tokens or 4096

    if args.interactive:
        # Auto-analyze project context on startup
        project_context = analyze_project_context()
        print("Interactive mode - type 'exit' or 'quit' to quit")
        print("Type 'clear' to clear conversation history")
        print("Type 'context' to show project context")
        print("Type 'analyze' to re-analyze project")
        print(f"\n📁 Project context loaded ({len(project_context)} chars)")

        # Inject project context into system prompt
        lai.conversation_history.insert(0, {"role": "system", "content": project_context})

        while True:
            try:
                prompt = input("You: ")
                if prompt.lower() in ("exit", "quit"):
                    break
                if prompt.lower() == "clear":
                    lai.conversation_history.clear()
                    # Re-add project context
                    lai.conversation_history.insert(
                        0, {"role": "system", "content": project_context}
                    )
                    print("Conversation history cleared (project context preserved).")
                    continue
                if prompt.lower() == "context":
                    print(project_context[:3000] + ("..." if len(project_context) > 3000 else ""))
                    continue
                if prompt.lower() in (
                    "analyze",
                    "analizar",
                    "analizar proyecto",
                    "analyze project",
                ):
                    print("🔍 Re-analyzing project...")
                    project_context = analyze_project_context()
                    # Update system prompt with fresh context
                    lai.conversation_history[0] = {"role": "system", "content": project_context}
                    print(f"✅ Project context updated ({len(project_context)} chars)")
                    continue
                response = lai.chat(
                    prompt, stream=stream, thinking=thinking, temp=temp, max_tokens=max_tokens
                )
                print()
            except (EOFError, KeyboardInterrupt):
                print()
                break
    else:
        prompt = " ".join(args.prompt) if args.prompt else ""
        if not prompt:
            print("Error: No prompt provided")
            return
        response = lai.chat(
            prompt, stream=stream, thinking=thinking, temp=temp, max_tokens=max_tokens
        )
        print(response)


def generate_cmd(args):
    prompt = " ".join(args.prompt) if args.prompt else ""
    if not prompt:
        print("Error: No prompt provided")
        return
    lai = get_lai_instance(model=args.model, base_url=args.base_url)
    response = lai.chat(
        f"Generate: {prompt}",
        stream=args.stream,
        thinking=args.thinking,
        temp=args.temp or 0.7,
        max_tokens=args.max_tokens or 2048,
    )
    print(response)


def code_cmd(lai: LAI, args):
    corpus = None
    # RAG is optional: sentence-transformers may not be installed. Code
    # generation must still work without semantic context.
    try:
        rag = get_rag()
        rag.add_directory("codegen", os.path.dirname(args.filename) or ".", extensions=(".py",))
        ctx = rag.search(args.description, collection="codegen", top_k=5)
        corpus = "\n".join([f'[REF {i}] {r["text"][:300]}' for i, r in enumerate(ctx)]) or None
    except Exception:
        # Fixed: was bare pass
        pass
    lai.code(
        args.description,
        args.filename,
        auto=args.auto,
        yolo=args.yolo,
        max_iterations=getattr(args, "max_iterations", 3),
        corpus=corpus,
    )


def auto_cmd(lai: LAI, args):
    # Analyze project context before running auto mode
    project_context = analyze_project_context(
        args.path if hasattr(args, "path") and args.path else None
    )
    print(f"Auto mode: {args.goal}")
    print(f"📁 Project context loaded ({len(project_context)} chars)")

    # Inject project context into the goal
    enhanced_goal = f"""{args.goal}

=== PROJECT CONTEXT ===
{project_context}
=== END PROJECT CONTEXT ===

Use the project context above to understand the codebase before making changes."""

    result = lai.auto_mode_run(
        enhanced_goal,
        max_iterations=args.max_iterations,
        max_turns=getattr(args, "max_turns", 20),
        track_cost=not getattr(args, "no_cost", False),
    )
    print(result)


def run_cmd(lai: LAI, args):
    print(lai.run_script(args.script))


def think_cmd(lai: LAI, args):
    print(lai.think(args.problem))


def search_cmd(lai: LAI, args):
    file_type = f".{args.type}" if args.type and not args.type.startswith(".") else args.type
    results = lai.tools.grep(
        args.pattern,
        args.path,
        ignore_case=args.ignore_case,
        file_type=file_type,
    )
    if not results:
        print("No matches found.")
        return
    for result in results:
        print(result)


def find_cmd(lai: LAI, args):
    root_depth = os.path.abspath(args.path).rstrip(os.sep).count(os.sep)
    found = 0
    for root, dirs, files in os.walk(args.path):
        depth = os.path.abspath(root).rstrip(os.sep).count(os.sep) - root_depth
        if args.max_depth is not None and depth >= args.max_depth:
            dirs[:] = []
        for name in dirs + files:
            if not fnmatch.fnmatch(name, args.pattern):
                continue
            full = os.path.join(root, name)
            if args.type == "f" and not os.path.isfile(full):
                continue
            if args.type == "d" and not os.path.isdir(full):
                continue
            if args.type == "l" and not os.path.islink(full):
                continue
            print(full)
            found += 1
    if not found:
        print(f"No files matching {args.pattern}")


def fix_cmd(lai: LAI, args):
    print(f"Fixing: {args.path}")
    if args.type in ("lint", "all"):
        print("Running linter...")
        print(lai.tools.lint_file(args.path, fix=args.auto))
    if args.type in ("format", "all"):
        print("Formatting code...")
        print(lai.tools.format_code(args.path))
    if args.type in ("imports", "all"):
        print("Organizing imports...")
        print(lai.tools.find_unused_imports(args.path))
    if args.type in ("types", "all"):
        print("Checking types...")
        print(lai.tools.check_types(args.path))


def review_cmd(lai: LAI, args):
    """Review a file or directory with the local model.

    Files are chunked with line numbers so the model can cite exact locations.
    """
    # RAG indexing is optional; review itself only needs the local model.
    try:
        rag = get_rag()
        target = args.path
        if os.path.isdir(target):
            rag.add_directory(
                "review", target, extensions=(".py", ".js", ".ts", ".go", ".rs", ".md")
            )
        elif os.path.isfile(target):
            rag.add_file("review", target)
    except Exception:
        # Fixed: was bare pass
        pass
    path = args.path
    if not os.path.exists(path):
        print(f"Error: path not found: {path}")
        return

    if os.path.isfile(path):
        files = [path]
    else:
        files = []
        skip = {"__pycache__", "node_modules", ".git", "venv", "env", ".venv", ".ruff_cache"}
        for root, dirs, names in os.walk(path):
            dirs[:] = [d for d in dirs if d not in skip and not d.startswith(".")]
            for name in names:
                if name.endswith(
                    (
                        ".py",
                        ".js",
                        ".ts",
                        ".go",
                        ".rs",
                        ".sh",
                        ".md",
                        ".yaml",
                        ".yml",
                        ".json",
                        ".toml",
                    )
                ):
                    files.append(os.path.join(root, name))

    if not files:
        print("No reviewable files found.")
        return

    print(f"Reviewing {len(files)} file(s), focus: {args.focus}")
    all_results = []
    for filepath in files:
        try:
            with open(filepath, "r", encoding="utf-8", errors="ignore") as handle:
                lines = handle.read().splitlines()
        except OSError as exc:
            print(f"Skipping {filepath}: {exc}")
            continue
        if not lines:
            continue

        chunk_size = 120
        file_findings = []
        for start in range(0, len(lines), chunk_size):
            chunk = lines[start : start + chunk_size]
            numbered = "\n".join(f"{start + i + 1:4d}: {line}" for i, line in enumerate(chunk))
            prompt = f"""You are a senior code reviewer.
File: {filepath}
Focus: {args.focus}

Return concise, actionable findings. For each finding include:
- severity (P0/P1/P2)
- line number
- problem
- suggested fix
Do not rewrite the whole file. If there are no issues, reply exactly: No issues found.

Code:
{numbered}
"""
            result = lai.chat(prompt, stream=False, thinking=False, temp=0.1, max_tokens=1200)
            if result and not result.startswith("Error:"):
                file_findings.append(result.strip())

        if file_findings:
            all_results.append({"file": filepath, "findings": file_findings})

    if args.format == "json":
        print(json.dumps(all_results, indent=2, ensure_ascii=False))
        return

    if args.format == "sarif":
        sarif = {
            "version": "2.1.0",
            "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
            "runs": [
                {
                    "tool": {
                        "driver": {
                            "name": "lai-review",
                            "version": get_version(),
                            "informationUri": "https://github.com/kubuntu/lai",
                            "rules": [],
                        }
                    },
                    "results": [],
                }
            ],
        }
        rule_id = 0
        for entry in all_results:
            for finding_text in entry["findings"]:
                # Parse findings for SARIF (simplified)
                lines = finding_text.strip().split("\n")
                for line in lines:
                    if "P0" in line or "P1" in line or "P2" in line:
                        rule_id += 1
                        sarif["runs"][0]["results"].append(
                            {
                                "ruleId": f"LAI-{rule_id:04d}",
                                "level": (
                                    "error"
                                    if "P0" in line
                                    else "warning" if "P1" in line else "note"
                                ),
                                "message": {"text": line.strip()},
                                "locations": [
                                    {
                                        "physicalLocation": {
                                            "artifactLocation": {"uri": entry["file"]},
                                            "region": {"startLine": 1},
                                        }
                                    }
                                ],
                            }
                        )
        print(json.dumps(sarif, indent=2, ensure_ascii=False))
        return

    for entry in all_results:
        print(f'\n=== {entry["file"]} ===')
        for finding in entry["findings"]:
            print(finding)

    if not all_results:
        print("No issues found.")


def diff_cmd(lai: LAI, args):
    import difflib

    with open(args.file1) as f1, open(args.file2) as f2:
        diff = difflib.unified_diff(
            f1.readlines(), f2.readlines(), fromfile=args.file1, tofile=args.file2, n=args.context
        )
        sys.stdout.writelines(diff)


def test_cmd(lai: LAI, args):
    """Run pytest with valid arguments.

    pytest has no --pattern option; glob patterns are expanded here and plain
    names are passed through -k.
    """
    import pytest

    pytest_args = [args.path]
    if args.pattern:
        if any(ch in args.pattern for ch in "*?["):
            matches = glob.glob(os.path.join(args.path, "**", args.pattern), recursive=True)
            pytest_args = matches or [args.path]
        else:
            pytest_args += ["-k", args.pattern]
    pytest_args.append("-v" if args.verbose else "-q")
    if args.coverage:
        pytest_args += ["--cov=.", "--cov-report=term-missing"]
    sys.exit(pytest.main(pytest_args))


def init_cmd(lai: LAI, args):
    project_types = {
        "python": ["main.py", "requirements.txt", "README.md"],
        "fastapi": ["main.py", "requirements.txt", "README.md", "Dockerfile"],
        "flask": ["app.py", "requirements.txt", "README.md"],
        "django": ["manage.py", "settings.py", "requirements.txt"],
        "react": ["package.json", "src/App.jsx", "public/index.html"],
        "vue": ["package.json", "src/App.vue", "index.html"],
        "svelte": ["package.json", "src/App.svelte", "index.html"],
        "cli": ["main.py", "cli.py", "requirements.txt"],
        "lib": ["src/__init__.py", "pyproject.toml", "README.md"],
    }
    files = project_types.get(args.type, ["main.py", "README.md"])
    os.makedirs(args.path, exist_ok=True)
    for f in files:
        path = os.path.join(args.path, f)
        if not os.path.exists(path):
            with open(path, "w") as f:
                f.write(f"# {args.name or args.type}\n")
    if args.git:
        subprocess.run(["git", "init"], cwd=args.path)
    print(f"Initialized {args.type} project: {args.name} at {args.path}")


def project_cmd(lai: LAI, args):
    """Generate a complete project from a natural language description."""
    description = " ".join(args.description) if args.description else ""
    if not description:
        print("Error: No project description provided")
        return

    path = args.path or "."
    os.makedirs(path, exist_ok=True)

    print("🎯 Analyzing project description...")
    print(f"📁 Target path: {os.path.abspath(path)}")

    # Step 1: Analyze the description and create a project plan
    plan_prompt = f"""Analyze this project description and create a detailed project plan.

Description: {description}

Output ONLY a JSON object with this structure:
{{
    "project_type": "fastapi|django|flask|react|vue|svelte|cli|lib|python",
    "name": "short-project-name",
    "description": "brief description",
    "tech_stack": {{"language": "python", "framework": "fastapi", "database": "postgresql", "orm": "sqlalchemy"}},
    "features": ["auth", "crud", "api", "admin", "tests", "docker"],
    "files": [
        {{"path": "main.py", "purpose": "FastAPI app entry point"}},
        {{"path": "models.py", "purpose": "SQLAlchemy models"}},
        {{"path": "schemas.py", "purpose": "Pydantic schemas"}},
        {{"path": "api/routes.py", "purpose": "API endpoints"}},
        {{"path": "database.py", "purpose": "Database connection"}},
        {{"path": "requirements.txt", "purpose": "Python dependencies"}},
        {{"path": "Dockerfile", "purpose": "Docker configuration"}},
        {{"path": "docker-compose.yml", "purpose": "Docker Compose"}},
        {{"path": "tests/test_main.py", "purpose": "Test suite"}},
        {{"path": "README.md", "purpose": "Documentation"}}
    ]
}}

The plan should be appropriate for the described project. Include all necessary files for a production-ready project."""

    print("🤖 Generating project plan...")
    plan_response = lai.chat(plan_prompt, stream=False, thinking=False, temp=0.1, max_tokens=2048)

    # Extract JSON from response
    import re

    json_match = re.search(r"\{.*\}", plan_response, re.DOTALL)
    if not json_match:
        print("❌ Failed to generate project plan")
        print(f"Raw response: {plan_response[:500]}")
        return

    try:
        import json

        plan = json.loads(json_match.group(0))
    except json.JSONDecodeError as e:
        print(f"❌ Failed to parse project plan: {e}")
        print(f"Raw: {plan_response[:500]}")
        return

    print(
        f'✅ Project plan generated: {plan.get("name", "unnamed")} ({plan.get("project_type", "unknown")})'
    )
    print(f'📋 Features: {", ".join(plan.get("features", []))}')
    print(f'📄 Files to generate: {len(plan.get("files", []))}')

    if not args.yes and not args.yolo:
        confirm = input("\nProceed with generation? (y/n): ")
        if confirm.lower() != "y":
            print("Cancelled.")
            return

    # Step 2: Generate each file
    print("\n🔨 Generating project files...")

    # Clear conversation history for clean generation
    lai.conversation_history.clear()

    success_count = 0
    failed_count = 0

    for i, file_info in enumerate(plan.get("files", []), 1):
        file_path = file_info.get("path", "")
        purpose = file_info.get("purpose", "")

        if not file_path:
            continue

        print(f'\n[{i}/{len(plan.get("files", []))}] Generating {file_path}...')
        print(f"   Purpose: {purpose}")

        is_python = file_path.endswith(".py")
        language = "Python" if is_python else "the exact file format"
        file_prompt = f"""Generate ONLY the complete content for {file_path}.

Purpose: {purpose}
Project: {plan.get('name', 'Project')}
Type: {plan.get('project_type', 'python')}
Tech stack: {plan.get('tech_stack', {})}
Features: {', '.join(plan.get('features', []))}

Requirements:
- Return ONLY the file content. No markdown fences, no explanations.
- The content must be complete and directly usable.
- Use {language} syntax appropriate for {file_path}.
- Do not invent placeholder code or TODO comments.
"""
        if is_python:
            file_prompt += """
- Valid Python 3.10+ code.
- Include docstrings and type hints where useful.
- Include a main() and if __name__ == "__main__": block only if this is an entry point.
"""

        try:
            generated_code = lai.chat(
                file_prompt, stream=False, thinking=False, temp=0.0, max_tokens=4096
            )
            generated_code = generated_code.strip()
            if generated_code.startswith("```"):
                lines = generated_code.splitlines()
                if lines and lines[0].startswith("```"):
                    lines = lines[1:]
                if lines and lines[-1].strip() == "```":
                    lines = lines[:-1]
                generated_code = "\n".join(lines).strip()

            if is_python:
                try:
                    compile(generated_code, file_path, "exec")
                except SyntaxError as exc:
                    print(f"   ❌ Syntax error in {file_path}: {exc}")
                    failed_count += 1
                    continue

            target = os.path.join(path, file_path)
            os.makedirs(os.path.dirname(os.path.abspath(target)), exist_ok=True)
            with open(target, "w", encoding="utf-8") as handle:
                handle.write(generated_code)
                if generated_code and not generated_code.endswith("\n"):
                    handle.write("\n")
            print(f"   ✅ Generated {file_path}")
            success_count += 1
        except Exception as exc:
            print(f"   ❌ Failed: {exc}")
            failed_count += 1

    # Step 3: Initialize git if requested
    if args.git:
        subprocess.run(["git", "init"], cwd=path)
        print("\n📦 Git repository initialized")

    # Step 4: Install dependencies if requirements.txt exists
    req_path = os.path.join(path, "requirements.txt")
    if os.path.exists(req_path) and args.install:
        print("\n📦 Installing dependencies...")
        subprocess.run(["pip", "install", "-r", req_path], cwd=path)

    # Summary
    print(f'\n{"=" * 50}')
    print("🎉 Project generation complete!")
    print(f"✅ Successful: {success_count}")
    print(f"❌ Failed: {failed_count}")
    print(f"📁 Location: {os.path.abspath(path)}")

    if failed_count == 0:
        print("\n🚀 Ready to run! Try:")
        print(f"   cd {path}")
        if os.path.exists(os.path.join(path, "requirements.txt")):
            print("   pip install -r requirements.txt")
        print("   python main.py  # or whatever the entry point is")


def config_cmd(lai: LAI, args):
    config_file = os.path.expanduser("~/.lai/config.json") if args.global_ else "./.lai/config.json"
    os.makedirs(os.path.dirname(config_file), exist_ok=True)
    config = {}
    if os.path.exists(config_file):
        with open(config_file) as f:
            config = json.load(f)
    if args.action == "get":
        print(json.dumps(config.get(args.key, {}), indent=2))
    elif args.action == "set":
        config[args.key] = json.loads(args.value) if args.value.startswith("{") else args.value
        with open(config_file, "w") as f:
            json.dump(config, f, indent=2)
    elif args.action == "list":
        print(json.dumps(config, indent=2))
    elif args.action == "edit":
        editor = os.environ.get("EDITOR", "vim")
        subprocess.run([editor, config_file], check=False)


def install_cmd(lai: LAI, args):
    pip = [sys.executable, "-m", "pip"]
    if args.requirements:
        subprocess.run(pip + ["install", "-r", args.requirements], check=True)
    if args.packages:
        subprocess.run(pip + ["install"] + args.packages, check=True)
    if args.dev:
        # `pip install --dev` is not a valid flag. Editable install with the
        # project's optional dev dependencies is the portable equivalent.
        subprocess.run(pip + ["install", "-e", ".[dev]"], check=True)
    if not (args.requirements or args.packages or args.dev):
        print("Nothing to install. Use packages, --requirements, or --dev.")


def update_cmd(lai: LAI, args):
    pip = [sys.executable, "-m", "pip"]
    if args.all:
        result = subprocess.run(
            pip + ["list", "--outdated", "--format=freeze"],
            capture_output=True,
            text=True,
        )
        print(result.stdout or result.stderr)
        outdated = [line.split("==", 1)[0] for line in result.stdout.splitlines() if "==" in line]
        if outdated:
            cmd = pip + ["install", "--upgrade"] + outdated
            if args.dry_run:
                print("DRY RUN:", " ".join(cmd))
            else:
                subprocess.run(cmd, check=True)
    if args.packages:
        cmd = pip + ["install", "--upgrade"] + args.packages
        if args.dry_run:
            print("DRY RUN:", " ".join(cmd))
        else:
            subprocess.run(cmd, check=True)


def exec_cmd(lai: LAI, args):
    cwd = args.cwd or os.getcwd()
    cmd = args.command if isinstance(args.command, str) else " ".join(args.command)
    result = subprocess.run(cmd, shell=True, cwd=cwd, capture_output=True, text=True)  # nosec B602
    print(result.stdout)
    if result.stderr:
        print(result.stderr, file=sys.stderr)


def doctor_cmd(lai: LAI, args):
    print("Diagnosing environment...")
    checks = [
        ("Python", ["python3", "--version"]),
        ("Git", ["git", "--version"]),
        ("Docker", ["docker", "--version"]),
        ("Node", ["node", "--version"]),
        ("Docker Compose", ["docker-compose", "--version"]),
    ]
    for name, cmd in checks:
        try:
            subprocess.run(cmd, shell=False, check=True, capture_output=True)
            print(f"✓ {name}")
        except Exception:
            print(f"✗ {name} - NOT FOUND")
            if args.fix:
                print(f"  Would install {name}...")
    if args.fix:
        print("Auto-fix not yet implemented")


def clean_cmd(lai: LAI, args):
    patterns = []
    if args.all or args.cache:
        patterns += [
            "**/__pycache__",
            "**/.pytest_cache",
            "**/.mypy_cache",
            "**/.ruff_cache",
            "**/*.pyc",
        ]
    if args.all or args.build:
        patterns += ["**/build", "**/dist", "**/*.egg-info"]
    removed = 0
    for pattern in patterns:
        for path in glob.glob(pattern, recursive=True):
            if os.path.isdir(path):
                shutil.rmtree(path, ignore_errors=True)
            elif os.path.exists(path):
                try:
                    os.remove(path)
                except OSError:
                    pass
            print(f"Removed: {path}")
            removed += 1
    if not removed:
        print("Nothing to clean.")


def ocr_cmd(args):
    """Extrae texto de una imagen usando OCR local (tesseract)."""
    import subprocess

    image_path = args.image
    if not os.path.exists(image_path):
        print(f"ERROR: Imagen no encontrada: {image_path}", file=sys.stderr)
        sys.exit(1)

    lang = getattr(args, "lang", "spa+eng")
    try:
        result = subprocess.run(
            ["tesseract", image_path, "stdout", "-l", lang],
            capture_output=True,
            text=True,
            timeout=60,
        )
        if result.returncode != 0:
            print(f"ERROR: tesseract falló: {result.stderr}", file=sys.stderr)
            sys.exit(1)
        text = result.stdout.strip()
        if not text:
            print("(no se detectó texto en la imagen)")
            return
        if getattr(args, "output", None):
            with open(args.output, "w", encoding="utf-8") as f:
                f.write(text + "\n")
            print(f"Texto guardado en: {args.output}")
        else:
            print(text)
    except FileNotFoundError:
        print(
            "ERROR: tesseract no está instalado. Instálalo con: sudo apt install tesseract-ocr",
            file=sys.stderr,
        )
        sys.exit(1)
    except subprocess.TimeoutExpired:
        print("ERROR: tesseract excedió el tiempo de espera (60s)", file=sys.stderr)
        sys.exit(1)


def serve_cmd(lai: LAI, args):
    lai.serve(host=args.host, port=args.port)


def status_cmd(lai: LAI, args):
    lai.status()


def models_cmd(lai: LAI, args):
    lai.models()


def tools_cmd(lai: LAI, args):
    lai.tools_list()


def version_cmd():
    """Show lai version."""
    print(f"lai {get_version()}")


def completion_cmd(args):
    """Generate shell completion script."""
    shell = getattr(args, "shell", "bash")
    print(_generate_completion(shell))


# ============================================================================
# MAIN CLI
# ============================================================================


def _generate_completion(shell: str) -> str:
    """Generate shell completion script for lai."""
    if shell == "bash":  # noqa: SIM116
        return """# lai bash completion
_lai_complete() {
    local cur prev opts
    COMPREPLY=()
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"

    local commands="chat generate code think auto run serve status models tools search find fix repair review diff test init project config install update exec doctor clean version"
    local global_opts="-m --model -u --base-url -t --temp --max-tokens --stream --no-stream --thinking --no-thinking --tools --no-tools --auto --yolo -v --verbose -q --quiet --help"

    case "${prev}" in
        lai)
            COMPREPLY=( $(compgen -W "${commands} ${global_opts}" -- ${cur}) )
            return 0
            ;;
        -m|--model)
            COMPREPLY=( $(compgen -W "qwen3-8b qwen3:8b phi-3.5-mini" -- ${cur}) )
            return 0
            ;;
        -u|--base-url)
            COMPREPLY=( $(compgen -W "http://localhost:8080/v1 http://localhost:8081/v1 http://localhost:11434/v1" -- ${cur}) )
            return 0
            ;;
        --max-tokens|-t|--temp)
            return 0
            ;;
        chat|generate)
            COMPREPLY=( $(compgen -W "${global_opts}" -- ${cur}) )
            return 0
            ;;
        auto)
            COMPREPLY=( $(compgen -W "--max-iterations --max-turns --no-cost ${global_opts}" -- ${cur}) )
            return 0
            ;;
        serve)
            COMPREPLY=( $(compgen -W "--host --port ${global_opts}" -- ${cur}) )
            return 0
            ;;
        review)
            COMPREPLY=( $(compgen -W "--focus --format ${global_opts}" -- ${cur}) )
            return 0
            ;;
        code)
            COMPREPLY=( $(compgen -W "--auto --yolo --max-iterations ${global_opts}" -- ${cur}) )
            return 0
            ;;
        fix|repair)
            COMPREPLY=( $(compgen -W "--type ${global_opts}" -- ${cur}) )
            return 0
            ;;
        search|find)
            COMPREPLY=( $(compgen -W "--type -i --ignore-case -r --recursive --max-depth ${global_opts}" -- ${cur}) )
            return 0
            ;;
        config)
            COMPREPLY=( $(compgen -W "get set list edit --global ${global_opts}" -- ${cur}) )
            return 0
            ;;
        install|update)
            COMPREPLY=( $(compgen -W "--dev --dry-run --all --requirements --packages ${global_opts}" -- ${cur}) )
            return 0
            ;;
        *)
            COMPREPLY=( $(compgen -W "${commands} ${global_opts}" -- ${cur}) )
            return 0
            ;;
    esac
}
complete -F _lai_complete lai
"""
    elif shell == "zsh":
        return """# lai zsh completion
#compdef lai
_lai() {
    local -a commands
    local -a global_opts
    commands=(
        'chat:Chat with AI'
        'generate:Generate text'
        'code:Generate code'
        'think:Thinking mode'
        'auto:Auto mode'
        'run:Run script'
        'serve:Start API server'
        'status:Check status'
        'models:List models'
        'tools:List tools'
        'search:Search code/files'
        'find:Find files'
        'fix:Fix code issues'
        'repair:Alias for fix'
        'review:Code review'
        'diff:Show diff'
        'test:Run tests'
        'init:Initialize project'
        'project:Generate complete project'
        'config:Manage configuration'
        'install:Install dependencies'
        'update:Update dependencies'
        'exec:Execute command in project context'
        'doctor:Diagnose environment'
        'clean:Clean build artifacts'
        'version:Show version'
    )
    global_opts=(
        '-m[Model to use]:model:(qwen3-8b qwen3:8b phi-3.5-mini)'
        '-u[Base URL for API]:url:(http://localhost:8080/v1 http://localhost:8081/v1 http://localhost:11434/v1)'
        '-t[Temperature]:float:'
        '--max-tokens[Max tokens]:int:'
        '--stream[Stream output]'
        '--no-stream[Disable streaming]'
        '--thinking[Enable thinking mode]'
        '--no-thinking[Disable thinking mode]'
        '--tools[Enable tools]'
        '--no-tools[Disable tools]'
        '--auto[Auto mode]'
        '--yolo[YOLO mode]'
        '-v[Verbose output]'
        '-q[Quiet mode]'
        '--help[Show help]'
    )
    _arguments -C \
        "${global_opts[@]}" \
        '1: :($commands)' \
        '*::arg:->subcmds' && return 0

    if (( CURRENT == 1 )); then
        compadd -a commands
        return
    fi

    case "${words[1]}" in
        chat|generate)
            _arguments "${global_opts[@]}" ;;
        auto)
            _arguments "${global_opts[@]}" \
                '--max-iterations[Max iterations]:int:' \
                '--max-turns[Max tool turns]:int:' \
                '--no-cost[Disable cost tracking]' ;;
        serve)
            _arguments "${global_opts[@]}" \
                '--host[Bind address]:string:' \
                '--port[Port]:int:' ;;
        review)
            _arguments "${global_opts[@]}" \
                '--focus[Focus area]:string:' \
                '--format[Output format]:string:(text json markdown sarif)' ;;
        code)
            _arguments "${global_opts[@]}" \
                '--auto' '--yolo' \
                '--max-iterations[Max iterations]:int:' ;;
        fix|repair)
            _arguments "${global_opts[@]}" \
                '--type[Type of fix]:string:(lint format imports types all)' ;;
        search|find)
            _arguments "${global_opts[@]}" \
                '--type[File type]:string:' \
                '(-i --ignore-case)'{-i,--ignore-case}'[Case insensitive]' \
                '(-r --recursive)'{-r,--recursive}'[Recursive]' \
                '--max-depth[Max depth]:int:' ;;
        config)
            _arguments "${global_opts[@]}" \
                '1:action:(get set list edit)' \
                '--global[Global config]' ;;
        install|update)
            _arguments "${global_opts[@]}" \
                '--dev[Install dev dependencies]' \
                '--dry-run[Dry run]' \
                '--all[All packages]' \
                '--requirements[From requirements.txt]' \
                '--packages[Packages to install]:string:' ;;
    esac
}
compdef _lai lai
"""
    elif shell == "fish":
        return """# lai fish completion
function __fish_lai_complete
    set -l commands chat generate code think auto run serve status models tools search find fix repair review diff test init project config install update exec doctor clean version
    set -l global_opts -m --model -u --base-url -t --temp --max-tokens --stream --no-stream --thinking --no-thinking --tools --no-tools --auto --yolo -v --verbose -q --quiet --help

    set -l cmd (commandline -opc)
    if test (count $cmd) -eq 1
        echo $commands $global_opts
        return
    end

    switch $cmd[1]
        case lai
            echo $commands $global_opts
        case "-m" "--model"
            echo "qwen3-8b qwen3:8b phi-3.5-mini"
        case "-u" "--base-url"
            echo "http://localhost:8080/v1 http://localhost:8081/v1 http://localhost:11434/v1"
        case "--max-tokens" "-t" "--temp"
        case chat generate
            echo $global_opts
        case auto
            echo "--max-iterations --max-turns --no-cost $global_opts"
        case serve
            echo "--host --port $global_opts"
        case review
            echo "--focus --format $global_opts"
        case code
            echo "--auto --yolo --max-iterations $global_opts"
        case fix repair
            echo "--type $global_opts"
        case search find
            echo "--type -i --ignore-case -r --recursive --max-depth $global_opts"
        case config
            echo "get set list edit --global $global_opts"
        case install update
            echo "--dev --dry-run --all --requirements --packages $global_opts"
        case "*"
            echo "$commands $global_opts"
    end
end

complete -c lai -f -a "(__fish_lai_complete)"
"""
    else:
        return f"Unsupported shell: {shell}"


def cli():
    parser = argparse.ArgumentParser(
        prog="lai",
        description="Local AI CLI Tool - Qwen3-8B via llama.cpp",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  lai chat "hello world"
  lai chat -i                    # interactive REPL
  lai chat "hello" --thinking
  lai generate "write a hello world in python"
  lai code "create a hello world function" hello.py
  lai think "how to implement quicksort"
  lai auto "create a REST API with FastAPI"
  lai run script.py
  lai serve --port 8080
  lai status
  lai models
  lai tools
  lai auto "create a REST API with FastAPI"
  lai run script.py --yolo
        """,
    )

    parser.add_argument("--version", action="version", version=f"lai {get_version()}")
    parser.add_argument("-m", "--model", default="qwen3-8b", help="Model to use")
    parser.add_argument(
        "-u", "--base-url", default="http://localhost:8080/v1", help="Base URL for API"
    )
    parser.add_argument(
        "--provider",
        default="ollama",
        choices=["ollama", "llama-cpp", "openai", "anthropic", "gemini", "custom"],
        help="Model provider (default: ollama)",
    )
    parser.add_argument(
        "--api-key", default=None, help="API key for remote providers (default: None)"
    )
    parser.add_argument(
        "--allow-remote",
        action="store_true",
        help="Allow non-local endpoints (bypasses Rule 4 local-only guard)",
    )
    parser.add_argument(
        "-l", "--lang", default="es", choices=["es", "en"], help="Language (es|en, default: es)"
    )
    parser.add_argument("-t", "--temp", type=float, default=0.7, help="Temperature")
    parser.add_argument("--max-tokens", type=int, default=4096, help="Max tokens")
    parser.add_argument("--stream", action="store_true", help="Stream output")
    parser.add_argument("--no-stream", action="store_true", help="Disable streaming")
    parser.add_argument("--thinking", action="store_true", help="Enable thinking mode")
    parser.add_argument("--no-thinking", action="store_true", help="Disable thinking mode")
    parser.add_argument("--tools", action="store_true", help="Enable tools")
    parser.add_argument("--no-tools", action="store_true", help="Disable tools")
    parser.add_argument(
        "--yolo",
        action="store_true",
        help="YOLO mode: no confirmations, no approvals, full autonomy",
    )
    parser.add_argument("--auto", action="store_true", help="Auto mode")
    parser.add_argument("-v", "--verbose", action="count", default=0, help="Verbose output")
    parser.add_argument("-q", "--quiet", action="store_true", help="Quiet mode")

    subparsers = parser.add_subparsers(dest="command", help="Commands")

    # Chat
    chat_parser = subparsers.add_parser("chat", help="Chat with AI")
    chat_parser.add_argument("prompt", nargs="*", help="Prompt")
    chat_parser.add_argument("-i", "--interactive", action="store_true", help="Interactive REPL")
    chat_parser.add_argument("--stream", action="store_true", help="Stream output")
    chat_parser.add_argument("--no-stream", action="store_true", help="Disable streaming")
    chat_parser.add_argument("--thinking", action="store_true", help="Enable thinking mode")
    chat_parser.add_argument("--no-thinking", action="store_true", help="Disable thinking mode")
    chat_parser.add_argument("--temp", type=float, help="Temperature")
    chat_parser.add_argument("--max-tokens", type=int, help="Max tokens")
    chat_parser.set_defaults(func=chat_cmd)

    # Generate
    gen_parser = subparsers.add_parser("generate", help="Generate text")
    gen_parser.add_argument("prompt", nargs="*", help="Prompt")
    gen_parser.set_defaults(func=generate_cmd)

    # Code
    code_parser = subparsers.add_parser("code", help="Generate code")
    code_parser.add_argument("description", help="Description")
    code_parser.add_argument("filename", help="Output file")
    code_parser.add_argument("--auto", action="store_true")
    code_parser.add_argument("--yolo", action="store_true")
    code_parser.add_argument(
        "--max-iterations", type=int, default=3, help="Max iterations for code generation"
    )
    code_parser.set_defaults(func=lambda a: code_cmd(get_lai_instance(), a))

    # Think
    think_parser = subparsers.add_parser("think", help="Thinking mode")
    think_parser.add_argument("problem", help="Problem")
    think_parser.set_defaults(func=lambda a: think_cmd(get_lai_instance(), a))

    # Auto
    auto_parser = subparsers.add_parser("auto", help="Auto mode")
    auto_parser.add_argument("goal", help="Goal")
    auto_parser.add_argument("--max-iterations", type=int, default=10, help="Max iterations")
    auto_parser.add_argument(
        "--max-turns", type=int, default=20, help="Max tool turns (default: 20)"
    )
    auto_parser.add_argument("--no-cost", action="store_true", help="Disable cost tracking")
    auto_parser.set_defaults(func=lambda a: auto_cmd(get_lai_instance(), a))

    # Run
    run_parser = subparsers.add_parser("run", help="Run script")
    run_parser.add_argument("script", help="Script file")
    run_parser.set_defaults(func=lambda a: run_cmd(get_lai_instance(), a))

    # Serve
    serve_parser = subparsers.add_parser("serve", help="Start API server")
    serve_parser.add_argument(
        "--host", default="127.0.0.1", help="Bind address (default: loopback)"
    )
    serve_parser.add_argument("--port", type=int, default=8082, help="Port (default: 8082)")
    serve_parser.set_defaults(func=lambda a: serve_cmd(get_lai_instance(), a))

    # Status
    status_parser = subparsers.add_parser("status", help="Check status")
    status_parser.set_defaults(func=lambda a: status_cmd(get_lai_instance(), a))

    # Models
    models_parser = subparsers.add_parser("models", help="List models")
    models_parser.set_defaults(func=lambda a: models_cmd(get_lai_instance(), a))

    # Tools
    tools_parser = subparsers.add_parser("tools", help="List tools")
    tools_parser.set_defaults(func=lambda a: tools_cmd(get_lai_instance(), a))

    # Version
    version_parser = subparsers.add_parser("version", help="Show version")
    version_parser.set_defaults(func=lambda _: version_cmd())

    # Completion
    completion_parser = subparsers.add_parser("completion", help="Generate shell completion script")
    completion_parser.add_argument(
        "shell",
        choices=["bash", "zsh", "fish"],
        default="bash",
        nargs="?",
        help="Shell type (bash|zsh|fish)",
    )
    completion_parser.set_defaults(func=lambda a: completion_cmd(a))

    # Search
    search_parser = subparsers.add_parser("search", help="Search code/files")
    search_parser.add_argument("pattern", help="Pattern to search")
    search_parser.add_argument("path", nargs="?", default=".", help="Path to search")
    search_parser.add_argument("--type", help="File type filter (e.g. py, js, md)")
    search_parser.add_argument("-i", "--ignore-case", action="store_true", help="Case insensitive")
    search_parser.add_argument("-r", "--recursive", action="store_true", help="Recursive search")
    search_parser.set_defaults(func=lambda a: search_cmd(get_lai_instance(), a))

    # Find
    find_parser = subparsers.add_parser("find", help="Find files")
    find_parser.add_argument("pattern", help="File name pattern")
    find_parser.add_argument("path", nargs="?", default=".", help="Path to search")
    find_parser.add_argument(
        "--type", choices=["f", "d", "l"], help="File type (f=file, d=dir, l=link)"
    )
    find_parser.add_argument("--max-depth", type=int, help="Max depth")
    find_parser.set_defaults(func=lambda a: find_cmd(get_lai_instance(), a))

    # Fix
    fix_parser = subparsers.add_parser("fix", help="Fix code issues")
    fix_parser.add_argument("path", help="File or directory to fix")
    fix_parser.add_argument("--auto", action="store_true", help="Auto-fix without confirmation")
    fix_parser.add_argument(
        "--type",
        choices=["lint", "format", "imports", "types", "all"],
        default="all",
        help="Type of fix",
    )
    fix_parser.set_defaults(func=lambda a: fix_cmd(get_lai_instance(), a))

    # Fix (alias for fix)
    fix_parser2 = subparsers.add_parser("repair", help="Alias for fix")
    fix_parser2.add_argument("path", help="File or directory to repair")
    fix_parser2.add_argument("--auto", action="store_true")
    fix_parser2.set_defaults(func=lambda a: fix_cmd(get_lai_instance(), a))

    # Review
    review_parser = subparsers.add_parser("review", help="Code review")
    review_parser.add_argument("path", help="File or directory to review")
    review_parser.add_argument(
        "--focus", choices=["security", "performance", "style", "bugs", "all"], default="all"
    )
    review_parser.add_argument(
        "--format", choices=["text", "json", "markdown", "sarif"], default="text"
    )
    review_parser.set_defaults(func=lambda a: review_cmd(get_lai_instance(), a))

    # Diff
    diff_parser = subparsers.add_parser("diff", help="Show diff")
    diff_parser.add_argument("file1", help="First file")
    diff_parser.add_argument("file2", help="Second file")
    diff_parser.add_argument("--context", type=int, default=3, help="Context lines")
    diff_parser.set_defaults(func=lambda a: diff_cmd(get_lai_instance(), a))

    # Test
    test_parser = subparsers.add_parser("test", help="Run tests")
    test_parser.add_argument("path", nargs="?", default=".", help="Path to test")
    test_parser.add_argument("--pattern", help="Test file pattern")
    test_parser.add_argument("-v", "--verbose", action="store_true")
    test_parser.add_argument("--coverage", action="store_true")
    test_parser.set_defaults(func=lambda a: test_cmd(get_lai_instance(), a))

    # Init
    init_parser = subparsers.add_parser("init", help="Initialize project")
    init_parser.add_argument(
        "type",
        choices=["python", "fastapi", "flask", "django", "react", "vue", "svelte", "cli", "lib"],
        help="Project type",
    )
    init_parser.add_argument("name", nargs="?", help="Project name")
    init_parser.add_argument("--path", default=".", help="Target directory")
    init_parser.add_argument("--git", action="store_true", help="Initialize git repo")
    init_parser.set_defaults(func=lambda a: init_cmd(get_lai_instance(), a))

    # Project
    project_parser = subparsers.add_parser(
        "project", help="Generate complete project from description"
    )
    project_parser.add_argument("description", nargs="+", help="Project description")
    project_parser.add_argument("--path", default=".", help="Target directory")
    project_parser.add_argument("--git", action="store_true", help="Initialize git repo")
    project_parser.add_argument(
        "--install", action="store_true", help="Install dependencies after generation"
    )
    project_parser.add_argument("--yes", "-y", action="store_true", help="Skip confirmation prompt")
    project_parser.add_argument("--yolo", action="store_true", help="YOLO mode (no confirmations)")
    project_parser.set_defaults(func=lambda a: project_cmd(get_lai_instance(), a))

    # Config
    config_parser = subparsers.add_parser("config", help="Manage configuration")
    config_parser.add_argument("action", choices=["get", "set", "list", "edit"], help="Action")
    config_parser.add_argument("key", nargs="?", help="Config key")
    config_parser.add_argument("value", nargs="?", help="Config value")
    config_parser.add_argument("--global", action="store_true", help="Global config")
    config_parser.set_defaults(func=lambda a: config_cmd(get_lai_instance(), a))

    # Install
    install_parser = subparsers.add_parser("install", help="Install dependencies")
    install_parser.add_argument("packages", nargs="*", help="Packages to install")
    install_parser.add_argument("--requirements", "-r", help="Requirements file")
    install_parser.add_argument("--dev", action="store_true", help="Install dev dependencies")
    install_parser.set_defaults(func=lambda a: install_cmd(get_lai_instance(), a))

    # Update
    update_parser = subparsers.add_parser("update", help="Update dependencies")
    update_parser.add_argument("packages", nargs="*", help="Packages to update")
    update_parser.add_argument("--all", action="store_true", help="Update all")
    update_parser.add_argument("--dry-run", action="store_true")
    update_parser.set_defaults(func=lambda a: update_cmd(get_lai_instance(), a))

    # Exec
    exec_parser = subparsers.add_parser("exec", help="Execute command in project context")
    exec_parser.add_argument("command", nargs=argparse.REMAINDER, help="Command to execute")
    exec_parser.add_argument("--cwd", help="Working directory")
    exec_parser.set_defaults(func=lambda a: exec_cmd(get_lai_instance(), a))

    # Doctor
    doctor_parser = subparsers.add_parser("doctor", help="Diagnose environment")
    doctor_parser.add_argument("--fix", action="store_true", help="Auto-fix issues")
    doctor_parser.set_defaults(func=lambda a: doctor_cmd(get_lai_instance(), a))

    # Clean
    clean_parser = subparsers.add_parser("clean", help="Clean build artifacts")
    clean_parser.add_argument("--all", action="store_true", help="Clean all")
    clean_parser.add_argument("--cache", action="store_true", help="Clean cache")
    clean_parser.add_argument("--build", action="store_true", help="Clean build artifacts")
    clean_parser.set_defaults(func=lambda a: clean_cmd(get_lai_instance(), a))

    # OCR
    ocr_parser = subparsers.add_parser(
        "ocr", help="Extraer texto de imagen con OCR local (tesseract)"
    )
    ocr_parser.add_argument("image", help="Ruta a la imagen")
    ocr_parser.add_argument(
        "--lang", default="spa+eng", help="Idiomas para tesseract (default: spa+eng)"
    )
    ocr_parser.add_argument("--output", "-o", help="Guardar texto extraído en archivo")
    ocr_parser.set_defaults(func=lambda a: ocr_cmd(a))

    # MCP
    mcp_parser = subparsers.add_parser("mcp", help="Start MCP server exposing lai tools")
    mcp_parser.add_argument(
        "--transport", default="stdio", choices=["stdio"], help="Transport (stdio only)"
    )
    mcp_parser.set_defaults(func=lambda _: mcp_cmd())

    # System One
    so_parser = subparsers.add_parser(
        "system-one", help="System One decision client (choice/noul/score)"
    )
    so_parser.add_argument(
        "--endpoint", default="http://localhost:11434/v1/systemone", help="System One endpoint"
    )
    so_parser.add_argument("--model", default="nimble", help="Decision model name")
    so_parser.add_argument(
        "--type", required=True, choices=["choice", "noul", "score"], help="Decision type"
    )
    so_parser.add_argument("--state", required=True, help="State/context")
    so_parser.add_argument("--question", required=True, help="Question")
    so_parser.add_argument("--options", nargs="*", help="Options for choice type")
    so_parser.add_argument("--scale", default="1-10", help="Scale for score type")
    so_parser.add_argument("--temp", type=float, default=0.7, help="Temperature for generation")
    so_parser.add_argument(
        "--precision", default="q4_k_m", help="Model precision (q4_k_m, q8_0, f16, etc.)"
    )
    so_parser.add_argument("--json", action="store_true", help="JSON output")
    so_parser.set_defaults(func=lambda a: system_one_cmd(get_lai_instance(), a))

    # ---------------------------------------------------------------
    # deguro – descubrimiento de modelos de IA locales y remotas
    # ---------------------------------------------------------------
    deguro_parser = subparsers.add_parser(
        "deguro", help="Descubrir modelos de IA locales y remotas (endpoints de inferencia)"
    )
    deguro_parser.add_argument(
        "--allow-remote",
        action="store_true",
        help="También escanear endpoints remotos (no loopback). Requiere consentimiento explícito.",
    )
    deguro_parser.add_argument(
        "--endpoint",
        "-e",
        action="append",
        default=[],
        help="Endpoint adicional a escanear (puede repetirse)",
    )
    deguro_parser.add_argument(
        "--timeout",
        type=float,
        default=3.0,
        help="Tiempo de espera por endpoint en segundos (default: 3.0)",
    )
    deguro_parser.add_argument(
        "--tarea",
        "-t",
        default="",
        help="Tarea a ejecutar en el benchmark entre modelos descubiertos",
    )
    deguro_parser.add_argument(
        "--criterios",
        "-c",
        default="",
        help="Criterios de evaluación separados por coma (ej: corrección,legibilidad,rendimiento)",
    )
    deguro_parser.add_argument(
        "--repetir",
        type=int,
        default=1,
        help="Número de repeticiones por modelo (default: 1)",
    )
    deguro_parser.set_defaults(func=lambda a: deguro_cmd(a))

    # RAG semantic search command
    rag_parser = subparsers.add_parser(
        "rag", help="Semantic search with local RAG (sentence-transformers + numpy)"
    )
    rag_parser.add_argument("query", help="Search query")
    rag_parser.add_argument("--collection", "-c", help="Collection name to search")
    rag_parser.add_argument("--top-k", type=int, default=5, help="Number of results")
    rag_parser.add_argument(
        "--index", action="store_true", help="Index current directory before searching"
    )
    rag_parser.add_argument(
        "--chunked",
        action="store_true",
        help="Use smart chunking for code files (functions, classes)",
    )
    rag_parser.add_argument(
        "--hybrid",
        action="store_true",
        help="Use hybrid search (vector + keyword TF-IDF)",
    )
    rag_parser.add_argument(
        "--chunk-size",
        type=int,
        default=2000,
        help="Max chunk size for chunked indexing (default: 2000)",
    )
    rag_parser.set_defaults(func=lambda a: rag_cmd(a))

    # ---------------------------------------------------------------
    # agents – sub-agentes especializados (multi-agente)
    # ---------------------------------------------------------------
    agents_parser = subparsers.add_parser(
        "agents", help="Sub-agentes especializados (multi-agente)"
    )
    agents_parser.add_argument(
        "action",
        choices=["list", "run", "pipeline", "collaborative"],
        help="Acción: listar, ejecutar agente, pipeline o colaborativo",
    )
    agents_parser.add_argument(
        "--agent", "-a", default="code", help="Nombre del sub-agente (default: code)"
    )
    agents_parser.add_argument("--task", "-t", default="", help="Tarea para el sub-agente")
    agents_parser.add_argument("--goal", "-g", default="", help="Meta para flujo colaborativo")
    agents_parser.set_defaults()

    # ---------------------------------------------------------------
    # complete – autocompletado de código (LSP-like)
    # ---------------------------------------------------------------
    complete_parser = subparsers.add_parser(
        "complete", help="Autocompletado de código (análisis estático AST)"
    )
    complete_parser.add_argument("file", help="Archivo de código para completar")
    complete_parser.add_argument(
        "--line", "-l", type=int, default=0, help="Línea del cursor (0-indexed)"
    )
    complete_parser.add_argument(
        "--column", "-c", type=int, default=0, help="Columna del cursor (0-indexed)"
    )
    complete_parser.add_argument(
        "--top-k", type=int, default=10, help="Número de resultados (default: 10)"
    )
    complete_parser.add_argument(
        "--index", action="store_true", help="Indexar proyecto antes de completar"
    )
    complete_parser.set_defaults(func=lambda a: complete_cmd(a))

    # ---------------------------------------------------------------
    # symbols – listar símbolos de un archivo o proyecto
    # ---------------------------------------------------------------
    symbols_parser = subparsers.add_parser(
        "symbols", help="Listar símbolos de código (clases, funciones, imports)"
    )
    symbols_parser.add_argument(
        "file", nargs="?", help="Archivo específico (opcional, si se omite usa todo el proyecto)"
    )
    symbols_parser.add_argument(
        "--kind", "-k", help="Filtrar por tipo: class, function, method, import, variable"
    )
    symbols_parser.set_defaults(func=lambda a: symbols_cmd(a))

    # ---------------------------------------------------------------
    # goto – ir a la definición de un símbolo
    # ---------------------------------------------------------------
    goto_parser = subparsers.add_parser("goto", help="Ir a la definición de un símbolo")
    goto_parser.add_argument("symbol", help="Nombre del símbolo a buscar")
    goto_parser.set_defaults(func=lambda a: goto_cmd(a))

    # ---------------------------------------------------------------
    # repomap – mapa compacto del repositorio para contexto de LLM
    # ---------------------------------------------------------------
    repomap_parser = subparsers.add_parser("repomap", help="Generar mapa compacto del repositorio")
    repomap_parser.add_argument(
        "--max-chars", type=int, default=8000, help="Máximo de caracteres (default: 8000)"
    )
    repomap_parser.set_defaults(func=lambda a: repomap_cmd(a))

    # ---------------------------------------------------------------
    # interactive – terminal interactivo continuo (sesión tipo REPL)
    # ---------------------------------------------------------------
    interactive_parser = subparsers.add_parser(
        "interactive", help="Terminal interactivo continuo (sesión chat con historial)"
    )
    interactive_parser.add_argument(
        "--no-stream", action="store_true", help="Desactivar streaming de respuesta"
    )
    interactive_parser.add_argument(
        "--thinking", action="store_true", help="Activar modo thinking (deepseek)"
    )
    interactive_parser.add_argument(
        "--no-thinking", action="store_true", help="Desactivar modo thinking"
    )
    interactive_parser.add_argument(
        "--temp", type=float, default=0.7, help="Temperatura del modelo (default: 0.7)"
    )
    interactive_parser.add_argument(
        "--max-tokens", type=int, default=4096, help="Máximo de tokens (default: 4096)"
    )

    args = parser.parse_args()

    if args.command is None:
        # No command provided: enter interactive chat mode by default
        interactive_args = argparse.Namespace(
            model=args.model,
            base_url=args.base_url,
            stream=False,
            no_stream=False,
            thinking=False,
            no_thinking=False,
            temp=args.temp or 0.7,
            max_tokens=args.max_tokens or 4096,
            interactive=True,
            prompt=[],
        )
        chat_cmd(interactive_args)
        return

    if args.quiet:
        import logging

        logging.getLogger().setLevel(logging.WARNING)

    # Configure the singleton before dispatch so --model/--base-url and the
    # global generation flags are not silently ignored by command lambdas.
    lai = get_lai_instance(
        model=args.model,
        base_url=args.base_url,
        lang=getattr(args, "lang", "es"),
        api_key=getattr(args, "api_key", None),
        allow_remote=getattr(args, "allow_remote", False),
    )
    lai.temp = args.temp
    lai.max_tokens = args.max_tokens
    lai.yolo = bool(getattr(args, "yolo", False))
    if lai.yolo:
        lai.tools.disable_approval()
    else:
        lai.tools.enable_approval()
    if getattr(args, "stream", False):
        lai.stream = True
    if getattr(args, "no_stream", False):
        lai.stream = False
    if getattr(args, "thinking", False):
        lai.thinking = True
    if getattr(args, "no_thinking", False):
        lai.thinking = False

    # Comando interactivo: terminal continuo (no usa args.func)
    if args.command == "interactive":
        interactive_cmd(lai, args)
        return

    # Comando agents: sub-agentes especializados (no usa args.func)
    if args.command == "agents":
        agents_cmd(lai, args)
        return

    # Comando complete: autocompletado de código (no usa args.func)
    if args.command == "complete":
        complete_cmd(args)
        return

    # Comando deguro: descubrimiento de modelos de IA (no usa args.func)
    if args.command == "deguro":
        deguro_cmd(args)
        return

    # Auto-start services (skip for commands that don't need llama.cpp/gateway)
    offline_commands = {
        "mcp",
        "system-one",
        "symbols",
        "goto",
        "repomap",
        "complete",
        "rag",
        "deguro",
    }
    if args.command not in offline_commands and not args.quiet:
        print("Checking services...")
        check_services()
        stopped = [name for name, info in SERVICES.items() if not info["running"]]
        for name, info in SERVICES.items():
            status = "Running" if info["running"] else "Stopped"
            print(f'  {name}: {status} (Port {info["port"]})')

        if stopped:
            print("\n⚠️  Algunos servicios básicos están apagados.")
            start_results = prompt_start_stopped_services()
            started = [n for n, ok in start_results.items() if ok]
            if started:
                print(f'\n✅ Servicios iniciados: {", ".join(started)}')
            else:
                print(
                    "\n⚠️  Ningún servicio se inició. Algunas funciones de LAI requieren llama.cpp u Ollama."
                )

    args.func(args)


def mcp_cmd() -> None:
    """Start the MCP server exposing lai tools via stdio."""
    import subprocess
    import sys

    server_path = os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "scripts", "mcp_server.py"
    )
    if not os.path.exists(server_path):
        print(f"ERROR: MCP server not found at {server_path}", file=sys.stderr)
        sys.exit(1)
    print("Starting lai MCP server (stdio transport)...", file=sys.stderr)
    subprocess.run([sys.executable, server_path])


def system_one_cmd(lai_instance: Any, args: Any) -> None:
    """System One decision client (choice/noul/score)."""
    from scripts.system_one_client import SystemOneClient

    client = SystemOneClient(endpoint=args.endpoint, model=args.model)
    result = client.decide(
        state=args.state,
        qtype=args.type,
        question=args.question,
        options=args.options,
        scale=args.scale,
        timeout=30.0,
    )

    if args.json:
        import json

        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        # Formatear salida legible
        if "error" in result:
            print(f'ERROR: {result["error"]}', file=sys.stderr)
            if result.get("detail"):
                print(result["detail"][:500], file=sys.stderr)
            sys.exit(1)

        answers = result.get("answers", {})
        if not answers:
            answers = {k: v for k, v in result.items() if k not in ("model", "state")}

        for qid, answer in answers.items():
            if isinstance(answer, dict):
                atype = answer.get("type", "unknown")
                value = answer.get("value", answer)
                confidence = answer.get("confidence", answer.get("probability", "N/A"))
                print(f"{qid} [{atype}]: {value} (confianza: {confidence})")
            else:
                print(f"{qid}: {answer}")


def rag_cmd(args):
    """Semantic search with local RAG."""
    rag = get_rag()
    if args.index:
        if args.chunked:
            stats = rag.add_directory_chunked(
                "default",
                ".",
                extensions=(".py", ".md", ".txt", ".json", ".yaml", ".yml"),
                max_chunk_size=args.chunk_size,
            )
            print(f'Indexed {stats["files"]} files, {stats["chunks_added"]} chunks.')
        else:
            count = rag.add_directory(
                "default",
                ".",
                extensions=(".py", ".md", ".txt", ".json", ".yaml", ".yml"),
            )
            print(f"Indexed {count} documents.")

    if args.hybrid:
        results = rag.search_hybrid(
            args.query,
            collection=args.collection,
            top_k=args.top_k,
            threshold=getattr(args, "threshold", 0.3),
        )
    else:
        results = rag.search(args.query, collection=args.collection, top_k=args.top_k)
    if not results:
        print("No results found.")
        return

    print(f"RAG results for: {args.query}")
    print("=" * 60)
    for i, r in enumerate(results, 1):
        print(f'\n[{i}] {r["id"]} (score: {r["score"]:.3f})')
        print(f'    Collection: {r["collection"]}')
        if r["metadata"].get("file"):
            print(f'    File: {r["metadata"]["file"]}')
        if r.get("vector_score") is not None:
            print(f'    Vector: {r["vector_score"]:.3f} | Keyword: {r["keyword_score"]:.3f}')
        text = r["text"]
        print(f'    {text[:400]}{"..." if len(text) > 400 else ""}')


def complete_cmd(args):
    """Autocompletado de código basado en análisis AST estático."""
    completer = get_completer()

    if args.index:
        stats = completer.index_project()
        print(f'Indexado: {stats["files"]} archivos, {stats["symbols"]} símbolos.')

    file_path = args.file
    try:
        source = Path(file_path).read_text(encoding="utf-8", errors="ignore")
    except FileNotFoundError:
        print(f"Error: archivo no encontrado: {file_path}", file=sys.stderr)
        return
    except Exception as e:
        print(f"Error leyendo archivo: {e}", file=sys.stderr)
        return

    completions = completer.complete(
        code=source,
        cursor_line=args.line,
        cursor_column=args.column,
        max_results=args.top_k,
        file_path=file_path,
    )

    if not completions:
        print("No se encontraron sugerencias de completado.")
        return

    print(f"Autocompletado para {file_path} (línea {args.line}, columna {args.column}):")
    print("=" * 60)
    for i, item in enumerate(completions, 1):
        kind_str = f"[{item.kind}]"
        detail_str = f" {item.detail}" if item.detail else ""
        print(f"  {i}. {item.label}{kind_str}{detail_str}")
        if item.docstring:
            print(f'      {item.docstring[:120]}{"..." if len(item.docstring) > 120 else ""}')


def symbols_cmd(args):
    """Listar símbolos de código."""
    completer = get_completer()

    if args.file:
        file_path = args.file
        if not Path(file_path).exists():
            print(f"Error: archivo no encontrado: {file_path}", file=sys.stderr)
            return
        symbols = completer.extract_symbols(file_path)
        rel = os.path.relpath(file_path, completer.project_root)
    else:
        stats = completer.index_project()
        print(f'Proyecto: {stats["files"]} archivos, {stats["symbols"]} símbolos.')
        print()
        symbols = completer._symbols
        rel = None

    if args.kind:
        symbols = [s for s in symbols if s.kind == args.kind]

    if not symbols:
        print("No se encontraron símbolos.")
        return

    if rel:
        print(f"Símbolos en {rel}:")
    else:
        print("Símbolos del proyecto:")

    print("=" * 60)
    current_file = None
    for s in sorted(symbols, key=lambda x: (x.file, x.line)):
        if rel is None and s.file != current_file:
            current_file = s.file
            print(f"\n# {os.path.relpath(current_file, completer.project_root)}")
        if s.kind == "import":
            rendered = f"  {s.signature or s.name}"
        elif s.kind == "class":
            rendered = f'  class {s.name}{s.signature or ""}'
        elif s.kind == "function":
            rendered = f'  def {s.name}{s.signature or ""}'
        elif s.kind == "method":
            rendered = f'    def {s.name}{s.signature or ""}'
        else:
            rendered = f"  # var {s.name}"
        print(f"{rendered}  # L{s.line}")


def goto_cmd(args):
    """Ir a la definición de un símbolo."""
    completer = get_completer()
    completer.index_project()

    matches = [s for s in completer._symbols if s.name == args.symbol and s.kind != "import"]

    if not matches:
        print(f"Símbolo no encontrado: {args.symbol}")
        suggestions = sorted(
            {s.name for s in completer._symbols if args.symbol.lower() in s.name.lower()}
        )[:10]
        if suggestions:
            print(f'Sugerencias: {", ".join(suggestions)}')
        return

    # Clases/funciones antes que métodos/variables; a igualdad, el archivo
    # modificado más recientemente suele ser el que el usuario está editando.
    kind_rank = {"class": 0, "function": 0, "method": 1, "variable": 2}
    matches.sort(
        key=lambda s: (
            kind_rank.get(s.kind, 3),
            -Path(s.file).stat().st_mtime if Path(s.file).exists() else 0,
            s.file,
            s.line,
        )
    )
    found = matches[0]

    rel = os.path.relpath(found.file, completer.project_root)
    print(f"{args.symbol} definido en {rel}:{found.line} ({found.kind})")
    if len(matches) > 1:
        others = ", ".join(
            f"{os.path.relpath(s.file, completer.project_root)}:{s.line}" for s in matches[1:5]
        )
        print(f"Otras definiciones ({len(matches) - 1}): {others}")
    print("-" * 60)

    try:
        lines = Path(found.file).read_text(encoding="utf-8", errors="ignore").split("\n")
        start = max(0, found.line - 3)
        end = min(len(lines), found.line + 5)
        for i in range(start, end):
            marker = ">>> " if i == found.line - 1 else "    "
            print(f"{marker}{i + 1:4d}  {lines[i]}")
    except Exception as e:
        print(f"Error leyendo archivo: {e}", file=sys.stderr)


def repomap_cmd(args):
    """Generar mapa compacto del repositorio."""
    completer = get_completer()
    print(completer.get_repo_map(max_chars=args.max_chars))


def agents_cmd(lai: Any, args: Any) -> None:
    """Gestiona sub-agentes especializados (multi-agente)."""

    orchestrator = get_orchestrator(
        tools=lai.tools,
        model=lai.model,
        base_url=lai.base_url,
        api_key=getattr(lai, "api_key", None),
        allow_remote=getattr(lai, "allow_remote", False),
    )

    if args.action == "list":
        print("Sub-agentes disponibles:")
        for name in orchestrator.list_agents():
            print(f"  - {name}")
        return

    if args.action == "run":
        if not args.task:
            print('Error: se requiere --task para la acción "run"')
            return
        result = orchestrator.run_agent(args.agent, args.task)
        print(f"\n═══ {result.agent_name.upper()} ═══")
        print(result.output)
        if not result.success:
            print(f"\n[Resultado: fallido tras {result.iterations} iteración(es)]")
        return

    if args.action == "pipeline":
        if not args.task:
            print('Error: se requiere --task para la acción "pipeline"')
            return
        # Interpretar --task como "agente1:tarea1,agente2:tarea2,..."
        tasks = []
        for part in args.task.split(","):
            if ":" in part:
                agent_name, task_desc = part.split(":", 1)
                tasks.append({"agent": agent_name.strip(), "task": task_desc.strip()})
            else:
                tasks.append({"agent": args.agent, "task": part.strip()})
        results = orchestrator.run_pipeline(tasks)
        for result in results:
            print(f"\n═══ {result.agent_name.upper()} ═══")
            print(result.output)
        return

    if args.action == "collaborative":
        if not args.goal:
            print('Error: se requiere --goal para la acción "collaborative"')
            return
        output = orchestrator.run_collaborative(args.goal)
        print(output)
        return

    print(f"Acción desconocida: {args.action}")


def interactive_cmd(lai: Any, args: Any) -> None:
    """Terminal interactivo continuo (sesión tipo REPL con historial)."""

    import asyncio

    print("╔═══════════════════════════════════════════════╗")
    print("║      lai - Terminal Interactivo              ║")
    print("║      Local AI Code Assistant                 ║")
    print("╚═══════════════════════════════════════════════╝")
    print()
    print("Comandos especiales:")
    print("  /exit, /quit    - Salir")
    print("  /help           - Mostrar esta ayuda")
    print("  /clear          - Limpiar historial")
    print("  /history        - Ver historial de conversación")
    print("  /rag <query>    - Búsqueda semántica local (RAG)")
    print("  /index          - Indexar directorio actual en RAG")
    print("  /model          - Mostrar modelo actual")
    print("  /temp <n>       - Cambiar temperatura (0.0-2.0)")
    print("  /stream         - Alternar streaming on/off")
    print()
    print("Escribe tu consulta o un comando. Ctrl+C para salir.")
    print()

    history: list[dict[str, str]] = []
    stream_enabled = not getattr(args, "no_stream", False)
    thinking_enabled = getattr(args, "thinking", False)
    if getattr(args, "no_thinking", False):
        thinking_enabled = False

    while True:
        try:
            user_input = input("lai> ").strip()
        except (EOFError, KeyboardInterrupt):
            print("\n¡Hasta luego!")
            break

        if not user_input:
            continue

        # Comandos especiales
        if user_input.startswith("/"):
            parts = user_input.split(None, 1)
            cmd = parts[0].lower()
            arg = parts[1] if len(parts) > 1 else ""

            if cmd in ("/exit", "/quit"):
                print("¡Hasta luego!")
                break

            if cmd == "/help":
                print(
                    "Comandos disponibles: /exit, /quit, /help, /clear, /history, /rag, /index, /model, /temp, /stream"
                )
                continue

            if cmd == "/clear":
                history.clear()
                print("Historial limpiado.")
                continue

            if cmd == "/history":
                if not history:
                    print("Historial vacío.")
                else:
                    for i, entry in enumerate(history, 1):
                        role = entry["role"]
                        text = entry["content"][:100]
                        print(
                            f'  {i}. [{role}] {text}{"..." if len(entry["content"]) > 100 else ""}'
                        )
                continue

            if cmd == "/rag":
                if not arg:
                    print("Uso: /rag <consulta>")
                    continue
                rag = get_rag()
                results = rag.search(arg, top_k=5)
                if not results:
                    print("No se encontraron resultados en RAG.")
                else:
                    print(f"RAG results for: {arg}")
                    for i, r in enumerate(results, 1):
                        print(f'\n  [{i}] {r["id"]} (score: {r["score"]:.3f})')
                        if r["metadata"].get("file"):
                            print(f'      File: {r["metadata"]["file"]}')
                        print(f'      {r["text"][:300]}{"..." if len(r["text"]) > 300 else ""}')
                continue

            if cmd == "/index":
                rag = get_rag()
                try:
                    count = rag.add_directory(
                        "interactive",
                        ".",
                        extensions=(".py", ".md", ".txt", ".json", ".yaml", ".yml"),
                    )
                    print(f'Indexados {count} documentos en colección "interactive".')
                except Exception as e:
                    print(f"Error indexando: {e}")
                continue

            if cmd == "/model":
                print(f"Modelo actual: {lai.model}")
                print(f"Base URL: {lai.base_url}")
                continue

            if cmd == "/temp":
                if not arg:
                    print(f"Temperatura actual: {lai.temp}")
                    continue
                try:
                    lai.temp = float(arg)
                    print(f"Temperatura establecida a {lai.temp}")
                except ValueError:
                    print("Temperatura inválida. Usa un número entre 0.0 y 2.0.")
                continue

            if cmd == "/stream":
                stream_enabled = not stream_enabled
                print(f'Streaming: {"activado" if stream_enabled else "desactivado"}')
                continue

            print(f"Comando desconocido: {cmd}. Escribe /help para ver comandos.")
            continue

        # Consulta normal al modelo
        history.append({"role": "user", "content": user_input})

        # Construir prompt con historial reciente (últimos 6 turnos)
        recent = history[-12:]
        prompt_parts = []
        for entry in recent:
            role = entry["role"]
            content = entry["content"]
            if role == "user":
                prompt_parts.append(f"Usuario: {content}")
            else:
                prompt_parts.append(f"Asistente: {content}")
        full_prompt = "\n".join(prompt_parts)

        print("Asistente: ", end="", flush=True)

        try:
            response = asyncio.run(
                lai._chat(
                    prompt=full_prompt,
                    stream=stream_enabled,
                    thinking=thinking_enabled,
                    temp=lai.temp,
                    max_tokens=lai.max_tokens,
                )
            )
            if not stream_enabled:
                print(response)
            history.append({"role": "assistant", "content": response})
        except Exception as e:
            print(f"Error: {e}")
            history.pop()  # quitar el user entry si falló


def deguro_cmd(args: Any) -> None:
    """Descubre y compara modelos de IA locales y remotas.

    Descubre endpoints de inferencia (llama.cpp, Ollama) y permite
    comparar el mismo prompt entre múltiples modelos para evaluar
    cuál da mejores resultados.
    """
    from deguro import Deguro

    discoverer = Deguro(
        allow_remote=args.allow_remote,
        timeout=args.timeout,
        extra_endpoints=args.endpoint,
    )

    print("╔═══════════════════════════════════════════════════════════════╗")
    print("║  lai deguro - Descubrimiento y comparación de modelos de IA   ║")
    print("╚═══════════════════════════════════════════════════════════════╝")
    print()

    # Paso 1: Descubrir modelos disponibles
    print(">>> Fase 1: Descubriendo modelos disponibles...")
    result = discoverer.discover()

    print(f"\nEndpoints escaneados: {result.scanned_endpoints}")

    if result.errors:
        print("\n--- Errores / omitidos ---")
        for e in result.errors:
            print(f"  ! {e}")

    all_models = result.local + result.remote

    if not all_models:
        print("\nNo se encontraron modelos disponibles.")
        print("\nSugerencia: asegúrate de tener llama.cpp o Ollama ejecutándose.")
        print("  Ejemplo: python3 lai.py deguro --endpoint http://127.0.0.1:8080/v1")
        return

    # Mostrar modelos descubiertos
    if result.local:
        print("\n--- Modelos locales ---")
        for i, m in enumerate(result.local, 1):
            print(f"  {i}. {m.name} [{m.provider}] @ {m.endpoint}")

    if result.remote:
        print("\n--- Modelos remotos ---")
        for i, m in enumerate(result.remote, len(result.local) + 1):
            print(f"  {i}. {m.name} [{m.provider}] @ {m.endpoint}")

    # Mejor candidato local
    best = discoverer.discover_best_local()
    if best:
        print(f"\n>>> Modelo recomendado: {best.name} @ {best.endpoint}")

    # Paso 2: Comparación de respuestas y benchmarking (si se pide un prompt o tarea)
    prompt = getattr(args, "prompt", None)
    tarea = getattr(args, "tarea", "")
    criterios_raw = getattr(args, "criterios", "")
    repetir = max(1, getattr(args, "repetir", 1) or 1)
    criterios = [c.strip() for c in criterios_raw.split(",") if c.strip()] if criterios_raw else []

    if not prompt and not tarea:
        print("\n>>> Para comparar respuestas entre modelos, usa:")
        print('    python3 lai.py deguro "tu prompt aquí"')
        print('    python3 lai.py deguro "tu prompt" --endpoint http://127.0.0.1:8080/v1')
        print("\n>>> Para hacer benchmarking entre agentes, usa:")
        print(
            '    python3 lai.py deguro --tarea "crea una función de ordenamiento" --criterios corrección,legibilidad'
        )
        return

    print("\n>>> AVISO: deguro no aplica censura ni filtros de modelo.")
    print("    Cualquier endpoint indicado con --endpoint es escaneado y comparado.")
    print("    Los endpoints remotos solo se usan con --allow-remote (consentimiento explícito).\n")

    # Seleccionar modelos para comparar (todos los descubiertos, sin censura)
    models_to_compare = all_models if all_models else []

    if not models_to_compare:
        print("No hay modelos disponibles para comparar.")
        return

    # ------------------------------------------------------------------
    # Fase 2a: Comparación directa de respuestas (prompt)
    # ------------------------------------------------------------------
    if prompt:
        print("\n>>> Fase 2a: Comparando respuestas para el prompt:")
        print(f'    "{prompt[:80]}{"..." if len(prompt) > 80 else ""}"')
        print()

        comparaciones: list[tuple[DiscoveredModel, str, str | None]] = []

        for m in models_to_compare:
            print(f'\n{"=" * 60}')
            print(f"MODELO: {m.name} [{m.provider}] @ {m.endpoint}")
            print(f'{"=" * 60}')

            respuestas_rep: list[str] = []
            errores_rep: list[str] = []

            for rep in range(1, repetir + 1):
                if repetir > 1:
                    print(f"\n  [Repetición {rep}/{repetir}]")
                try:
                    respuesta = _preguntar_modelo(m.endpoint, m.provider, prompt, args)
                    respuestas_rep.append(respuesta)
                except Exception as exc:
                    errores_rep.append(str(exc))
                    respuestas_rep.append("")

            respuesta_final = respuestas_rep[0] if respuestas_rep else ""
            error_final = errores_rep[0] if errores_rep else None
            comparaciones.append((m, respuesta_final, error_final))

            print(respuesta_final[:2000] + ("..." if len(respuesta_final) > 2000 else ""))

        # Resumen comparativo de respuestas
        print(f'\n{"=" * 60}')
        print("RESUMEN COMPARATIVO DE RESPUESTAS")
        print(f'{"=" * 60}')
        print(
            f'  {"Modelo":34s} {"Proveedor":16s} {"Estado":8s} {"Chars":>6s} {"Repeticiones":>12s}'
        )
        print(f'  {"-" * 34} {"-" * 16} {"-" * 8} {"-":>6} {"-":>12}')
        for m, respuesta, error in comparaciones:
            estado = "ERROR" if error else ("VACÍA" if not respuesta.strip() else "OK")
            tam = len(respuesta) if respuesta else 0
            reps = sum(1 for r in [respuesta] if r.strip()) if not error else 0
            print(f"  {m.name:34s} [{m.provider:14s}] {estado:8s} {tam:>6d} {reps:>12d}")

    # ------------------------------------------------------------------
    # Fase 2b: Benchmarking entre agentes (tarea + críticos separados)
    # ------------------------------------------------------------------
    if tarea:
        print("\n>>> Fase 2b: Benchmarking entre agentes para la tarea:")
        print(f'    "{tarea[:80]}{"..." if len(tarea) > 80 else ""}"')
        if criterios:
            print(f'    Criterios: {"; ".join(criterios)}')
        print()

        from lai_automode import AutoMode

        # Crear una instancia de lai para AutoMode
        lai_instance = get_lai_instance(
            model=args.model,
            base_url=args.base_url,
            lang=getattr(args, "lang", "es"),
        )

        benchmark_resultados: list[dict] = []

        for m in models_to_compare:
            print(f'\n{"=" * 60}')
            print(f"AGENTE MODELO: {m.name} [{m.provider}] @ {m.endpoint}")
            print(f'{"=" * 60}')

            # Configurar lai_instance para usar este endpoint
            lai_instance.base_url = m.endpoint
            lai_instance.model = _extraer_modelo_de_endpoint(m.endpoint)

            herramientas = lai_instance.tools

            mejor_resultado: str | None = None
            mejor_puntuacion = -1.0
            mejor_veredicto = ""
            mejor_feedback = ""
            errores: list[str] = []

            for rep in range(1, repetir + 1):
                if repetir > 1:
                    print(f"\n  [Repetición {rep}/{repetir}]")

                try:
                    auto = AutoMode(
                        goal=tarea,
                        tools=herramientas,
                        lai_instance=lai_instance,
                        max_iterations=6,
                        max_turns=15,
                        track_cost=False,
                        reflective=True,
                        max_reflection_rounds=3,
                    )
                    resultado = auto.run()

                    # Evaluar con crítico separado si hay criterios
                    puntuacion = 0.0
                    veredicto = "SIN CRITÉRIOS"
                    feedback = ""

                    if criterios and auto.orchestrator is not None:
                        critica = auto.orchestrator.critique(
                            output=resultado,
                            criteria=criterios,
                            context=f"Tarea: {tarea}\nModelo: {m.name} ({m.provider})",
                        )
                        puntuacion = critica.score
                        veredicto = critica.verdict
                        feedback = critica.feedback

                    if puntuacion > mejor_puntuacion:
                        mejor_puntuacion = puntuacion
                        mejor_resultado = resultado
                        mejor_veredicto = veredicto
                        mejor_feedback = feedback

                except Exception as exc:
                    errores.append(str(exc))
                    print(f"  Error en repetición {rep}: {exc}")

            benchmark_resultados.append(
                {
                    "modelo": m.name,
                    "proveedor": m.provider,
                    "endpoint": m.endpoint,
                    "resultado": mejor_resultado,
                    "puntuacion": mejor_puntuacion,
                    "veredicto": mejor_veredicto,
                    "feedback": mejor_feedback,
                    "errores": errores,
                }
            )

            if mejor_resultado:
                print(f"\n  >>> Mejor puntuación: {mejor_puntuacion:.1f}/100 ({mejor_veredicto})")
                print(f"  >>> Resultado:\n{mejor_resultado[:1500]}")
            elif errores:
                print(f"  >>> Falló en todas las repeticiones: {errores[0][:200]}")

        # Resumen del benchmark entre agentes
        print(f'\n{"=" * 60}')
        print("RESUMEN DEL BENCHMARK ENTRE AGENTES")
        print(f'{"=" * 60}')
        print(f'  {"Modelo":34s} {"Proveedor":16s} {"Puntuación":>10s} {"Veredicto":16s}')
        print(f'  {"-" * 34} {"-" * 16} {"-" * 10} {"-" * 16}')
        # Ordenar por puntuación descendente
        ordenados = sorted(benchmark_resultados, key=lambda r: r["puntuacion"], reverse=True)
        for r in ordenados:
            print(
                f'  {r["modelo"]:34s} [{r["proveedor"]:14s}] {r["puntuacion"]:>9.1f} {r["veredicto"]:16s}'
            )

        # Ganador
        if ordenados and ordenados[0]["puntuacion"] > 0:
            ganador = ordenados[0]
            print(
                f'\n>>> GANADOR: {ganador["modelo"]} [{ganador["proveedor"]}] '
                f'(puntuación {ganador["puntuacion"]:.1f}/100)'
            )
            print(f'    Veredicto: {ganador["veredicto"]}')
            if ganador["feedback"]:
                print(f'    Feedback clave: {ganador["feedback"][:300]}')


def _preguntar_modelo(endpoint: str, provider: str, prompt: str, args: Any) -> str:
    """Envía un prompt a un modelo específico y devuelve la respuesta.

    Sin censura: cualquier endpoint válido es consultado sin filtros de
    contenido ni restricciones de proveedor.
    """
    # Construir la URL del chat según el proveedor
    if provider == "ollama":
        chat_url = endpoint.replace("/v1", "") + "/api/chat"
        payload = {
            "model": _extraer_modelo_de_endpoint(endpoint),
            "messages": [{"role": "user", "content": prompt}],
            "stream": False,
        }
        resp = httpx.post(chat_url, json=payload, timeout=args.timeout * 2)
        resp.raise_for_status()
        data = resp.json()
        return data.get("message", {}).get("content", "") or ""
    else:
        # OpenAI-compatible (llama.cpp y otros)
        chat_url = f"{endpoint}/chat/completions"
        payload = {
            "model": _extraer_modelo_de_endpoint(endpoint),
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": getattr(args, "max_tokens", 1024) or 1024,
            "temperature": getattr(args, "temp", 0.7) or 0.7,
            "stream": False,
        }
        resp = httpx.post(chat_url, json=payload, timeout=args.timeout * 2)
        resp.raise_for_status()
        data = resp.json()
        choices = data.get("choices", [])
        if choices:
            return choices[0].get("message", {}).get("content", "") or ""
        return ""


def _extraer_modelo_de_endpoint(endpoint: str) -> str:
    """Intenta extraer el nombre del modelo del endpoint o usa un default.

    Sin censura: no filtra ni restringe nombres de modelo. Devuelve un
    default razonable si no se puede determinar.
    """
    if "ollama" in endpoint.lower():
        return "qwen3-8b"
    return "qwen3-8b"


if __name__ == "__main__":
    cli()
