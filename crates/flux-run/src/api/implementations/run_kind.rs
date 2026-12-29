use super::super::enums::run_kind::RunKind;

impl RunKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Test => "test",
            Self::Script => "script",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "test" => Self::Test,
            "script" => Self::Script,
            _ => Self::App,
        }
    }
}
