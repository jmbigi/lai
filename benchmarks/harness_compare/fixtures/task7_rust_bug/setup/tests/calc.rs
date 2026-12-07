use calc_rs::{add, divide, multiply};

#[test]
fn add_works() {
    assert_eq!(add(2, 3), 5);
    assert_eq!(add(-2, -3), -5);
}

#[test]
fn multiply_works() {
    assert_eq!(multiply(4, 5), 20);
}

#[test]
fn divide_works() {
    assert_eq!(divide(10, 2), 5);
}
