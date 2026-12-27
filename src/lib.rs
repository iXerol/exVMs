#[cfg(not(target_os = "macos"))]
compile_error!("exVMs currently supports macOS only.");

pub mod catalog;
mod copy_title;
pub mod db;
pub mod export;
pub mod ffi;
pub mod macos;
pub mod sanitize;
pub mod storage;
pub mod template;
pub mod time;

use std::path::PathBuf;

use thiserror::Error;

pub type Result<T> = std::result::Result<T, ExvmsError>;

#[derive(Debug, Error)]
pub enum ExvmsError {
    #[error("Voice Memos recordings directory was not found")]
    StorageNotFound,
    #[error("Voice Memos database was not found in {0}")]
    DatabaseNotFound(PathBuf),
    #[error("permission denied reading Voice Memos data at {0}")]
    StorageAccessDenied(PathBuf),
    #[error("missing required column(s) in {table}: {columns:?}")]
    MissingColumns {
        table: &'static str,
        columns: Vec<&'static str>,
    },
    #[error("unsupported Voice Memos database schema: {0}")]
    UnsupportedDatabase(String),
    #[error("recording id(s) not found: {0:?}")]
    MissingIds(Vec<i64>),
    #[error(
        "recording id(s) need download, are incomplete, or are corrupted and cannot be exported: {0:?}. Check the availability details in `view`, or open/download them in Voice Memos.app first"
    )]
    NeedsDownloadRequested(Vec<i64>),
    #[error("no local-exportable recordings were selected")]
    NoExportableRecordings,
    #[error("unsafe source path for recording {id}: {path}")]
    UnsafeSourcePath { id: i64, path: String },
    #[error("target already exists for recording {id}: {path}")]
    TargetExists { id: i64, path: PathBuf },
    #[error("multiple recordings would export to the same target: {path}: ids {ids:?}")]
    TargetCollision { path: PathBuf, ids: Vec<i64> },
    #[error("failed to classify local availability for recording {id}: {message}")]
    Availability { id: i64, message: String },
    #[error("invalid arguments: {0}")]
    InvalidArguments(String),
    #[error("invalid filename format: {0}")]
    InvalidFilenameFormat(String),
    #[error("export cancelled")]
    Cancelled,
    #[error("SQLite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("macOS API error: {0}")]
    Macos(String),
}
