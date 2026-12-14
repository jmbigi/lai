//! Contrato ejecutable derivado de la **especificación** (no del modelo).
//!
//! El problema que resuelve: `lai code` aceptaba cualquier salida que
//! *compilara* (`ast.parse`). Eso hace que la calidad dependa del modelo, porque
//! el único juez era el propio modelo. Aquí el juez es la especificación: el
//! operador declara casos de aceptación y el código generado se ejecuta contra
//! ellos.
//!
//! Garantía que ofrece (y única que se puede ofrecer):
//!
//! - **Solidez:** si el contrato pasa, el código cumple los casos declarados.
//!   Un modelo débil no puede «aprobar» con código incorrecto.
//! - **No completitud:** un modelo débil puede *fallar* casos que un modelo
//!   fuerte resolvería. La metodología no convierte un mal modelo en uno bueno;
//!   garantiza que un aprobado significa algo.
//!
//! Formato del contrato (una línea por caso, dentro de la descripción de la
//! tarea):
//!
//! ```text
//! CONTRACT:
//! merge_intervals([[1,3],[2,6]]) == [[1,6]]
//! merge_intervals([]) == []
//! ```
//!
//! La parte izquierda se evalúa en el espacio de nombres del módulo generado y
//! se compara con la derecha. Ambos lados los escribe el operador en la
//! especificación, no el modelo.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Un caso de aceptación: expresión a evaluar y resultado esperado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// Expresión Python, p. ej. `merge_intervals([[1,3],[2,6]])`.
    pub call: String,
    /// Expresión esperada, p. ej. `[[1,6]]`.
    pub expected: String,
}

/// Contrato completo de una tarea.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contract {
    pub cases: Vec<Case>,
}

