use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("system error: {0}")]
    System(String),
    /// Validation failure with a ready-to-show Ukrainian explanation (e.g. grading rules).
    #[error("rejected: {0}")]
    Rejected(String),
    #[error("not found")]
    NotFound,
    #[error("database lock poisoned")]
    Lock,
}

impl AppError {
    /// Message shown to the user (Ukrainian). Technical details go to the log only.
    pub fn user_message(&self) -> String {
        match self {
            AppError::Rejected(msg) => msg.clone(),
            AppError::Invalid(_) => "Некоректні дані. Перевірте введені значення.".into(),
            AppError::NotFound => "Запис не знайдено. Можливо, його вже видалено.".into(),
            _ => "Сталася внутрішня помилка. Деталі записано в журнал.".into(),
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        log::error!("{self}");
        s.serialize_str(&self.user_message())
    }
}

pub type AppResult<T> = Result<T, AppError>;
