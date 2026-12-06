/// Convert a title into a URL slug.
///
/// Rules:
/// - lowercase ASCII letters and digits are kept;
/// - every run of other characters (spaces, punctuation, underscores) becomes
///   a single `-`;
/// - leading and trailing `-` are removed;
/// - an empty input (or one with no alphanumeric characters) yields "".
pub fn slugify(input: &str) -> String {
    todo!("implement slugify")
}