impl Contract {
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    /// Extrae los casos de una descripción. Acepta el bloque `CONTRACT:` y
    /// también líneas sueltas `f(...) == valor` cuando el operador no usa el
    /// marcador (para no exigir una sintaxis rígida).
    pub fn from_description(description: &str) -> Self {
        let mut cases = Vec::new();
        let mut in_block = false;

        for raw in description.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if line.eq_ignore_ascii_case("CONTRACT:") || line.eq_ignore_ascii_case("CONTRATO:") {
                in_block = true;
                continue;
            }
            // B1: caso de comando, independiente del lenguaje:
            //   !cargo test --quiet == 0
            if let Some(rest) = line.strip_prefix('!') {
                if let Some((cmd, code)) = rest.rsplit_once("==") {
                    let cmd = cmd.trim();
                    let code = code.trim();
                    if !cmd.is_empty() && code.parse::<i32>().is_ok() {
                        cases.push(Case {
                            call: format!("!{cmd}"),
                            expected: code.to_string(),
                        });
                        continue;
                    }
                }
            }
            // Un caso es válido si tiene ` == ` fuera de paréntesis/corchetes,
            // o si declara una excepción esperada: `f(x) raises ValueError`.
            if let Some((call, expected)) = split_top_level_eq(line) {
                if in_block || looks_like_call(&call) {
                    cases.push(Case {
                        call: call.trim().to_string(),
                        expected: expected.trim().to_string(),
                    });
                }
            } else if let Some((call, exc)) = split_raises(line) {
                if in_block || looks_like_call(&call) {
                    cases.push(Case {
                        call: call.trim().to_string(),
                        expected: format!("raises {exc}"),
                    });
                }
            } else if let Some((call, prop)) = split_property(line) {
                // B2: propiedades, no solo igualdad de resultados.
                if in_block || looks_like_call(&call) {
                    cases.push(Case {
                        call: call.trim().to_string(),
                        expected: format!("property {prop}"),
                    });
                }
            }
        }
        Self { cases }
    }

    /// Texto para incluir en el prompt: los criterios de aceptación explícitos.
    pub fn as_prompt_section(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let mut out = String::from(
            "\nThe code MUST satisfy these acceptance cases exactly \
             (inputs are evaluated and compared for equality):\n",
        );
        for case in &self.cases {
            out.push_str(&format!("  {}\n", render_case(case)));
        }
        out.push_str("Do not hardcode the examples; implement the general behaviour.\n");
        out
    }

    /// Genera el arnés Python que ejecuta el contrato contra `module`.
    ///
    /// El arnés no contiene lógica de negocio: solo carga el módulo, evalúa cada
    /// caso y reporta. Por eso su resultado no depende del modelo.
    pub fn harness(&self, module_stem: &str) -> String {
        let mut cases_src = String::new();
        for case in &self.cases {
            cases_src.push_str(&format!(
                "    ({}, {}),\n",
                py_string_literal(&case.call),
                py_string_literal(&case.expected)
            ));
        }
        format!(
            r#"import copy
import importlib.util
import signal
import sys
import time

CASES = [
{cases_src}]

class _CaseTimeout(Exception):
    """El caso excedió su límite de tiempo (propiedad `termination`)."""

_deadline = None

def _on_alarm(signum, frame):
    raise _CaseTimeout()

def _trace(frame, event, arg):
    if _deadline is not None and time.monotonic() > _deadline:
        raise _CaseTimeout()
    return _trace

def _alarm(seconds):
    global _deadline
    if not seconds:
        _deadline = None
        if hasattr(signal, "SIGALRM"):
            signal.alarm(0)
        else:
            sys.settrace(None)
        return
    if hasattr(signal, "SIGALRM"):
        signal.alarm(seconds)
        return
    # Windows no tiene SIGALRM: el trace hook comprueba el plazo por línea.
    _deadline = time.monotonic() + seconds
    sys.settrace(_trace)

if hasattr(signal, "SIGALRM"):
    signal.signal(signal.SIGALRM, _on_alarm)

def _nest_call(call_src):
    """Convierte `f(args)` en `f(f(args))` para comprobar idempotencia."""
    open_idx = call_src.find("(")
    close_idx = call_src.rfind(")")
    if open_idx < 0 or close_idx < open_idx:
        return call_src
    return call_src[:open_idx + 1] + call_src + call_src[close_idx:]

def _load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod

def main():
    try:
        mod = _load({module_lit}, "candidate")
    except Exception as exc:
        print(f"LOAD_ERROR {{type(exc).__name__}}: {{exc}}")
        return 2

    namespace = {{name: getattr(mod, name) for name in dir(mod) if not name.startswith("_")}}
    failures = []
    for call_src, expected_src in CASES:
        if expected_src.startswith("property "):
            prop = expected_src[len("property "):].strip()
            try:
                if prop == "idempotent":
                    # f(f(x)) == f(x): se anida la llamada sobre sí misma.
                    nested = _nest_call(call_src)
                    first = eval(nested, {{}}, dict(namespace))
                    second = eval(call_src, {{}}, dict(namespace))
                elif prop == "deterministic":
                    first = eval(call_src, {{}}, dict(namespace))
                    second = eval(call_src, {{}}, dict(namespace))
                elif prop == "termination":
                    # Debe terminar en un tiempo acotado (5 s por caso).
                    _alarm(5)
                    try:
                        first = eval(call_src, {{}}, dict(namespace))
                    finally:
                        _alarm(0)
                    second = first
                elif prop == "side_effects":
                    # No debe mutar el estado mutable del módulo.
                    def _mutable_state():
                        return {{
                            k: copy.deepcopy(v)
                            for k, v in namespace.items()
                            if isinstance(v, (list, dict, set))
                        }}
                    state_before = _mutable_state()
                    first = eval(call_src, {{}}, dict(namespace))
                    if _mutable_state() != state_before:
                        failures.append((call_src, "mutó estado del módulo", expected_src))
                        continue
                    second = first
                elif prop == "complexity":
                    # Cota superior de operaciones: no debe colgarse en entradas
                    # que crecen (se mide tiempo, que es lo observable aquí).
                    _alarm(2)
                    try:
                        first = eval(call_src, {{}}, dict(namespace))
                    finally:
                        _alarm(0)
                    second = first
                else:
                    # Propiedad declarada en PROPERTIES pero sin verificador:
                    # se reporta, no se aprueba en silencio.
                    failures.append(
                        (call_src, f"UNSUPPORTED_PROPERTY {{prop}}", expected_src)
                    )
                    continue
            except _CaseTimeout:
                failures.append((call_src, "TIMEOUT", expected_src))
                continue
            except Exception as exc:
                failures.append((call_src, f"EXC {{type(exc).__name__}}: {{exc}}", expected_src))
                continue
            if first != second:
                failures.append((call_src, f"{{first!r}} vs {{second!r}}", expected_src))
            continue
        wants_raise = expected_src.startswith("raises ")
        if wants_raise:
            exc_name = expected_src[len("raises "):].strip()
            try:
                eval(call_src, {{}}, dict(namespace))
            except Exception as exc:
                if type(exc).__name__ != exc_name:
                    failures.append(
                        (call_src, f"raised {{type(exc).__name__}}", expected_src)
                    )
            else:
                failures.append((call_src, "no exception", expected_src))
            continue
        try:
            got = eval(call_src, {{}}, dict(namespace))
            want = eval(expected_src, {{}}, dict(namespace))
        except Exception as exc:
            failures.append((call_src, f"EXC {{type(exc).__name__}}: {{exc}}", expected_src))
            continue
        if got != want:
            failures.append((call_src, repr(got), expected_src))

    if failures:
        print(f"CONTRACT_FAILED {{len(failures)}}/{{len(CASES)}}")
        for call_src, got, want in failures:
            print(f"  case:     {{call_src}}")
            print(f"  expected: {{want}}")
            print(f"  got:      {{got}}")
        return 1

    print(f"CONTRACT_PASSED {{len(CASES)}}/{{len(CASES)}}")
    return 0

if __name__ == "__main__":
    sys.exit(main())
"#,
            cases_src = cases_src,
            module_lit = py_string_literal(&format!("{module_stem}.py")),
        )
    }
}

