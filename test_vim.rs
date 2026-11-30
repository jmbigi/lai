/// Suma dos enteros de 32 bits.
pub fn sumar(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sumar_positivos() {
        assert_eq!(sumar(2, 3), 5);
    }

    #[test]
    fn test_sumar_negativos() {
        assert_eq!(sumar(-4, -6), -10);
    }

    #[test]
    fn test_sumar_mixtos() {
        assert_eq!(sumar(-5, 10), 5);
    }

    #[test]
    fn test_sumar_cero() {
        assert_eq!(sumar(0, 0), 0);
        assert_eq!(sumar(7, 0), 7);
        assert_eq!(sumar(0, -3), -3);
    }

    #[test]
    fn test_sumar_limites() {
        assert_eq!(sumar(i32::MAX, 0), i32::MAX);
        assert_eq!(sumar(i32::MIN, 0), i32::MIN);
        // Suma que no desborda
        assert_eq!(sumar(1000000, 2000000), 3000000);
    }
}