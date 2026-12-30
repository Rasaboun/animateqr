use crate::{Error, Result};
use fast_qr::qr::QRCodeError;
use fast_qr::{ECL, ModuleType, QRBuilder, Version};

/// Error-correction level: how much of the code can be damaged and still scan
/// (about 7 %, 15 %, 25 % and 30 %).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EcLevel {
    L,
    #[default]
    M,
    Q,
    H,
}

/// Options for [`Code::encode`].
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct EncodeOptions {
    pub ec_level: EcLevel,
    /// QR version 1..=40; `None` picks the smallest version that fits.
    pub version: Option<u8>,
    /// Smallest version `None` may pick, 1..=40; `None` for no minimum.
    pub min_version: Option<u8>,
}

impl EncodeOptions {
    /// For a code with a logo ([`Renderer::render_logo`](crate::Renderer)): the
    /// highest error correction, to make up for the modules it covers, and room
    /// for it between the finder patterns.
    pub fn for_logo() -> EncodeOptions {
        EncodeOptions {
            ec_level: EcLevel::H,
            min_version: Some(3),
            ..Default::default()
        }
    }
}

/// What a module (one square of the code) is for.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleRole {
    /// Carries data or error correction; may be blended with a picture.
    Data,
    /// Finder, separator, timing, alignment, format or version information:
    /// must stay solid for scanners to find the code.
    Function,
}

/// An encoded QR code: its module grid and the role of every module.
#[derive(Clone, Debug)]
pub struct Code {
    size: usize,
    version: u8,
    ec_level: EcLevel,
    mask: u8,
    text: String,
    dark: Vec<bool>,
    roles: Vec<ModuleRole>,
}

const VERSIONS: [Version; 40] = {
    use Version::*;
    [
        V01, V02, V03, V04, V05, V06, V07, V08, V09, V10, V11, V12, V13, V14, V15, V16, V17, V18,
        V19, V20, V21, V22, V23, V24, V25, V26, V27, V28, V29, V30, V31, V32, V33, V34, V35, V36,
        V37, V38, V39, V40,
    ]
};

impl Code {
    /// Encodes `text`. Version, mask and roles come from the generated code.
    pub fn encode(text: &str, options: &EncodeOptions) -> Result<Code> {
        if text.is_empty() {
            return Err(Error::InvalidOption("text must not be empty"));
        }
        let version = |v: u8| match v {
            1..=40 => Ok(VERSIONS[v as usize - 1]),
            _ => Err(Error::InvalidOption("version must be 1..=40")),
        };
        let mut builder = QRBuilder::new(text.as_bytes());
        builder.ecl(match options.ec_level {
            EcLevel::L => ECL::L,
            EcLevel::M => ECL::M,
            EcLevel::Q => ECL::Q,
            EcLevel::H => ECL::H,
        });
        if let Some(v) = options.version {
            builder.version(version(v)?);
        }
        let build = |b: &QRBuilder| {
            b.build().map_err(|e| match e {
                QRCodeError::EncodedData | QRCodeError::SpecifiedVersion => Error::DataTooLong,
            })
        };
        let mut qr = build(&builder)?;
        if let (None, Some(min)) = (options.version, options.min_version) {
            let min_version = version(min)?;
            if qr.size < 17 + 4 * min as usize {
                builder.version(min_version);
                qr = build(&builder)?;
            }
        }
        let mask = qr
            .mask
            .ok_or_else(|| Error::Encode("encoder did not report its mask".into()))?;
        let size = qr.size;
        let modules = &qr.data[..size * size];
        Ok(Code {
            size,
            version: ((size - 17) / 4) as u8,
            ec_level: options.ec_level,
            mask: mask as u8,
            text: text.to_owned(),
            dark: modules.iter().map(|m| m.value()).collect(),
            // Anything that is not data is a function module, including the
            // separators fast_qr labels `Empty`.
            roles: modules
                .iter()
                .map(|m| match m.module_type() {
                    ModuleType::Data => ModuleRole::Data,
                    _ => ModuleRole::Function,
                })
                .collect(),
        })
    }

    /// Modules per side (17 + 4 × version).
    pub fn size(&self) -> usize {
        self.size
    }
    pub fn version(&self) -> u8 {
        self.version
    }
    pub fn ec_level(&self) -> EcLevel {
        self.ec_level
    }
    /// The mask pattern used, 0..=7.
    pub fn mask(&self) -> u8 {
        self.mask
    }
    /// The encoded text.
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
    pub fn role(&self, x: usize, y: usize) -> ModuleRole {
        self.roles[y * self.size + x]
    }
}
