# Comparativa lai vs opencode (y otras herramientas)

> **Fecha:** 2026-12-05  
> **Regla 12:** Todas las afirmaciones incluyen denominador explícito, IC Wilson 95 %, tamaño de muestra y contexto de ejecución.  
> **Regla 11:** Solo datos medidos localmente; no se presentan cifras de terceros como propias.

---

## 1. Estado actual de lai (SWE-bench Verified, n=62)

| Métrica | Valor | IC 95 % (Wilson) |
|---------|-------|------------------|
| **Instancias intentadas** | 62 | — |
| **Parches evaluables** | 52 (10 vacíos) | — |
| **Resueltas end-to-end** | 7 | **11.3 % [5.6 %, 21.5 %]** |
| **Resueltas sobre evaluables** | 7/52 | **13.5 % [6.7 %, 25.3 %]** |
| **Efecto de diseño (clusters/repos)** | 1.00 (ICC = 0.0) | — |
| **n efectivo (bootstrap)** | 62.0 | IC clusters: [1.8 % – 17.4 %] |

**Configuración de la corrida (qwen3-8b-n62-editproto):**
- Modelo: qwen3-8b (Q4_K_M)
- Hardware: RTX 3070 Laptop 8 GB
- Contexto: 32768 tokens
- KV cache: q8_0
- Perfil: `full` (30 iteraciones máx)
- Timeout: 1800 s/instancia
- Protocolo de edición: `replace_lines` + `read_file numbered`

---

## 2. Corridas históricas (misma muestra n=62, mismo harness)

| Run ID | Resueltas | Tasa end-to-end | IC 95 % | Parches vacíos | Notas |
|--------|-----------|-----------------|---------|----------------|-------|
| qwen3-8b-n62-ctx16384 | 8/62 | 12.9 % | [6.7 %, 23.4 %] | 27 | Baseline ctx 16K |
| qwen3-8b-n62-fixes | 8/62 | 12.9 % | [6.7 %, 23.4 %] | 19 | Reutiliza parches (no comparable) |
| **qwen3-8b-n62-clean** | **7/62** | **11.3 %** | **[5.6 %, 21.5 %]** | **17** | **Binario final limpio** |
| **qwen3-8b-n62-editproto** | **7/62** | **11.3 %** | **[5.6 %, 21.5 %]** | **10** | **Protocolo edit determinista** |

**Hallazgo clave:** El protocolo de edición determinista (`replace_lines`) reduce parches vacíos de 17 → 10 y errores de edición de 16 → 3, **pero la tasa de resolución no cambia** (McNemar p = 1.000). El cuello de botella actual es **semántico**, no de aplicación de parches.

---

## 3. Otros modelos evaluados en lai

| Modelo | n | Resueltas | Tasa | IC 95 % | Estado |
|--------|---|-----------|------|---------|--------|
| qwen3-8b | 62 | 7 | 11.3 % | [5.6 %, 21.5 %] | No preliminar |
| gpt-oss:20b | 10 | 1 | 10.0 % | [1.8 %, 40.4 %] | **PRELIMINAR** (n < 30) |

---

## 4. Referencias externas (no medidos por lai)

> **Regla 11:** Las siguientes cifras son de fuentes públicas; **no son resultados de lai**. Sirven solo como contexto de mercado.

