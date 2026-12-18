# Medición: desbloqueo de serving LoRA y estado SWE

**Fecha:** 2026-12-17
**Reglas:** 12, 13, 17, 19, 22, 24, 25
**Alcance:** infraestructura local; no es una corrida agéntica n≥30 ni una campaña SWE nueva.

---

## 1. LoRA PEFT → GGUF y carga en llama.cpp

### Antes

- `llama-server.exe --lora adapter_model.safetensors` fallaba con:
  `gguf_init_from_file_ptr: invalid magic characters: '????', expected 'GGUF'`.
- El paquete WinGet `ggml.llamacpp` incluye `llama-server.exe`, `llama-quantize.exe` y `rpc-server.exe`, pero no el conversor LoRA.
- El paquete PyPI `gguf` 0.19.0 instala utilidades de metadata/endian/dump, pero no `convert_lora_to_gguf.py`.

### Acción ejecutada

1. `venv\Scripts\python.exe -m pip install gguf==0.19.0` (dependencia de runtime del conversor).
2. Checkout disperso oficial de llama.cpp para obtener `convert_lora_to_gguf.py`, `conversion/` y `gguf-py/`:
   `git clone --depth 1 --filter=blob:none --sparse https://github.com/ggml-org/llama.cpp.git`
   y `git sparse-checkout set conversion gguf-py`.
3. Conversión del adaptador local `experiments/especializacion/adapter-lora-r16`:

```powershell
python convert_lora_to_gguf.py `
  C:\DESA\lai\experiments\especializacion\adapter-lora-r16 `
  --base C:\DESA\lai\models\qwen2.5-coder-0.5b-instruct `
  --outfile adapter-lora-r16-f16.gguf `
  --outtype f16
```

Resultado real: `Model successfully exported`, `n_tensors = 336`, `total_size = 17.6M`, archivo de 17.619.872 bytes.

4. Carga de verificación con el GGUF base local de `qwen2.5-coder:0.5b` y el adaptador convertido:

```powershell
llama-server.exe -m <blob-qwen2.5-coder-0.5b.gguf> `
  --lora adapter-lora-r16-f16.gguf `
  --port 18099 --ctx-size 1024 -ngl 0
```

Evidencia de carga: `main: model loaded`, `main: server is listening on http://127.0.0.1:18099`, `all slots are idle`. El proceso de prueba se detuvo tras verificar la carga; no se dejó un servidor ocupando el puerto.

### Interpretación honesta

- Esto desbloquea el **camino de serving** de cualquier adaptador PEFT/LoRA local: entrenar/recuperar adaptador → GGUF → `llama-server --lora`.
- `adapter-lora-r16` es un especialista de código, no el especialista agéntico v2. En heldout quedó 9/12 vs 11/12 de la base; no es evidencia de mejora agéntica.
- Siguen ausentes los pesos de `toolcall_agentic_v2/` y las 24 trayectorias multi-turno completas. Sin A/B `auto` n≥30 con tests ocultos y control de olvido, la categoría 13 permanece en **45**.

Fuente de herramientas: repositorio oficial llama.cpp, `convert_lora_to_gguf.py` y paquete PyPI `gguf`; la búsqueda web adicional estuvo limitada por cuota HTTP 429 hasta 2026-12-19.

## 2. SWE-bench: harness e imágenes, no campaña nueva

- Docker Desktop está corriendo: servidor `29.9.3`, WSL `docker-desktop Running`.
- Imágenes locales presentes: `django__django-12209`, `pytest-dev__pytest-5809`, `scikit-learn__scikit-learn-14141`, `sphinx-doc__sphinx-8595`, `sympy__sympy-20916`, además de `python:3.12-alpine` y `ubuntu:22.04`.
- `swebench/bin/lai` existe como binario Linux para el contenedor.
- El reporte archivado `swebench/data/evaluation/oracle5/report.json` registra **5/5 RESOLVED_FULL** con parche oracle y esas mismas imágenes (2026-11-26): django, pytest, scikit-learn, sphinx y sympy. Es validación del evaluador/harness, no resultado de un modelo local.

El cuello restante para la categoría 14 es una campaña real de modelo local con denominador, pre-registro, `registry.jsonl` inmutable y n≥30 (o n<30 marcado PRELIMINAR con regla de tres para ceros). Sin esa corrida, 14 permanece en **45**; el oracle no se registra como capacidad de LAI.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
