fn suma(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_suma() {
        assert_eq!(suma(2, 3), 5);
        assert_eq!(suma(-1, 1), 0);
        assert_eq!(suma(0, 0), 0);
        assert_eq!(suma(100, 200), 300);
    }
}