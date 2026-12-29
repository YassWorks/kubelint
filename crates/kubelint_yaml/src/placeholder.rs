/// Whether `value` holds a placeholder of a template tool (`{{ .Values.name }}`,
/// `${NAME}`, `$(NAME)`, `$NAME`), so its final text is unknown.
///
/// ```
/// use kubelint_yaml::has_placeholder;
///
/// assert!(has_placeholder("app-${NAME}"));
/// assert!(!has_placeholder("$5"));
/// ```
pub fn has_placeholder(value: &str) -> bool {
    value.contains("{{")
        || value.split('$').skip(1).any(|rest| {
            rest.starts_with(|c: char| matches!(c, '{' | '(' | '_') || c.is_ascii_alphabetic())
        })
}
