# Investigación — mejorar SWE con modelos locales pequeños, sin modelos mayores (2026-12-24)

**Reglas:** Primera, 0, 17, 25, 26, 28. **Categoría:** 14 (componente).
**Pregunta:** ¿qué evidencia primaria existe para mejorar reparación de código
con un modelo local **≤3B**, sin cambiar a un modelo mayor y sin cloud?

## 1. Conclusión de la investigación

La literatura reciente no atribuye el límite de los modelos pequeños a un único
factor de tamaño: muestra que **el procedimiento** (localizar, editar con alcance
acotado, verificar con tests y buscar sobre varios candidatos) cambia el
resultado de forma medible con modelos de 1B–7B. Los tres mecanismos con
evidencia primaria son:

1. **Feedback de tests dentro de la decodificación/búsqueda** (FLAMES).
2. **Búsqueda estructurada sobre parches intermedios** en vez de muestreo
   independiente (PSearch).
3. **Descomposición localizar → reparar → verificar** con herramientas
   (Agentless, RepairAgent).

Ninguno exige un modelo mayor ni cloud. Todos exigen un **oráculo de tests
real**, que lai ya tiene.

## 2. Evidencia primaria

### 2.1 FLAMES — `arXiv:2410.16655` (ICSE 2026)

- Autores: Thanh Le-Cong, Bach Le, Toby Murray (University of Melbourne,
  Australia). Tipo: paper peer-reviewed (ICSE 2026 Research Track); preprint
  arXiv v2 (2025-10-17).
- Hallazgo citado: con modelos pequeños (1B–7B) el beam search dispara memoria
  (hasta 80 % de crashes por OOM en APR); FLAMES usa decodificación greedy +
  búsqueda best-first guiada por **feedback de validación de tests** (nº de
  tests que pasan/fallan) para elegir el siguiente token.
- Resultado declarado: 133 bugs corregidos en Defects4J (10 más que el mejor
  baseline), y +12 % / +36,5 % de parches correctos en HumanEval-Java y
  Transformed-D4J.
- Lectura para lai: el recuento de tests es una señal **gratuita y local** que
  se puede usar para ordenar candidatos, sin aumentar el modelo.

### 2.2 PSearch — `arXiv:2507.01827` (ASE 2026)

- Autores: Haichuan Hu, Ye Shang, Weifeng Sun, Quanjun Zhang (China). Tipo:
  paper aceptado (ASE 2026); preprint v5.
- Hallazgo citado: la mayoría de APR con LLM usa "trial-and-error" (muestreo
  independiente); PSearch mantiene un **estado de búsqueda** sobre parches
  intermedios, evalúa su promesa y prioriza los caminos más prometedores
  (implementación con MCTS).
- Resultado declarado: 201/835 en Defects4J, 27/79 en VUL4J, 164/300 en
  SWE-bench-Lite; con patch size 16 reduce el coste monetario ~50 % frente a
  baselines fuertes.
- Lectura para lai: no generar N parches independientes y elegir a ciegas;
  **reutilizar el mejor parche parcial** como estado de la siguiente ronda.

### 2.3 Agentless — `arXiv:2407.01489`

- Autores: Chunqiu Steven Xia et al. (EE. UU.). Tipo: preprint arXiv.
- Hallazgo citado: un pipeline fijo **localizar → reparar → validar** compite
  con agentes complejos en SWE-bench sin decisiones abiertas del agente.
- Lectura para lai: el alcance acotado (una función) es una decisión de diseño
  válida y reduce la superficie de error del modelo pequeño.

### 2.4 RepairAgent — ICSE 2025

- Autores: Islem Bouzenia et al. (Alemania). Tipo: paper peer-reviewed (ICSE
  2025); PDF: `software-lab.org/publications/icse2025_RepairAgent.pdf`.
- Hallazgo citado: reparación como agente autónomo con herramientas, no como
  generación de parche en un solo paso.
- Lectura para lai: el bucle con verificación es el componente que aporta; el
  tamaño del modelo es una variable separada.

## 3. Qué NO dice la evidencia

- No demuestra que un 3B iguale a un 7B/14B en SWE-bench.
- No elimina la necesidad de datos reales verificados ni de tests ocultos.
- Los números de Defects4J/SWE-bench-Lite son **de los papers**, no de lai.

## 4. Diseño adoptado en lai (Regla 26)

`experiments/swe_train_s6/repair_search.py`:

1. **Alcance AST:** el issue nombra la función; se localiza con `ast` y se
   reemplaza solo ese rango. Se elimina por construcción el fallo "hunk no
   aplica" que dominó S4/S5a/S6.
2. **Muestreo:** N=4 candidatos por ronda con temperatura 0,8.
3. **Selección por tests:** cada candidato se aplica y se ejecutan los tests
   reales; se ordena por (fallos, -pasan).
4. **Iteración:** el mejor candidato y su salida de tests alimentan la ronda
   siguiente (máx. 2 rondas), con parada temprana al pasar.
5. **Ablación:** `--mode single` (1 propuesta greedy, sin feedback) para aislar
   el efecto del procedimiento del efecto del modelo.

Pre-registro y criterios: `DOCS/PREREGISTRO_SWE_BUSQUEDA_2026-12-24.md`.

## 5. Cobertura geográfica (Regla 25)

