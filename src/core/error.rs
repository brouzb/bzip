use thiserror::Error;

#[derive(Debug, Error)]
pub enum BzipError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Archive engine not found: {0}")]
    EngineNotFound(String),

    #[error("Failed to load archive engine: {0}")]
    EngineLoad(String),

    #[error("Failed to open archive: {0}")]
    ArchiveOpen(String),

    #[error("Incomplete multi-part archive — missing volume: {0}")]
    MissingVolume(String),

    #[error("Unsupported or corrupted archive format: {0}")]
    ArchiveFormat(String),

    #[error("Password required to access archive")]
    PasswordRequired,

    #[error("Incorrect archive password")]
    WrongPassword,

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Password search timed out after {0}s")]
    Timeout(u32),

    #[error("Password vault error: {0}")]
    Vault(String),

    #[error("Unsafe or invalid archive path: {0}")]
    InvalidPath(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(String),
}

pub type BzipResult<T> = Result<T, BzipError>;