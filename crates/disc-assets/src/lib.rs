//! Reads the true contents of the game's files from the disk image
//! (`assets/disch/DSC`). No dependencies, no extraction step, and no original
//! data in this crate: everything is read from the image at run time.
//!
//! The directory gives each file a position. For flag-0 entries the file is
//! there; for flag-1 entries the bytes there are not what the game loads, and
//! the true file sits [`TRUE_OFFSET_DELTA`] bytes further on, raw or in an
//! `Ice!` container (`docs/loriciel-formats.md`, `reports/part14-containers.md`).
//!
//! ```no_run
//! let image = disc_assets::DiskImage::open("assets/disch/DSC")?;
//! let tiles = image.file("DALLES01.DAT")?;
//! # let _ = tiles;
//! # Ok::<(), disc_assets::AssetError>(())
//! ```

pub mod dir;
pub mod habs;
pub mod ice;
pub mod music;
pub mod nsq;
pub mod resident;

use std::fmt;
use std::path::{Path, PathBuf};

pub use dir::{DirEntry, DirError, TRUE_OFFSET_DELTA, parse_directory};
pub use habs::{ProgramError, Segment, parse_program};
pub use ice::IceError;
pub use music::MusicData;
pub use resident::{ASSET_ADDRESSES, RESIDENT_SIZE, asset_address};

/// A failure to read the image or one of its files.
#[derive(Debug)]
pub enum AssetError {
    /// The image could not be read.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The directory holds a malformed record.
    Directory(DirError),
    /// There is no directory record at all: this is not a disk image.
    NoDirectory,
    /// No directory entry has this name.
    NotFound { name: String },
    /// The entry's flag is neither 0 nor 1, so its true position is unknown.
    UnknownFlag { name: String, flag: u8 },
    /// The file's true position runs past the end of the image.
    CutShort {
        name: String,
        end: usize,
        image_len: usize,
    },
    /// The container's packed size differs from the directory's file size.
    SizeMismatch {
        name: String,
        directory: u32,
        container: u32,
    },
    /// The file's `Ice!` container does not decode.
    Depack { name: String, source: IceError },
    /// The program file is not a well-formed segment list.
    Program { name: String, source: ProgramError },
    /// A segment or asset does not fit in the resident image.
    OutsideMemory {
        name: String,
        address: u32,
        len: usize,
    },
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Directory(e) => write!(f, "disk directory: {e}"),
            Self::NoDirectory => write!(f, "no disk directory: not a Disc image"),
            Self::NotFound { name } => write!(f, "{name}: not in the disk directory"),
            Self::UnknownFlag { name, flag } => write!(f, "{name}: unknown directory flag {flag}"),
            Self::CutShort {
                name,
                end,
                image_len,
            } => write!(
                f,
                "{name}: the image is cut short (file ends at 0x{end:x}, image at 0x{image_len:x})"
            ),
            Self::SizeMismatch {
                name,
                directory,
                container,
            } => write!(
                f,
                "{name}: container says {container} bytes, directory says {directory}"
            ),
            Self::Depack { name, source } => write!(f, "{name}: {source}"),
            Self::Program { name, source } => write!(f, "{name}: {source}"),
            Self::OutsideMemory { name, address, len } => {
                write!(
                    f,
                    "{name}: {len} bytes at ${address:X} do not fit in memory"
                )
            }
        }
    }
}

impl std::error::Error for AssetError {}

/// A disk image with its parsed directory.
#[derive(Debug)]
pub struct DiskImage {
    data: Vec<u8>,
    entries: Vec<DirEntry>,
}

impl DiskImage {
    /// Read and parse the image at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        let path = path.as_ref();
        let data = std::fs::read(path).map_err(|source| AssetError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(data)
    }

    /// Parse an image already in memory.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, AssetError> {
        let entries = parse_directory(&data).map_err(AssetError::Directory)?;
        if entries.is_empty() {
            return Err(AssetError::NoDirectory);
        }
        Ok(Self { data, entries })
    }

    /// The directory, in disk order.
    pub fn entries(&self) -> &[DirEntry] {
        &self.entries
    }

    fn entry(&self, name: &str) -> Result<&DirEntry, AssetError> {
        self.entries
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| AssetError::NotFound { name: name.into() })
    }

    /// The file as stored at its true position: exactly its directory size,
    /// still packed if it is an `Ice!` container.
    pub fn stored(&self, name: &str) -> Result<&[u8], AssetError> {
        let e = self.entry(name)?;
        let start = e.true_offset().ok_or_else(|| AssetError::UnknownFlag {
            name: e.name.clone(),
            flag: e.flag,
        })?;
        let end = start + e.byte_size as usize;
        self.data
            .get(start..end)
            .ok_or_else(|| AssetError::CutShort {
                name: e.name.clone(),
                end,
                image_len: self.data.len(),
            })
    }

    /// The file's true contents, depacked when stored as an `Ice!` container.
    pub fn file(&self, name: &str) -> Result<Vec<u8>, AssetError> {
        let stored = self.stored(name)?;
        if !stored.starts_with(ice::MAGIC) {
            return Ok(stored.to_vec());
        }
        let depack_error = |source| AssetError::Depack {
            name: name.into(),
            source,
        };
        let container = ice::packed_len(stored).map_err(depack_error)?;
        if container as usize != stored.len() {
            return Err(AssetError::SizeMismatch {
                name: name.into(),
                directory: stored.len() as u32,
                container,
            });
        }
        ice::depack(stored).map_err(depack_error)
    }
}
