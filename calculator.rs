// Calculadora básica en Rust con tests unitarios

/// Suma dos números
pub fn sumar(a: f64, b: f64) -> f64 {
    a + b
}

/// Resta dos números (a - b)
pub fn restar(a: f64, b: f64) -> f64 {
    a - b
}

/// Multiplica dos números
pub fn multiplicar(a: f64, b: f64) -> f64 {
    a * b
}

/// Divide dos números (a / b)
/// Retorna None si el divisor es cero
pub fn dividir(a: f64, b: f64) -> Option<f64> {
    if b == 0.0 {
        None
    } else {
        Some(a / b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sumar() {
        assert_eq!(sumar(2.0, 3.0), 5.0);
        assert_eq!(sumar(-1.0, 1.0), 0.0);
        assert_eq!(sumar(0.0, 0.0), 0.0);
        assert_eq!(sumar(1.5, 2.5), 4.0);
    }

    #[test]
    fn test_restar() {
        assert_eq!(restar(5.0, 3.0), 2.0);
        assert_eq!(restar(0.0, 5.0), -5.0);
        assert_eq!(restar(10.0, 10.0), 0.0);
        assert_eq!(restar(3.5, 1.2), 2.3);
    }

    #[test]
    fn test_multiplicar() {
        assert_eq!(multiplicar(3.0, 4.0), 12.0);
        assert_eq!(multiplicar(-2.0, 3.0), -6.0);
        assert_eq!(multiplicar(0.0, 100.0), 0.0);
        assert_eq!(multiplicar(1.5, 2.0), 3.0);
    }

    #[test]
    fn test_dividir() {
        assert_eq!(dividir(10.0, 2.0), Some(5.0));
        assert_eq!(dividir(7.0, 2.0), Some(3.5));
        assert_eq!(dividir(-6.0, 2.0), Some(-3.0));
        assert_eq!(dividir(0.0, 5.0), Some(0.0));
    }

    #[test]
    fn test_dividir_por_cero() {
        assert_eq!(dividir(5.0, 0.0), None);
        assert_eq!(dividir(0.0, 0.0), None);
    }
}