fn resta(a: i32, b: i32) -> i32 {
    a - b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resta_basic() {
        assert_eq!(resta(10, 4), 6);
    }

    #[test]
    fn test_resta_negative() {
        assert_eq!(resta(5, 10), -5);
    }

    #[test]
    fn test_resta_zero() {
        assert_eq!(resta(0, 0), 0);
    }
}