/// Resultado de ejecutar el contrato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractRun {
    pub passed: bool,
    pub total: usize,
    pub passed_cases: usize,
    /// Salida completa, para realimentar al modelo en la reparación.
    pub output: String,
}

impl ContractRun {
    /// Resumen breve para logs.
    pub fn summary(&self) -> String {
        format!("{}/{} casos", self.passed_cases, self.total)
    }
}

fn py_string_literal(s: &str) -> String {
    // Comillas simples y escape de lo mínimo; los casos no suelen tener `'`,
    // pero si lo tienen se escapa en lugar de romper el arnés.
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Divide en el primer ` == ` que no está dentro de paréntesis/corchetes/llaves.
fn split_top_level_eq(line: &str) -> Option<(String, String)> {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut in_str: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if let Some(q) = in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match c {
            b'\'' | b'"' => in_str = Some(c),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0 && i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                // Evita `==` dentro de `!=`, `<=`, `>=`.
                let prev = if i > 0 { bytes[i - 1] } else { b' ' };
                if prev == b'!' || prev == b'<' || prev == b'>' || prev == b'=' {
                    i += 2;
                    continue;
                }
                let left = &line[..i];
                let right = &line[i + 2..];
                if left.trim().is_empty() || right.trim().is_empty() {
                    return None;
                }
                return Some((left.to_string(), right.to_string()));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Propiedades soportadas por el contrato (B2).
pub const PROPERTIES: &[&str] = &[
    "idempotent",
    "deterministic",
    "termination",
    "complexity",
    "side_effects",
];

/// Divide `f(x) idempotent` en (`f(x)`, `idempotent`).
fn split_property(line: &str) -> Option<(String, String)> {
    let lower = line.to_ascii_lowercase();
    for prop in PROPERTIES {
        let needle = format!(" {prop}");
        if lower.ends_with(&needle) {
            let call = line[..line.len() - needle.len()].trim();
            if !call.is_empty() {
                return Some((call.to_string(), (*prop).to_string()));
            }
        }
    }
    None
}

/// Divide `f(x) raises ValueError` en (`f(x)`, `ValueError`).
fn split_raises(line: &str) -> Option<(String, String)> {
    let lower = line.to_ascii_lowercase();
    let idx = lower.find(" raises ")?;
    let call = line[..idx].trim();
    let exc = line[idx + " raises ".len()..].trim();
    if call.is_empty() || exc.is_empty() {
        return None;
    }
    Some((call.to_string(), exc.to_string()))
}

/// Heurística mínima para aceptar líneas de caso sin el marcador `CONTRACT:`.
fn looks_like_call(call: &str) -> bool {
    let t = call.trim();
    t.contains('(') && t.ends_with(')') && !t.starts_with("assert ")
}

/// Intérprete Python del proyecto, si existe (B3).
///
/// Un contrato que se ejecuta con el `python3` del sistema puede fallar por
/// dependencias que el proyecto sí tiene en su venv, y eso se confundiría con un
/// fallo del código. Se prefiere, en este orden:
///
/// 1. `LAI_PYTHON` (decisión explícita del operador).
/// 2. `<workspace>/.venv/bin/python`, `<workspace>/venv/bin/python`.
/// 3. `python3` del PATH.
pub fn python_interpreter_for(workspace: &Path) -> String {
    if let Ok(explicit) = std::env::var("LAI_PYTHON") {
        let explicit = explicit.trim();
        if !explicit.is_empty() {
            return explicit.to_string();
        }
    }
    for candidate in [
        ".venv/bin/python",
        "venv/bin/python",
        ".venv/Scripts/python.exe",
        "venv/Scripts/python.exe",
    ] {
        let path = workspace.join(candidate);
        if path.is_file() {
            return path.to_string_lossy().to_string();
        }
    }
    if cfg!(windows) {
        "python".to_string()
    } else {
        "python3".to_string()
    }
}

impl Contract {
    /// ¿El contrato incluye casos de comando (`!cmd == código`)?
    pub fn has_commands(&self) -> bool {
        self.cases.iter().any(|c| c.call.starts_with('!'))
    }
}

/// Ejecuta un caso de comando con el shell nativo de la plataforma.
fn command_shell(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(command);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

/// Ejecuta los casos de comando de un contrato en `workspace` (B1).
///
/// Permite verificar cualquier lenguaje sin escribir un arnés: la condición es
/// el código de salida del comando. Un timeout cuenta como fallo explícito con
/// su motivo, no como aprobado.
pub fn run_command_contract(
    contract: &Contract,
    workspace: &Path,
    timeout: std::time::Duration,
) -> Result<ContractRun> {
    let cases: Vec<&Case> = contract
        .cases
        .iter()
        .filter(|c| c.call.starts_with('!'))
        .collect();
    if cases.is_empty() {
        anyhow::bail!("el contrato no tiene casos de comando");
    }

    let mut output = String::new();
    let mut passed_cases = 0usize;
    for case in &cases {
        let cmd = case.call.trim_start_matches('!');
        let expected: i32 = case
            .expected
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("código esperado inválido: {}", case.expected))?;
        let mut command = command_shell(cmd);
        command.current_dir(workspace);
        match crate::tools::run_with_timeout(command, timeout) {
            Ok(out) => {
                let code = out.status.code().unwrap_or(-1);
                if code == expected {
                    passed_cases += 1;
                } else {
                    output.push_str(&format!(
                        "  case:     !{cmd}
  expected: {expected}
  got:      {code}
"
                    ));
                    output.push_str(&format!(
                        "  stderr:   {}
",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ));
                }
            }
            Err(e) => {
                output.push_str(&format!(
                    "  case:     !{cmd}
  error:    {e}
"
                ));
            }
        }
    }

    let total = cases.len();
    Ok(ContractRun {
        passed: passed_cases == total,
        total,
        passed_cases,
        output: if passed_cases == total {
            format!("CONTRACT_PASSED {total}/{total}\n")
        } else {
            format!("CONTRACT_FAILED {}/{total}\n{output}", total - passed_cases)
        },
    })
}

/// Directorio de trabajo para ejecutar el arnés junto al módulo.
///
/// `Path::parent()` de un nombre relativo ("x.py") es `Some("")`, y
/// `current_dir("")` falla con ENOENT. Se normaliza a ".".
fn contract_workdir(module_path: &Path) -> PathBuf {
    match module_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Escribe el arnés junto al módulo y lo ejecuta con el intérprete indicado.
pub fn run_contract(
    contract: &Contract,
    module_path: &Path,
    python: &str,
    timeout: std::time::Duration,
) -> Result<ContractRun> {
    if contract.is_empty() {
        anyhow::bail!("el contrato no tiene casos");
    }
    if contract.has_commands() {
        let dir = contract_workdir(module_path);
        return run_command_contract(contract, &dir, timeout);
    }
    let stem = module_path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("el módulo no tiene nombre de archivo válido")?;
    let dir = contract_workdir(module_path);
    let harness_path = dir.join(format!(".lai_contract_{stem}.py"));
    std::fs::write(&harness_path, contract.harness(stem))
        .with_context(|| format!("escribiendo el arnés en {}", harness_path.display()))?;

    let mut cmd = std::process::Command::new(python);
    cmd.arg(&harness_path).current_dir(&dir);
    let output = crate::tools::run_with_timeout(cmd, timeout)
        .map_err(|e| anyhow::anyhow!("no se pudo ejecutar el contrato: {e}"))?;
    let _ = std::fs::remove_file(&harness_path);

    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    // El arnés imprime un marcador estable; no se infiere del código de salida
    // solo, porque un fallo del intérprete también da != 0.
    let (passed, passed_cases, total) = if let Some(rest) = text
        .lines()
        .find_map(|l| l.strip_prefix("CONTRACT_PASSED "))
    {
        let (p, t) = parse_ratio(rest);
        (true, p, t)
    } else if let Some(rest) = text
        .lines()
        .find_map(|l| l.strip_prefix("CONTRACT_FAILED "))
    {
        // El marcador imprime fallos/total; los aprobados son la diferencia.
        let (failures, t) = parse_ratio(rest);
        (false, t.saturating_sub(failures), t)
    } else {
        (false, 0, contract.cases.len())
    };

    Ok(ContractRun {
        passed,
        total: if total == 0 {
            contract.cases.len()
        } else {
            total
        },
        passed_cases,
        output: text,
    })
}

fn parse_ratio(s: &str) -> (usize, usize) {
    let s = s.trim();
    match s.split_once('/') {
        Some((a, b)) => (a.trim().parse().unwrap_or(0), b.trim().parse().unwrap_or(0)),
        None => (0, 0),
    }
}

/// Ruta del arnés para una inspección manual (tests y depuración).
pub fn harness_path_for(module_path: &Path) -> PathBuf {
    let stem = module_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    module_path
        .parent()
        .unwrap_or(Path::new("."))
        .join(format!(".lai_contract_{stem}.py"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_cases_from_a_contract_block() {
        let desc = "Merge intervals.\n\nCONTRACT:\nmerge_intervals([[1,3],[2,6]]) == [[1,6]]\nmerge_intervals([]) == []\n";
        let c = Contract::from_description(desc);
        assert_eq!(c.cases.len(), 2);
        assert_eq!(c.cases[0].call, "merge_intervals([[1,3],[2,6]])");
        assert_eq!(c.cases[0].expected, "[[1,6]]");
    }

    #[test]
    fn ignores_prose_without_calls() {
        let desc = "Implement a parser. It should be fast == good.";
        let c = Contract::from_description(desc);
        assert!(c.is_empty());
    }

    #[test]
    fn does_not_split_on_comparison_operators() {
        let desc = "CONTRACT:\nf(1) == 1\n";
        let c = Contract::from_description(desc);
        assert_eq!(c.cases.len(), 1);
        // `!=` no debe tratarse como separador.
        assert!(split_top_level_eq("a != b").is_none());
        assert!(split_top_level_eq("a <= b").is_none());
    }

    #[test]
    fn does_not_split_inside_nested_structures() {
        // El `==` está dentro de una lista; no debe cortar ahí.
        assert!(split_top_level_eq("f([a == b])").is_none());
    }

    #[test]
    fn prompt_section_lists_every_case() {
        let c = Contract {
            cases: vec![Case {
                call: "f(2)".into(),
                expected: "4".into(),
            }],
        };
        let s = c.as_prompt_section();
        assert!(s.contains("f(2)"));
        assert!(s.contains("4"));
        assert!(s.contains("Do not hardcode"));
    }

    #[test]
    fn harness_passes_for_a_correct_implementation() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def f(x):\n    return x * 2\n").unwrap();
        let contract = Contract {
            cases: vec![
                Case {
                    call: "f(2)".into(),
                    expected: "4".into(),
                },
                Case {
                    call: "f(0)".into(),
                    expected: "0".into(),
                },
            ],
        };
        let run = run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(run.passed, "{}", run.output);
        assert_eq!(run.passed_cases, 2);
        assert_eq!(run.total, 2);
    }

    #[test]
    fn harness_fails_for_a_wrong_implementation() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def f(x):\n    return x + 1\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f(2)".into(),
                expected: "4".into(),
            }],
        };
        let run = run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(!run.passed);
        assert_eq!(run.passed_cases, 0);
        assert!(run.output.contains("expected: 4"));
        assert!(run.output.contains("got:      3"));
    }

    #[test]
    fn harness_reports_exceptions_as_failures() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def f(x):\n    raise ValueError('boom')\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f(1)".into(),
                expected: "1".into(),
            }],
        };
        let run = run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(!run.passed);
        assert!(run.output.contains("EXC ValueError"), "{}", run.output);
    }

    #[test]
    fn missing_symbol_is_a_failure_not_a_crash() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def other():\n    return 1\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f(1)".into(),
                expected: "1".into(),
            }],
        };
        let run = run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(!run.passed);
        assert!(run.output.contains("EXC NameError"), "{}", run.output);
    }

    #[test]
    fn a_syntax_error_in_the_module_is_reported_as_load_error() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def f(:\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f(1)".into(),
                expected: "1".into(),
            }],
        };
        let run = run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(!run.passed);
        assert!(run.output.contains("LOAD_ERROR"), "{}", run.output);
    }

    #[test]
    fn bare_relative_module_resolves_to_current_dir() {
        // Regresión: `Path::parent()` de "x.py" es Some("") y `current_dir("")`
        // fallaba con ENOENT. Debe normalizarse a ".".
        assert_eq!(contract_workdir(Path::new("rel.py")), PathBuf::from("."));
        assert_eq!(
            contract_workdir(Path::new("sub/rel.py")),
            PathBuf::from("sub")
        );
    }

    #[test]
    fn absolute_module_path_runs_the_contract() {
        // E2E sin mutar el cwd del proceso: el arnés se escribe junto al módulo
        // (ruta absoluta), así que no interfiere con otros tests en paralelo.
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("rel.py"), "def f():\n    return 7\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f()".into(),
                expected: "7".into(),
            }],
        };
        let run = run_contract(
            &contract,
            &dir.path().join("rel.py"),
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(run.passed, "{}", run.output);
    }

    fn run_property_case(source: &str, case: &str) -> ContractRun {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, source).unwrap();
        let contract = Contract::from_description(&format!("CONTRACT:\n{case}\n"));
        run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap()
    }

    /// Regresión: `side_effects` estaba en `PROPERTIES` pero el arnés lo
    /// evaluaba como `deterministic` (rama `else`). Una función que muta su
    /// estado se aprobaba en silencio.
    #[test]
    fn side_effects_property_detects_state_mutation() {
        let src = "counter = []\ndef f(x):\n    counter.append(x)\n    return x\n";
        let run = run_property_case(src, "f(1) side_effects");
        assert!(
            !run.passed,
            "mutar estado debe fallar side_effects: {}",
            run.output
        );
        assert!(run.output.contains("CONTRACT_FAILED"), "{}", run.output);
    }

    #[test]
    fn side_effects_property_passes_for_a_pure_function() {
        let src = "def f(x):\n    return x + 1\n";
        let run = run_property_case(src, "f(1) side_effects");
        assert!(run.passed, "{}", run.output);
    }

    /// Regresión: `termination` se evaluaba como determinismo. Un bucle
    /// infinito debía colgarse hasta el timeout del proceso, no fallar como
    /// propiedad incumplida.
    #[test]
    fn termination_property_detects_a_non_terminating_call() {
        let src = "def f(x):\n    while True:\n        pass\n";
        let run = run_property_case(src, "f(1) termination");
        assert!(!run.passed, "un bucle infinito no termina: {}", run.output);
        assert!(run.output.contains("TIMEOUT"), "{}", run.output);
    }

    #[test]
    fn termination_property_passes_for_a_terminating_call() {
        let src = "def f(x):\n    return sum(range(x))\n";
        let run = run_property_case(src, "f(10) termination");
        assert!(run.passed, "{}", run.output);
    }

    /// `complexity` se evalúa con un límite de tiempo; un algoritmo que se
    /// cuelga en la entrada dada debe fallar, no aprobarse.
    #[test]
    fn complexity_property_detects_a_hang_quickly() {
        // Debe fallar por el límite de la propiedad (2 s), no por el timeout
        // externo del proceso (30 s): si tarda ~30 s, la propiedad no se está
        // evaluando y el caso se aprueba por la puerta de atrás.
        let src = "def f(x):\n    while True:\n        pass\n";
        let started = std::time::Instant::now();
        let run = run_property_case(src, "f(1) complexity");
        let elapsed = started.elapsed();
        assert!(!run.passed, "{}", run.output);
        assert!(
            elapsed < std::time::Duration::from_secs(20),
            "tardó {elapsed:?}: no se aplicó el límite de complexity"
        );
    }

    #[test]
    fn command_cases_are_language_agnostic() {
        let existing = if cfg!(windows) {
            "if exist marker.txt (exit 0) else (exit 1)"
        } else {
            "test -f marker.txt"
        };
        let missing = if cfg!(windows) {
            "if exist missing.txt (exit 0) else (exit 1)"
        } else {
            "test -f missing.txt"
        };
        let description = format!("CONTRACT:\n!{existing} == 0\n!{missing} == 0\n");
        let c = Contract::from_description(&description);
        assert_eq!(c.cases.len(), 2);
        assert!(c.has_commands());

        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("marker.txt"), "x").unwrap();
        let module = dir.path().join("any.txt");
        std::fs::write(&module, "").unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(!run.passed, "el segundo comando falla: {}", run.output);
        assert_eq!(run.passed_cases, 1);
        assert_eq!(run.total, 2);
    }

    #[test]
    fn passing_command_contract_reports_success() {
        let c = Contract::from_description("CONTRACT:\n!exit 0 == 0\n");
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("x.txt");
        std::fs::write(&module, "").unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(run.passed);
        assert_eq!(run.passed_cases, 1);
    }

    #[test]
    fn properties_are_parsed_and_enforced() {
        let c = Contract::from_description(
            "CONTRACT:\nnormalize(' A ') == 'A'\nnormalize(' A ') idempotent\nnext_id(1) deterministic\n",
        );
        assert_eq!(c.cases.len(), 3);
        assert_eq!(c.cases[1].expected, "property idempotent");
        assert_eq!(c.cases[2].expected, "property deterministic");

        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        // Idempotente y determinista.
        std::fs::write(
            &module,
            "def normalize(s):\n    return s.strip().upper()\n\ndef next_id(x):\n    return x + 1\n",
        )
        .unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(run.passed, "{}", run.output);

        // No idempotente: añade un sufijo cada vez.
        std::fs::write(
            &module,
            "def normalize(s):\n    return s + '!'\n\ndef next_id(x):\n    return x + 1\n",
        )
        .unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(!run.passed, "debía fallar la idempotencia: {}", run.output);
    }

    #[test]
    fn raises_cases_are_parsed_and_enforced() {
        let c = Contract::from_description(
            "CONTRACT:\nparse('1h') == 3600\nparse('bad') raises ValueError\n",
        );
        assert_eq!(c.cases.len(), 2);
        assert_eq!(c.cases[1].expected, "raises ValueError");

        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        // Correcto: acepta '1h' y rechaza 'bad'.
        std::fs::write(
            &module,
            "def parse(s):\n    if not s.endswith('h'):\n        raise ValueError('bad')\n    return int(s[:-1]) * 3600\n",
        )
        .unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(run.passed, "{}", run.output);

        // Incorrecto: no valida, así que no lanza la excepción esperada.
        std::fs::write(&module, "def parse(s):\n    return 0\n").unwrap();
        let run = run_contract(&c, &module, "python3", std::time::Duration::from_secs(30)).unwrap();
        assert!(!run.passed, "debía fallar el caso raises: {}", run.output);
    }

    #[test]
    fn harness_file_is_removed_after_the_run() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "def f():\n    return 1\n").unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f()".into(),
                expected: "1".into(),
            }],
        };
        run_contract(
            &contract,
            &module,
            "python3",
            std::time::Duration::from_secs(30),
        )
        .unwrap();
        assert!(!harness_path_for(&module).exists());
    }

    #[test]
    fn empty_contract_is_an_error() {
        let dir = tempfile::TempDir::new().unwrap();
        let module = dir.path().join("impl.py");
        std::fs::write(&module, "x = 1\n").unwrap();
        assert!(run_contract(
            &Contract::default(),
            &module,
            "python3",
            std::time::Duration::from_secs(10)
        )
        .is_err());
    }
}

