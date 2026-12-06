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
            // Un caso es válido si tiene ` == ` fuera de paréntesis/corchetes.
            if let Some((call, expected)) = split_top_level_eq(line) {
                if in_block || looks_like_call(&call) {
                    cases.push(Case {
                        call: call.trim().to_string(),
                        expected: expected.trim().to_string(),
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
            out.push_str(&format!("  {}  ==>  {}\n", case.call, case.expected));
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
            r#"import importlib.util
import sys

CASES = [
{cases_src}]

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

/// Heurística mínima para aceptar líneas de caso sin el marcador `CONTRACT:`.
fn looks_like_call(call: &str) -> bool {
    let t = call.trim();
    t.contains('(') && t.ends_with(')') && !t.starts_with("assert ")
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
    let stem = module_path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("el módulo no tiene nombre de archivo válido")?;
    // `Path::parent()` de un nombre relativo ("x.py") es `Some("")`, y
    // `current_dir("")` falla con ENOENT. Se normaliza a ".".
    let dir = match module_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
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
    fn relative_module_path_works() {
        // Regresión: `Path::parent()` de "x.py" es Some("") y `current_dir("")`
        // fallaba con ENOENT. Debe evaluarse desde el directorio actual.
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("rel.py"), "def f():\n    return 7\n").unwrap();
        let cwd = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let contract = Contract {
            cases: vec![Case {
                call: "f()".into(),
                expected: "7".into(),
            }],
        };
        let run = run_contract(
            &contract,
            Path::new("rel.py"),
            "python3",
            std::time::Duration::from_secs(30),
        );
        std::env::set_current_dir(cwd).unwrap();
        let run = run.unwrap();
        assert!(run.passed, "{}", run.output);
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
