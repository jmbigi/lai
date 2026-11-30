/// Calcula el factorial de un número de forma recursiva.
/// 
/// # Argumentos
/// * `n` - Un número entero sin signo de 64 bits
/// 
/// # Retorna
/// El factorial de `n` como `u64`
/// 
/// # Ejemplos
/// ```
/// assert_eq!(factorial(0), 1);
/// assert_eq!(factorial(1), 1);
/// assert_eq!(factorial(5), 120);
/// ```
pub fn factorial(n: u64) -> u64 {
    match n {
        0 | 1 => 1,
        _ => n * factorial(n - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_factorial_zero() {
        assert_eq!(factorial(0), 1);
    }

    #[test]
    fn test_factorial_one() {
        assert_eq!(factorial(1), 1);
    }

    #[test]
    fn test_factorial_small_numbers() {
        assert_eq!(factorial(2), 2);
        assert_eq!(factorial(3), 6);
        assert_eq!(factorial(4), 24);
        assert_eq!(factorial(5), 120);
        assert_eq!(factorial(6), 720);
    }

    #[test]
    fn test_factorial_medium_numbers() {
        assert_eq!(factorial(10), 3_628_800);
        assert_eq!(factorial(12), 479_001_600);
    }

    #[test]
    fn test_factorial_larger_numbers() {
        // 20! = 2_432_902_008_176_640_000 (fits in u64)
        assert_eq!(factorial(20), 2_432_902_008_176_640_000);
    }

    #[test]
    #[should_panic(expected = "attempt to multiply with overflow")]
    fn test_factorial_overflow() {
        // 21! overflows u64 (max is 20!)
        // This test verifies that overflow panics in debug mode
        let _ = factorial(21);
    }
}