/// Calcula el n-ésimo número de Fibonacci de forma iterativa.
///
/// # Argumentos
/// * `n` - El índice del número de Fibonacci a calcular (0-indexed)
///
/// # Retorna
/// El n-ésimo número de Fibonacci
///
/// # Ejemplos
/// ```
/// assert_eq!(fibonacci(0), 0);
/// assert_eq!(fibonacci(1), 1);
/// assert_eq!(fibonacci(10), 55);
/// ```
pub fn fibonacci(n: u64) -> u64 {
    match n {
        0 => 0,
        1 => 1,
        _ => {
            let mut a = 0u64;
            let mut b = 1u64;
            for _ in 2..=n {
                let c = a.saturating_add(b);
                a = b;
                b = c;
            }
            b
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fibonacci_zero() {
        assert_eq!(fibonacci(0), 0);
    }

    #[test]
    fn test_fibonacci_one() {
        assert_eq!(fibonacci(1), 1);
    }

    #[test]
    fn test_fibonacci_two() {
        assert_eq!(fibonacci(2), 1);
    }

    #[test]
    fn test_fibonacci_three() {
        assert_eq!(fibonacci(3), 2);
    }

    #[test]
    fn test_fibonacci_ten() {
        assert_eq!(fibonacci(10), 55);
    }

    #[test]
    fn test_fibonacci_twenty() {
        assert_eq!(fibonacci(20), 6765);
    }

    #[test]
    fn test_fibonacci_thirty() {
        assert_eq!(fibonacci(30), 832040);
    }

    #[test]
    fn test_fibonacci_large() {
        // Test que no haga overflow para valores grandes
        // fibonacci(93) = 12200160415121876738 (máximo que cabe en u64)
        assert_eq!(fibonacci(93), 12200160415121876738);
    }

    #[test]
    fn test_fibonacci_sequence() {
        // Verificar los primeros 15 números de la secuencia
        let expected = vec![
            0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377
        ];
        for (i, &exp) in expected.iter().enumerate() {
            assert_eq!(fibonacci(i as u64), exp, "Falló en índice {}", i);
        }
    }
}