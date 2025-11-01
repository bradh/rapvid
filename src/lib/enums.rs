use std::{fmt::Debug, u8};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Profile422_10 = 33,
    Profile422_12 = 44,
    Profile444_10 = 55,
    Profile444_12 = 66,
    Profile4444_10 = 77,
    Profile4444_12 = 88,
    Profile400_10 = 99,
}

impl From<u8> for Profile {
    fn from(value: u8) -> Self {
        match value {
            33u8 => Profile::Profile422_10,
            44u8 => Profile::Profile422_12,
            55u8 => Profile::Profile444_10,
            66u8 => Profile::Profile444_12,
            77u8 => Profile::Profile4444_10,
            88u8 => Profile::Profile4444_12,
            99u8 => Profile::Profile400_10,
            _ => unimplemented!("APV profile of {} is not valid", value),
        }
    }
}

impl Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Profile422_10 => write!(f, "422-10 (33)"),
            Self::Profile422_12 => write!(f, "422-12 (44)"),
            Self::Profile444_10 => write!(f, "444-10 (55)"),
            Self::Profile444_12 => write!(f, "444-12 (66)"),
            Self::Profile4444_10 => write!(f, "4444-10 (77)"),
            Self::Profile4444_12 => write!(f, "4444-12 (88)"),
            Self::Profile400_10 => write!(f, "400-10 (99)"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChromaFormat {
    Mono = 0,
    HorizSubsample = 2,
    NoSubsample = 3,
    FourChannel = 4,
}

impl ChromaFormat {
    pub fn num_comps(&self) -> u8 {
        match self {
            ChromaFormat::Mono => 1,
            ChromaFormat::HorizSubsample => 3,
            ChromaFormat::NoSubsample => 3,
            ChromaFormat::FourChannel => 4,
        }
    }
}

impl From<u64> for ChromaFormat {
    fn from(value: u64) -> Self {
        match value {
            0u64 => ChromaFormat::Mono,
            2u64 => ChromaFormat::HorizSubsample,
            3u64 => ChromaFormat::NoSubsample,
            4u64 => ChromaFormat::FourChannel,
            // TODO: we need to handle this
            _ => unimplemented!("APV chroma format of {} is not valid", value),
        }
    }
}

impl Debug for ChromaFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mono => write!(f, "4:0:0"),
            Self::HorizSubsample => write!(f, "4:2:2"),
            Self::NoSubsample => write!(f, "4:4:4"),
            Self::FourChannel => write!(f, "4:4:4:4"),
        }
    }
}
