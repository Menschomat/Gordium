use serde::Serialize;

pub const MAX_NAME_SCALAR_VALUES: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GreetingError {
    EmptyName,
    NameTooLong,
}

pub fn build_greeting(name: &str) -> Result<String, GreetingError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(GreetingError::EmptyName);
    }

    // Count Unicode scalar values after trimming so multibyte characters are treated fairly.
    if trimmed.chars().count() > MAX_NAME_SCALAR_VALUES {
        return Err(GreetingError::NameTooLong);
    }

    Ok(format!("Hello, {trimmed}!"))
}

#[tauri::command]
pub fn greet(name: &str) -> Result<String, GreetingError> {
    build_greeting(name)
}

#[cfg(test)]
mod tests {
    use super::{GreetingError, MAX_NAME_SCALAR_VALUES, build_greeting};

    #[test]
    fn greets_valid_name() {
        assert_eq!(build_greeting("Alice"), Ok("Hello, Alice!".to_string()));
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(
            build_greeting("  \t Alice \n "),
            Ok("Hello, Alice!".to_string())
        );
    }

    #[test]
    fn rejects_empty_and_whitespace_only_input() {
        assert_eq!(build_greeting(""), Err(GreetingError::EmptyName));
        assert_eq!(build_greeting("   \t\n  "), Err(GreetingError::EmptyName));
    }

    #[test]
    fn accepts_exact_ascii_limit_and_rejects_over_limit() {
        let exact = "a".repeat(MAX_NAME_SCALAR_VALUES);
        assert_eq!(build_greeting(&exact), Ok(format!("Hello, {exact}!")));

        let padded = format!("  {exact}  ");
        assert_eq!(build_greeting(&padded), Ok(format!("Hello, {exact}!")));

        let too_long = "a".repeat(MAX_NAME_SCALAR_VALUES + 1);
        assert_eq!(build_greeting(&too_long), Err(GreetingError::NameTooLong));
    }

    #[test]
    fn counts_unicode_scalar_values_for_multibyte_text() {
        let exact_emoji = "🙂".repeat(MAX_NAME_SCALAR_VALUES);
        assert_eq!(
            build_greeting(&exact_emoji),
            Ok(format!("Hello, {exact_emoji}!"))
        );

        let too_many_emoji = "🙂".repeat(MAX_NAME_SCALAR_VALUES + 1);
        assert_eq!(
            build_greeting(&too_many_emoji),
            Err(GreetingError::NameTooLong)
        );

        let accented = "é".repeat(MAX_NAME_SCALAR_VALUES);
        assert_eq!(build_greeting(&accented), Ok(format!("Hello, {accented}!")));
    }

    #[test]
    fn serializes_error_codes_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&GreetingError::EmptyName).unwrap(),
            "\"empty_name\""
        );
        assert_eq!(
            serde_json::to_string(&GreetingError::NameTooLong).unwrap(),
            "\"name_too_long\""
        );
    }
}