/// Un sub-objetivo: una parte de la tarea con sus propios casos de aceptación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubGoal {
    /// Nombre corto del sub-objetivo (p. ej. `parse_units`).
    pub name: String,
    /// Qué debe conseguir, en lenguaje natural.
    pub description: String,
    /// Casos que debe cumplir ESTE sub-objetivo.
    pub cases: Vec<Case>,
}

/// Descompone un contrato en sub-objetivos verificables por separado.
///
/// La idea: cuando una tarea completa falla de forma consistente (p. ej.
/// validación de entrada), el problema no suele ser el filtro sino que el
/// modelo no concibe todos los requisitos a la vez. Partir el contrato en
/// grupos hace que cada paso tenga un criterio estrecho y comprobable.
///
/// La agrupación es determinista y conservadora: agrupa por **prefijo de
/// función** y, dentro de cada función, separa los casos de **error**
/// (`raises`) de los de **resultado**. No inventa sub-objetivos que el
/// operador no haya declarado.
pub fn decompose(contract: &Contract) -> Vec<SubGoal> {
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, Vec<Case>> = BTreeMap::new();
    for case in &contract.cases {
        let symbol = case
            .call
            .split('(')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("main")
            .to_string();
        groups.entry(symbol).or_default().push(case.clone());
    }

    let mut goals = Vec::new();
    for (symbol, cases) in groups {
        // Separa casos de error de casos de resultado: son sub-objetivos
        // distintos (una cosa es calcular, otra rechazar entradas inválidas).
        let (errors, rest): (Vec<Case>, Vec<Case>) = cases
            .into_iter()
            .partition(|c| c.expected.contains("raises") || c.expected.starts_with("EXC"));
        let (properties, results): (Vec<Case>, Vec<Case>) = rest
            .into_iter()
            .partition(|c| c.expected.starts_with("property "));

        if !results.is_empty() {
            goals.push(SubGoal {
                name: symbol.clone(),
                description: format!("Implementar el comportamiento normal de `{symbol}`"),
                cases: results,
            });
        }
        if !properties.is_empty() {
            // La descripción se deriva de los casos reales: antes decía
            // «idempotencia, determinismo» aunque el contrato pidiera
            // `termination` o `side_effects`.
            let mut names: Vec<String> = properties
                .iter()
                .filter_map(|c| c.expected.strip_prefix("property "))
                .map(|p| p.trim().to_string())
                .collect();
            names.sort();
            names.dedup();
            goals.push(SubGoal {
                name: format!("{symbol}__properties"),
                description: format!(
                    "Cumplir las propiedades de `{symbol}` ({})",
                    names.join(", ")
                ),
                cases: properties,
            });
        }
        if !errors.is_empty() {
            goals.push(SubGoal {
                name: format!("{symbol}__errors"),
                description: format!(
                    "Hacer que `{symbol}` rechace entradas inválidas (ValueError y similares)"
                ),
                cases: errors,
            });
        }
    }
    goals
}

