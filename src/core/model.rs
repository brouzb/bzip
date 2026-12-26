use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveFormat {
    Rar,
    Zip,
    SevenZ,
    SfxExe,
    Nsis,
    Msi,
    Cab,
    Tar,
    Gzip,
    Bzip2,
    Xz,
    Iso,
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    UnRar,
    SevenZ,
    RarCli,
}

#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub index: u32,
    pub path: String,
    pub size: u64,
    pub packed_size: u64,
    pub is_dir: bool,
    pub is_encrypted: bool,
    pub crc: Option<u32>,
    pub modified_utc: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ArchiveSummary {
    pub path: PathBuf,
    pub format: ArchiveFormat,
    pub engine: EngineKind,
    pub entries: Vec<ArchiveEntry>,
    pub is_solid: bool,
    pub has_encrypted_headers: bool,
    pub active_password: Option<String>,
    pub volumes: Vec<PathBuf>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExtractOptions {
    pub destination: PathBuf,
    pub password: Option<String>,
    pub indices: Option<Vec<u32>>,
    pub overwrite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressFormat {
    Zip,
    SevenZ,
    Rar,
}

#[derive(Debug, Clone)]
pub struct CompressOptions {
    pub output: PathBuf,
    pub inputs: Vec<PathBuf>,
    pub format: CompressFormat,
    pub level: u8,
    pub password: Option<String>,
    pub encrypt_headers: bool,
}