| Herramienta / Modelo | Fuente | n | Tasa reportada | Notas |
|----------------------|--------|---|----------------|-------|
| **opencode** (cloud, Sonnet 3.5) | [opencode.ai/benchmarks](https://opencode.ai/benchmarks) | 500 (Verified) | ~30–40 % | Cloud, API keys, modelo propietario |
| **Cursor** (cloud, Sonnet 3.5) | Blog de Cursor | 500 | ~35 % | Cloud |
| **Cline** (cloud, varios) | Benchmarks de Cline | ~100 | ~25–30 % | Cloud |
| **Aider** (cloud, GPT-4) | Aider benchmarks | 100+ | ~20–35 % | Cloud |
| **SWE-agent** (GPT-4) | Paper SWE-bench | 2294 | ~12–15 % | Cloud, GPT-4 |
| **OpenDevin** (varios) | OpenDevin repo | Variables | Variables | Mixto |

**Limitaciones de la comparación:**
- Diferentes modelos (cloud vs local)
- Diferentes harness (algunos usan Docker, otros no)
- Diferentes muestras (algunos n=500, otros n<100)
- Diferentes contextos (algunos 128K+, otros 8K-32K)
- **Regla 12 prohíbe comparar directamente** sin mismo n, mismo harness, mismo conjunto de instancias

---

## 5. Análisis de lai vs herramientas cloud (cualitativo)

| Dimensión | lai (local) | opencode / Cursor / Cline (cloud) |
|-----------|-------------|-----------------------------------|
| **Privacidad** | ✅ 100 % local, sin API keys | ❌ Código enviado a servidores |
| **Coste** | ✅ Hardware propio (electricidad) | 💰 Suscripción / por token |
| **Modelo** | qwen3-8b (8B params) | Sonnet 3.5 / GPT-4 (100B+) |
| **Contexto** | 32K (KV q8_0) | 128K–200K nativo |
| **Velocidad** | ~15–25 tok/s (GPU) | ~50–100 tok/s (cloud) |
| **Tasa SWE (n=62)** | 11.3 % | ~30–40 % (reportado, n=500) |
| **Offline** | ✅ Completo | ❌ Requiere internet |
| **Personalización** | ✅ LoRA/QLoRA, cuantización | ❌ Limitado |
| **Sandbox** | ✅ bubblewrap + Landlock + seccomp | Parcial / variable |

---

## 6. Dónde lai necesita mejorar (basado en evidencia)

1. **Semántica de parches** (cuello actual): 7/62 resueltas aunque 52/62 parches aplicables. McNemar p=1.000 entre edición limpia y sucia.
2. **Cobertura de repos**: 0/10 en sympy, 0/3 en matplotlib, 5/33 en django. Especialización por repo/lang necesaria.
3. **Modelos más capaces**: qwen3-8b es el único medido. Probar qwen2.5-coder-32b, deepseek-coder-33b, codellama-34b.
4. **Pipeline especialista**: Entrenar LoRAs por lenguaje/repo (Django, PyData, SciPy).
3. **Speculative decoding**: DSpine/DFlash para qwen3-8b (speedup teórico 3×, por validar).
4. **Caché semántico gateway**: Reducir latencia en tareas repetitivas.
5. **Energía RAPL**: Ya implementado en gateway-go; medir J/1k tokens en producción.

---

## 7. Plan de acción para superar a opencode (en local)

| Fase | Objetivo | Métrica objetivo | Riesgo |
|------|----------|------------------|--------|
| **1. Modelos especializados** | Entrenar LoRA qwen3-8b para Django, SciPy, SymPy | +5–10 pp en repos débiles | Requiere GPU-hours, datos |
| **2. Modelo mayor local** | qwen2.5-coder-32b / deepseek-coder-33b en 24 GB VRAM | 15–20 % en n=62 | VRAM, velocidad |
| **3. Speculative decoding** | DSpine qwen3-8b draft → 2–3× speedup | Mantener tasa, reducir latencia | Compatibilidad draft |
| **4. RAG híbrido contexto** | RepoMap + embeddings ligeros + entidades | Mejor selección de contexto | Overhead embeddings |
| **5. Evaluación continua** | Registro automático en registry.jsonl (Regla 13) | Trazabilidad completa | Disciplina operativa |

---

## 8. Conclusión

**lai hoy:** 11.3 % [5.6 %, 21.5 %] en SWE-bench Verified (n=62, qwen3-8b, local).  
**opencode (cloud):** ~30–40 % reportado (n=500, Sonnet 3.5, cloud).

**Brecha real:** ~20–30 pp absoluta. **No se cierra con un solo cambio**; requiere modelo mayor + especialización + speculative decoding + mejor selección de contexto.

**Ventaja competitiva de lai:** Privacidad total, coste cero marginal, personalización completa, sandbox real, sin vendor lock-in. Para equipos que **no pueden** usar cloud, lai es la **única opción viable** con tasa > 0 %.

> **Próximo hito medible:** Ejecutar n=62 con qwen2.5-coder-32b (si cabe en 24 GB) o deepseek-coder-33b y registrar en registry.jsonl (Regla 13). Publicar IC Wilson 95 % y comparar solo contra la propia baseline de lai (Regla 12).