/// Línea `call == valor` o `call raises Error`, según el caso.
pub fn render_case(case: &Case) -> String {
    if let Some(exc) = case.expected.strip_prefix("raises ") {
        format!("{} raises {}", case.call, exc)
    } else if let Some(prop) = case.expected.strip_prefix("property ") {
        format!("{} {prop}", case.call)
    } else {
        format!("{} == {}", case.call, case.expected)
    }
}

impl SubGoal {
    /// Contrato independiente para este sub-objetivo.
    pub fn contract(&self) -> Contract {
        Contract {
            cases: self.cases.clone(),
        }
    }

    /// Bloque `CONTRACT:` listo para pegar en una especificación o en un
    /// `PlanStep`, de modo que el sub-objetivo sea verificable por separado.
    pub fn as_contract_block(&self) -> String {
        let mut out = String::from("CONTRACT:\n");
        for case in &self.cases {
            out.push_str(&render_case(case));
            out.push('\n');
        }
        out
    }
}

impl Contract {
    /// Presentación legible de la descomposición, para `lai contract split`.
    pub fn render_decomposition(&self) -> String {
        let goals = decompose(self);
        if goals.is_empty() {
            return "El contrato no tiene casos: no hay nada que descomponer.".into();
        }
        let mut out = String::new();
        out.push_str(&format!(
            "{} sub-objetivo(s) a partir de {} caso(s):\n\n",
            goals.len(),
            self.cases.len()
        ));
        for (i, goal) in goals.iter().enumerate() {
            out.push_str(&format!(
                "{}. {} — {}\n",
                i + 1,
                goal.name,
                goal.description
            ));
            for case in &goal.cases {
                out.push_str(&format!("     {}\n", render_case(case)));
            }
        }
        out
    }
}

