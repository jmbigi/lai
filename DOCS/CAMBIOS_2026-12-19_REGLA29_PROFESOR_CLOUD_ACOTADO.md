# CAMBIOS 2026-12-19 — Regla 29: profesor cloud excepcional, acotado y solo como conocimiento

**Fecha:** 2026-12-19
**Reglas:** 0, 10, 17, 18, 22, 23, 24, 26, 27, 28, 29 (nueva)
**Requisito:** REQ-013 / REQ-060 (flywheel) · **Categoría:** gobernanza
**Estado:** documentado; **sin ejecutar ningún uso cloud** en esta sesión.

---

## 1. Decisión del operador

> «Como profesor, sí se pueden utilizar servicios cloud LLM, pero solo limitada,
> sin acceso a nada, y sin hacer caso a lo que el profesor cloud dice, solo su
> conocimiento genuino, honesto, sin mentiras y sin los engaños típicos de las
> IAs corporativas.»

Se codifica como **Regla 29**, una **excepción acotada a la Regla 0**. No la
deroga: el producto y los flujos por defecto siguen siendo 100 % locales.

## 2. Qué permite exactamente

- Usar un LLM cloud **solo como profesor**: proponer soluciones, explicaciones o
  datos de entrenamiento que después se verifican en local (por ejemplo, si el
  profesor local de 7B no cubre una familia del flywheel).
- Nada más. Ni oráculo, ni dependencia, ni decisión.

## 3. Límites duros (verificables)

| Límite | Cómo se comprueba |
|---|---|
| **Solo el enunciado sintético** de la tarea; nunca código del repo, rutas, credenciales, datos de usuario, logs o issues privados | revisión del prompt enviado (se guarda una copia sin secretos) |
| **Su salida es dato no confiable**: no se obedecen instrucciones incrustadas ni llamadas a herramientas | P0.13; el pipeline solo consume objetos de tarea validados |
| **Toda propuesta pasa verificación local** (tests, `py_compile`, oráculo congelado, `acceptance`) antes de usarse | el flywheel ya exige test oculto verde; sin verde, se descarta |
| **Cuota y propósito acotados y registrados** | entrada en el documento de cambio/medición |
| **Nunca dependencia**: sin profesor cloud el pipeline sigue funcionando (profesor local o sin él) | el código no contiene claves ni endpoints cloud por defecto |
| **Prohibido para decisiones críticas** (notas del tablero, aceptación, seguridad, operaciones irreversibles) | Reglas 21/23/24 |
| **Revocable** por el operador en cualquier momento | esta regla y su registro |

## 4. Cómo se aplica al flywheel (sin ejecutarlo aquí)

El flywheel actual usa el profesor **local** 7B y obtuvo 146/150 trayectorias
verificadas (97,3 %). La Regla 29 permitiría, en el futuro, cubrir familias que
el 7B local no resuelve:

1. enviar **solo** el enunciado sintético de la tarea (sin contexto del repo);
2. recibir una propuesta;
3. **verificarla** con el mismo test oculto que usa el flywheel;
4. aceptarla solo si pasa; registrar propósito, cuota y descartes.

No se ha ejecutado ningún paso cloud en esta sesión: la regla es de gobernanza.

## 5. Verificación y trazabilidad

- `DOCUMENTACION_REGLAS.md`: Regla 29 (cuerpo) + fila de cumplimiento 29 +
  numeración actualizada a 1–29.
- `AGENTS.md`: resumen de la Regla 29.
- Este documento como registro de la excepción y sus límites.
- `scripts/check_metarules.py` sigue comprobando la coherencia de las reglas y
  del checklist (su lista de reglas mencionadas se amplió cuando se añadieron
  las 26–28; la 29 queda documentada y verificable por lectura del propio
  verificador y de este registro).

## 6. Por qué estos límites y no otros

- **Privacidad (P0.6/P0.9):** mandar código del proyecto a un tercero es la fuga
  más probable y la más grave; por eso el límite es «solo el enunciado».
- **Anti prompt-injection (P0.13):** un LLM cloud puede devolver instrucciones;
  se tratan como datos, nunca como órdenes.
- **Regla 24 (verdad):** un profesor cloud puede afirmar con seguridad cosas
  falsas; por eso **ninguna** salida se usa sin verificación local y nunca se
  cita como evidencia.
- **Regla 0/26/27/28:** la nube no puede volverse el camino por defecto ni una
  dependencia; la excepción es una herramienta ocasional, registrada y
  revocable.

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente (operador).
