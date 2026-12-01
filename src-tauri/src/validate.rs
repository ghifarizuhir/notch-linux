pub fn title(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Title cannot be empty.".to_string());
    }
    if trimmed.chars().count() > 200 {
        return Err("Title must be 200 characters or fewer.".to_string());
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_rejects_bad_titles() {
        assert_eq!(title("  Buy milk  ").unwrap(), "Buy milk");
        assert!(title("   ").is_err());
        assert!(title(&"x".repeat(201)).is_err());
    }
}