#[cfg(test)]
mod decomposition_tests {
    use super::*;

    fn contract(lines: &[&str]) -> Contract {
        Contract::from_description(&format!("CONTRACT:\n{}\n", lines.join("\n")))
    }

    /// La descripción del sub-objetivo debe nombrar las propiedades que el
    /// contrato pide, no una lista fija.
    #[test]
    fn property_goal_description_lists_the_requested_properties() {
        let c = Contract::from_description("CONTRACT:\nf(1) side_effects\nf(1) termination\n");
        let goals = decompose(&c);
        let goal = goals
            .iter()
            .find(|g| g.name.ends_with("__properties"))
            .expect("debe haber un sub-objetivo de propiedades");
        assert!(
            goal.description.contains("side_effects"),
            "{}",
            goal.description
        );
        assert!(
            goal.description.contains("termination"),
            "{}",
            goal.description
        );
        assert!(
            !goal.description.contains("idempotencia"),
            "no debe listar propiedades que el contrato no pide: {}",
            goal.description
        );
    }

    #[test]
    fn one_function_becomes_one_goal() {
        let c = contract(&["f(1) == 1", "f(2) == 2"]);
        let goals = decompose(&c);
        assert_eq!(goals.len(), 1);
        assert_eq!(goals[0].name, "f");
        assert_eq!(goals[0].cases.len(), 2);
    }

