# Cambio 2026-12-23 — Revisión humana y reanudación del servicio de entrenamiento

**Reglas:** 10, 18, 21, 22, 23, 30. **Requisitos:** REQ-013, REQ-062.

## 1. Antes

- El servicio (Regla 30) estaba en `mode=collect_only` tras **12 ciclos sin
  aceptar** (2 aceptados / 16 rechazados), como diseñado.
- El ciclo 22 fue un **casi-acierto**: candidato id 17/32 vs base re-medida
  14/32 y family 12/32 vs 10/32, sin regresión, pero McNemar p=0,45 y sin
  evidencia en 2 bancos → rechazado por la política v3.
- La GPU quedó libre; el servicio solo recolectaba datos.

## 2. Revisión humana (decisión)

- El casi-acierto **no** justifica bajar la aceptación v3 ni promover el
  candidato: no hay significación ni dos bancos.
- Se decide **reanudar un ciclo de entrenamiento** con la política intacta,
  dejando el contador de estancamiento a 0 solo para esta revisión y con
  backup del estado. La preflight de capacidad sigue activa (omite hipótesis
  <50 % del mejor).
- Se documenta que la reanudación no es una mejora de capacidad; es una
  decisión operativa tras revisión.

## 3. Después

- Backup: `experiments/especializacion/service/state.json.bak-2026-12-23`.
- Estado: `mode=train`, `stagnant_cycles=0`, `phase=stopped` antes de arrancar.
- Servicio reiniciado; **ciclo 24** con `higher_lr_w2` (pre-registro
  `0f7cf288fd82`), GPU libre y recolección en curso.
- Se liberó un `llama-server` de Ollama que retenía 5,5 GB (profesor 7B) para
  que el ciclo pudiera usar la GPU; el servicio ya descarga el profesor antes
  de esperar.
- La aceptación v3 y el guardián congelado **no se tocaron**.

## 4. Evidencia

```text
mode=train stagnant=0 phase=stopped
servicio iniciado pid=4019579
recursos disponibles: gpu_libre=7826 MB
ciclo 24: hipótesis higher_lr_w2 (pre-registro 0f7cf288fd82)
```

## 5. Roadmap actualizado

- Tema 26: servicio activo/reanudado; 2 aceptados/16 rechazados; best ciclo 9;
  casi-acierto ciclo 22; preflight de capacidad activo.
- Tema 5: sin cambio de nota; sigue pendiente auditoría de olvido a escala.
- REQ-062: banco de 15 desafíos; piloto 1.5B 3/6 base vs 3/6 adaptador (empata);
  conocimiento LAI 1/8 vs 0/8 (negativo); confirmatorio pendiente n≥30.
- Próximos pasos: campaña confirmatoria de desafíos IA + RAG para conocimiento
  LAI; replicar el casi-acierto del ciclo 22 en un banco distinto antes de
  promover.

## 6. Riesgos y límites

- Resetear `stagnant_cycles` es una decisión humana registrada; si el próximo
  ciclo vuelve a rechazarse, el servicio regresará a `collect_only` (condición
  ≥12) y no se promoverá nada.
- El casi-acierto sigue sin ser evidencia suficiente; no se declara mejora.
- El backup permite revertir el estado; no hay migraciones ni cambios de API.

## 7. Coste de reversión

Bajo: restaurar `state.json` desde el backup y detener el servicio. La
aceptación y los guardianes no cambiaron.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: operador (decisión de reanudar) — 2026-12-23
