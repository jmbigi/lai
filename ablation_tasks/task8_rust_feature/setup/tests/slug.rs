use slug_rs::slugify;

#[test]
fn basic_words() {
    assert_eq!(slugify("Hello, World!"), "hello-world");
}

#[test]
fn collapses_separators() {
    assert_eq!(slugify("  Multiple   spaces  "), "multiple-spaces");
    assert_eq!(slugify("a_b__c"), "a-b-c");
}

#[test]
fn keeps_digits() {
    assert_eq!(slugify("Rust 2024"), "rust-2024");
}

#[test]
fn strips_punctuation_and_empty_input() {
    assert_eq!(slugify("C++ and Rust"), "c-and-rust");
    assert_eq!(slugify(""), "");
    assert_eq!(slugify("---"), "");
}
