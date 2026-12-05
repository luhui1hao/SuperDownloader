use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidUrl(String),
    Unsupported(String),
    AuthRequired(String),
    Network(String),
    Parse(String),
    Io(String),
    Cancelled,
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(message)
            | Self::Unsupported(message)
            | Self::AuthRequired(message)
            | Self::Network(message)
            | Self::Parse(message)
            | Self::Io(message) => f.write_str(message),
            Self::Cancelled => f.write_str("Operation cancelled"),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<CoreError> for String {
    fn from(value: CoreError) -> Self {
        value.to_string()
    }
}
