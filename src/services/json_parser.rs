use serde_json;

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Parse error at line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

pub fn parse(input: &str) -> Result<serde_json::Value, ParseError> {
    serde_json::from_str(input).map_err(|e| {
        let line = e.line() + 1;
        let column = e.column() + 1;
        ParseError {
            message: e.to_string(),
            line,
            column,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_object() {
        let result = parse(r#"{"name": "test", "value": 42}"#);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert_eq!(value["name"], "test");
        assert_eq!(value["value"], 42);
    }

    #[test]
    fn test_parse_valid_array() {
        let result = parse(r#"[1, 2, 3]"#);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert!(value.is_array());
        assert_eq!(value.as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_parse_invalid_json() {
        let result = parse(r#"{"name": "test",}"#);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.message.contains("trailing"));
    }

    #[test]
    fn test_parse_empty_string() {
        let result = parse("");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_nested_structure() {
        let json = r#"{"users": [{"name": "Alice", "age": 30}, {"name": "Bob", "age": 25}]}"#;
        let result = parse(json);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert_eq!(value["users"][0]["name"], "Alice");
        assert_eq!(value["users"][1]["age"], 25);
    }

    #[test]
    fn test_parse_null_values() {
        let result = parse(r#"{"key": null}"#);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert!(value["key"].is_null());
    }

    #[test]
    fn test_parse_boolean_values() {
        let result = parse(r#"{"active": true, "disabled": false}"#);
        assert!(result.is_ok());
        let value = result.unwrap();
        assert_eq!(value["active"], true);
        assert_eq!(value["disabled"], false);
    }

    #[test]
    fn test_parse_error_location() {
        let json = r#"{"key": "value"
missing_brace"#;
        let result = parse(json);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.line > 0);
        assert!(err.column > 0);
    }
}