    #[test]
    fn different_functions_are_separate_goals() {
        let c = contract(&["f(1) == 1", "g(2) == 4"]);
        let goals = decompose(&c);
        assert_eq!(goals.len(), 2);
        let names: Vec<&str> = goals.iter().map(|g| g.name.as_str()).collect();
        assert!(names.contains(&"f"));
        assert!(names.contains(&"g"));
    }

    #[test]
    fn error_cases_become_their_own_goal() {
        let c = contract(&["parse('1h') == 3600", "parse('bad') raises ValueError"]);
        let goals = decompose(&c);
        assert_eq!(goals.len(), 2, "{goals:?}");
        let normal = goals.iter().find(|g| g.name == "parse").unwrap();
        let errors = goals.iter().find(|g| g.name == "parse__errors").unwrap();
        assert_eq!(normal.cases.len(), 1);
        assert_eq!(errors.cases.len(), 1);
        assert!(errors.description.contains("rechace"));
    }

    #[test]
    fn decomposition_preserves_every_case() {
        let c = contract(&["f(1) == 1", "f(2) raises ValueError", "g() == 0"]);
        let goals = decompose(&c);
        let total: usize = goals.iter().map(|g| g.cases.len()).sum();
        assert_eq!(
            total,
            c.cases.len(),
            "no se debe perder ni duplicar ningún caso"
        );
    }

