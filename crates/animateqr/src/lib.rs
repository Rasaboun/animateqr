//! animateqr: QR codes that scan, look good, and come out the same on every
//! platform. Basic codes, art codes (a picture blended in) and animated codes.
#![forbid(unsafe_code)]

mod code;
mod error;

pub use code::{Code, EcLevel, EncodeOptions, ModuleRole};
pub use error::{Error, Result};
