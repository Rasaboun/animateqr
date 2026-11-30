use std::fmt;

/// Everything that can go wrong in animateqr.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// An option is out of range; the message names the option.
    InvalidOption(&'static str),
    /// The text does not fit in any allowed QR version.
    DataTooLong,
    /// An input is larger than the configured [`crate::Limits`].
    LimitExceeded(&'static str),
    /// An input picture or GIF could not be decoded.
    UnreadableImage(String),
    /// Writing an output file failed.
    Encode(String),
}

/// Result type used across animateqr.
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidOption(msg) => write!(f, "invalid option: {msg}"),
            Error::DataTooLong => f.write_str("text is too long for a QR code with these options"),
            Error::LimitExceeded(msg) => write!(f, "input too large: {msg}"),
            Error::UnreadableImage(msg) => write!(f, "unreadable image: {msg}"),
            Error::Encode(msg) => write!(f, "encoding failed: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
