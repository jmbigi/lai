//! Regresión: `lai code` debe fallar con exit code != 0 y no dejar archivo
//! cuando el modelo solo devuelve código sintácticamente inválido.
//!
//! Usa un servidor HTTP local mínimo; no requiere llama.cpp ni Ollama.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

/// Servidor OpenAI-compatible mínimo que responde tres veces con código
/// sintácticamente inválido.
fn spawn_invalid_code_server() -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    listener
        .set_nonblocking(true)
        .expect("set mock server nonblocking");
    let address = listener.local_addr().expect("local address");

    let server = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut served = 0;
        while served < 3 && Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut request = [0_u8; 4096];
                    let _ = stream.read(&mut request);
                    let body = r#"{"choices":[{"message":{"role":"assistant","content":"not valid python"},"finish_reason":"stop"}]}"#;
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    stream
                        .write_all(response.as_bytes())
                        .expect("write mock response");
                    stream.flush().expect("flush mock response");
                    served += 1;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("mock server accept failed: {error}"),
            }
        }
    });

    (address, server)
}

fn run_code(address: SocketAddr, workdir: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lai"))
        .args([
            "--base-url",
            &format!("http://{address}/v1"),
            "--model",
            "mock",
            "code",
            "Implementa una función de prueba",
            "out.py",
            "--yolo",
        ])
        .current_dir(workdir)
        .output()
        .expect("run lai code")
}

fn assert_failure(output: &Output) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "lai code debía fallar; stdout={stdout} stderr={stderr}"
    );
    assert!(
        stderr.contains("No se generó código aceptable"),
        "stderr debe explicar el fallo: {stderr}"
    );
}

#[test]
fn code_failure_exits_nonzero_and_does_not_write() {
    let (address, server) = spawn_invalid_code_server();
    let temp = tempfile::tempdir().expect("temp dir");
    let output = run_code(address, temp.path());
    server.join().expect("mock server join");

    assert_failure(&output);
    assert!(
        !temp.path().join("out.py").exists(),
        "no debe quedar un archivo inválido en el destino"
    );
}

#[test]
fn code_failure_restores_existing_file() {
    let (address, server) = spawn_invalid_code_server();
    let temp = tempfile::tempdir().expect("temp dir");
    let original = "def original():\n    return 42\n";
    std::fs::write(temp.path().join("out.py"), original).expect("write original");

    let output = run_code(address, temp.path());
    server.join().expect("mock server join");

    assert_failure(&output);
    let restored = std::fs::read_to_string(temp.path().join("out.py")).expect("read restored");
    assert_eq!(
        restored, original,
        "un fallo no puede sobrescribir el archivo original"
    );
}
