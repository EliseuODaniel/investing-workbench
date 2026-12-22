use std::fmt;

/// Data layer error covering SQLite, Parquet/Arrow, filesystem, HTTP, archives, and serialization.
#[derive(Debug)]
pub enum DataError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    Arrow(arrow::error::ArrowError),
    Parquet(parquet::errors::ParquetError),
    SerdeJson(serde_json::Error),
    Http(reqwest::Error),
    Csv(csv::Error),
    Zip(zip::result::ZipError),
    InvalidData(String),
    NotFound(String),
    Conflict(String),
    LockPoisoned(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(e) => write!(f, "sqlite error: {e}"),
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::Arrow(e) => write!(f, "arrow error: {e}"),
            Self::Parquet(e) => write!(f, "parquet error: {e}"),
            Self::SerdeJson(e) => write!(f, "json error: {e}"),
            Self::Http(e) => write!(f, "http error: {e}"),
            Self::Csv(e) => write!(f, "csv error: {e}"),
            Self::Zip(e) => write!(f, "zip error: {e}"),
            Self::InvalidData(msg) => write!(f, "invalid data: {msg}"),
            Self::NotFound(msg) => write!(f, "not found: {msg}"),
            Self::Conflict(msg) => write!(f, "conflict: {msg}"),
            Self::LockPoisoned(msg) => write!(f, "lock poisoned: {msg}"),
        }
    }
}

impl std::error::Error for DataError {}

impl From<rusqlite::Error> for DataError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sqlite(value)
    }
}

impl From<std::io::Error> for DataError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<arrow::error::ArrowError> for DataError {
    fn from(value: arrow::error::ArrowError) -> Self {
        Self::Arrow(value)
    }
}

impl From<parquet::errors::ParquetError> for DataError {
    fn from(value: parquet::errors::ParquetError) -> Self {
        Self::Parquet(value)
    }
}

impl From<serde_json::Error> for DataError {
    fn from(value: serde_json::Error) -> Self {
        Self::SerdeJson(value)
    }
}

impl From<reqwest::Error> for DataError {
    fn from(value: reqwest::Error) -> Self {
        Self::Http(value)
    }
}

impl From<csv::Error> for DataError {
    fn from(value: csv::Error) -> Self {
        Self::Csv(value)
    }
}

impl From<zip::result::ZipError> for DataError {
    fn from(value: zip::result::ZipError) -> Self {
        Self::Zip(value)
    }
}

pub type DataResult<T> = Result<T, DataError>;