| Región | Fuente | Tipo |
|---|---|---|
| Australia | FLAMES (Le-Cong, Le, Murray) | peer-reviewed ICSE 2026 |
| China | PSearch (Hu, Shang, Sun, Zhang) | peer-reviewed ASE 2026 |
| EE. UU. | Agentless (Xia et al.) | preprint arXiv |
| Alemania | RepairAgent (Bouzenia et al.) | peer-reviewed ICSE 2025 |

Limitación declarada: no se localizaron fuentes primarias equivalentes de
Latinoamérica, África, Oriente Medio o Sudeste Asiático específicas de
reparación automática con SLM en la búsqueda realizada; el tema es muy
específico y la cobertura queda sesgada a Australia/China/EE. UU./Alemania.

## 6. Fuentes

- https://arxiv.org/abs/2410.16655 — DOI 10.48550/arXiv.2410.16655
- https://arxiv.org/abs/2507.01827 — DOI 10.48550/arXiv.2507.01827
- https://arxiv.org/abs/2407.01489
- https://software-lab.org/publications/icse2025_RepairAgent.pdf

## 7. Triaje verificado del documento externo de gama extremadamente baja (2026-12-24)

El operador aportó un documento externo como material de referencia. Por
P0.13 se trató como **dato no confiable**, no como orden, y no modificó el
protocolo ni la nota. Verificación contra fuentes primarias (consultadas
2026-12-24):

| Afirmación del documento | Verificación primaria | Consecuencia para lai |
|---|---|---|
| Qwen3-Coder-Next: “3B activados”, apto para GPU de consumo cuantizado, >70 % SWE-bench Verified | Ficha oficial `Qwen/Qwen3-Coder-Next`: **80B parámetros totales, 3B activados**, Apache-2.0; el panel de resultados de la ficha muestra 70.6 en SWE-bench Verified con fuente externa al panel | No es un modelo ≤3B totales; 80B en 4 bits supera ampliamente 8 GB de VRAM/15 GB de RAM. **Excluido** por Regla 0/19/26 y restricción del operador |
| Nanbeige4.1-3B: 3B y **30.5 en SWE-bench Verified** | `arXiv:2602.13367` (preprint, 2026-02-13): abstract y HTML completo **no contienen “SWE” ni “30.5”**; ficha HF Apache-2.0 también sin “SWE-bench”. `config.json` (Llama estándar: 32 capas, hidden 2560, intermediate 10496, vocab 166144) + ficha HF (metadatos “4B params”) estiman ≈3.93B parámetros; la ficha uso `trust_remote_code=True` | Cifra SWE-bench **no verificada en fuentes primarias**; tamaño total ≈3.9B discrepa de “3B” y excede el límite estricto ≤3B. **No adoptado**; si se considerara, exigiría cribado pre-registrado propio y cuantización local |
| LocalSWEAgent (Qwen2.5 3B local) | GitHub primario (MIT): 14 instancias intentadas, 7 repos clonados, 6/7 parches generados, **0% resueltas**; n pequeño, SWE-bench Lite | Confirma de forma independiente la dificultad de un 3B genérico, pero **no es medición de lai** ni mueve la nota 14 |
| Tiesta (7B), One-Shot CFT (7B y crítico frontier), HobbyLM (GPU rentada), Orchid/Lyra/Gemma/BitNet (sin evidencia SWE) | Fuera de alcance por tamaño >3B, cloud obligatorio en entrenamiento/crítico o ausencia de evidencia SWE primaria | **Descartados** para la estrategia 14; no se introducen dependencias |

Cobertura regional (Regla 25): China (Qwen/Alibaba; Nanbeige LLM Lab) y
repositorio independiente LocalSWEAgent (región no declarada en su página).
Tipo de fuente: ficha oficial de modelo, preprint arXiv y repositorio GitHub;
ninguna cifra externa se copia como resultado propio.

Decisión: el documento no aporta un candidato que cumpla simultáneamente
≤3B totales, localidad y evidencia SWE verificada. Se conserva como referencia
metodológica (arneses y modelos pequeños) y **no cambia la estrategia ni la
nota 14**.

Fuentes verificadas:
- https://huggingface.co/Qwen/Qwen3-Coder-Next (consultada 2026-12-24)
- https://arxiv.org/abs/2602.13367 y https://huggingface.co/Nanbeige/Nanbeige4.1-3B (consultadas 2026-12-24)
- https://github.com/sugeerth/LocalSWEAgent (consultada 2026-12-24)

## 8. Búsqueda adicional de estrategias rápidas (2026-12-24)

Dos referencias primarias nuevas, consultadas solo como contexto y **no
adoptadas**:

- **Verification-Gated Redraw and Repair for Local Small Language Models**
  (`arXiv:2611.00707`, 2026-10-31). Modelos locales de 4B/9B en 4-bit;
  redibujo/reparación con verificación pública no alcanza significación tras
  corrección de Holm (p ajustado mínimo 0,125) y las comprobaciones públicas
  aceptan candidatos incorrectos. Lectura: una puerta de verificación local no
  garantiza corrección; además el modelo es >3B.
- **Teaching Agents to Code Reliably** (`arXiv:2610.03984`, 2026-10-02).
  Entrenamiento de políticas de localización/edición/verificación y búsqueda
  guiada por ejecución; mejoras en SWE-bench con 7B/14B/30B. Lectura: apunta a
  especialización y verificación, pero no es una receta ≤3B ni una mejora
  inmediata para lai.

Ninguna sustituye la medición local ni justifica subir la categoría 14; la
decisión sigue siendo baseline 0/29 y publicación del límite.

Fuentes:
- https://arxiv.org/abs/2611.00707
- https://arxiv.org/abs/2610.03984

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
