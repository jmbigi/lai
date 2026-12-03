# Conocimiento versionado de lai

Este directorio guarda el conocimiento estable del proyecto que no encaja en un
requisito, una lección o un ADR. Es la base para que un agente nuevo entienda el
contexto sin releer todo el repositorio (better-project, P0.15/P0.17).

## Contenido

| Archivo | Propósito |
|---|---|
| `arquitectura.md` | Componentes, flujo de datos, puertos y límites. |
| `reglas.md` | Resumen operativo de las reglas propias y de los metaproyectos. |

## Convenciones

- Escribe en español, con rutas y comandos verificados.
- No dupliques `DOCUMENTACION_REGLAS.md`; enlaza y resume.
- Si un dato cambia, actualiza este directorio y el documento de cambios
  (Regla 10).
- No incluyas secretos, datos personales ni cifras no medidas.
