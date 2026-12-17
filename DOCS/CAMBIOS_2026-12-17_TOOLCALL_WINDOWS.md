# CAMBIOS_2026-12-17_TOOLCALL_WINDOWS

**Fecha:** 2026-12-17
**Reglas:** 6, 10, 15, 16, 17, 18, 24, 25
**Estado:** implementado y verificado con tests; corrida A/B de memoria n=30 en medición independiente.

---

## Antes

- Modelos pequeños (`qwen2.5-coder:0.5b/1.5b` vía Ollama) omitían el argumento
  requerido `path` en llamadas de archivo (`replace_lines`, `edit`,
  `write_file`) y a veces usaban `new_string` en vez de `new_content`; el
  bucle de `auto` repetía la misma llamada fallida.
- En Windows, `LAI_TEST_CMD` con rutas citadas
  (`"C:\Python314\python.exe" "C:\...\check.py"`) fallaba con
  «El nombre de archivo, el nombre de directorio o la sintaxis de la etiqueta
  del volumen no son correctos» aunque `raw_arg` evitara el escape `\"`.
- El A/B real de memoria (`DOCS/PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md`)
  quedó bloqueado por estos dos problemas, no por el mecanismo de memoria.

## Después

1. **Guía explícita de argumentos en el prompt nativo** (`commands.rs`):
   regla corta con los nombres exactos de `write_file`, `edit`,
   `replace_lines`, `read_file` y advertencia de no omitir `path`; para
   archivos diminutos o sin números de línea leídos, usar `write_file` con el
   contenido completo en vez de `replace_lines`.
2. **Descripciones de herramientas** (`tools.rs`): `write_file` y
   `replace_lines` declaran `Args: path, ...`; `replace_lines` aclara que el
   campo es `new_content` (no `new_string`).
3. **Reparación determinista y segura de `path`** (`commands.rs`):
   - Solo para herramientas de archivo; si `path` falta o está vacío.
   - Usa una ruta mencionada en la tarea y existente/permitida, o el único
     archivo regular no oculto del workspace; si hay ambigüedad o rutas
     absolutas/`..`, no rellena.
   - Registra `↻ argumento 'path' ausente reparado: <ruta>`; no sobrescribe
     una ruta presente.
   - Alias `new_string → new_content` para `replace_lines`.
4. **Comillas de Windows corregidas** (`tools.rs::shell_command`):
   `cmd /S /C "<línea>"` con comillas envolventes y `raw_arg`; verificado con
   Python/subprocess y con `run_test_command` para ejecutable+script citados.
   Documentación oficial: Microsoft Learn, `cmd` (`/s` activa reglas de
   comillas que preservan comillas internas).
5. **Tests**:
   - `repair_missing_path_uses_unique_workspace_file`
   - `repair_missing_path_prefers_task_file_and_refuses_ambiguity`
   - `normalize_replace_lines_accepts_new_string_alias`
   - `scoped_test_command_handles_quoted_python_and_script_paths`
   - `cargo test --lib normalization_tests`: 38 passed.
   - `cargo test --lib project_verification_tests`: 8 passed.
6. **Piloto y corrida real de memoria**: con `qwen2.5-coder:0.5b`, fixture
   `answer.txt`, `LAI_TEMPERATURE=0`, `--max-iterations 2`, el piloto n=1
   mostró ON aceptado/OFF no; la corrida oficial pareada n=30 confirmó
   **ON 30/30 vs OFF 0/30**, McNemar p=1,86e-9 y mecanismo 30/30 vs 0/30.
   Detalle y límites: `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` y
   `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md`.

## Fuentes y referencias

- Microsoft Learn, `cmd` syntax (`/c`, `/s`, reglas de comillas), verificado
  2026-12-17: <https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cmd>.
- SWE-agent ACI / edición asistida por agente: arXiv:2405.15793 (citado en el
  prompt del agente).
- Modelos locales pequeños y contexto global: Qwen2.5 Technical Report
  arXiv:2412.15115; Multi-SWE-bench arXiv:2504.02605; catálogo global
  `DOCS/FUENTES_GLOBALES_2026-12-17.md` (Regla 25). Las cifras externas no son
  resultados de lai.

## Verificación de cierre

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test --quiet`, `pytest`, `ruff`, `check_metarules.py`,
`check_docs_index.py`, `check_docs_stats.py`, `check_tests.py`,
`check_autonomy_scores.py`: se ejecutan en la entrega final de la ronda.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