    #[test]
    fn renders_raises_cases_without_equality_sign() {
        let c = contract(&["f(1) == 1", "f('x') raises ValueError"]);
        let text = c.render_decomposition();
        assert!(text.contains("f(1) == 1"));
        assert!(text.contains("f('x') raises ValueError"));
        assert!(!text.contains("== raises"), "no debe mostrarse '== raises'");
    }

    #[test]
    fn sub_goal_block_round_trips_through_the_parser() {
        let c = contract(&["f(1) == 1", "f('x') raises ValueError"]);
        for goal in decompose(&c) {
            let block = goal.as_contract_block();
            let reparsed = Contract::from_description(&block);
            assert_eq!(
                reparsed.cases.len(),
                goal.cases.len(),
                "el bloque debe poder reutilizarse como contrato: {block}"
            );
        }
    }

    #[test]
    fn empty_contract_yields_no_goals() {
        assert!(decompose(&Contract::default()).is_empty());
    }

    #[test]
    fn sub_goal_contract_contains_only_its_cases() {
        let c = contract(&["f(1) == 1", "g(2) == 2"]);
        let goals = decompose(&c);
        let f = goals.iter().find(|g| g.name == "f").unwrap();
        let fc = f.contract();
        assert_eq!(fc.cases.len(), 1);
        assert_eq!(fc.cases[0].call, "f(1)");
    }
}
