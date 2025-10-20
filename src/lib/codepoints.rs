#![warn(missing_docs)]
//! This module provides code points (values) to describe video and image signal type characteristics.
//!
//! These values are defined in ITU-T H.273 (V4) "Coding-independent code points for video signal type identification". That is equivalent to ISO/IEC 23091-2 "Information technology - Coding independent code points - Part 2: Video".

use std::{fmt::Debug, u8};

#[derive(PartialEq, Eq)]
#[repr(u8)]
/// Video colour primaries.
///
/// ColourPrimaries indicates the chromaticity coordinates of the source colour primaries in terms of the CIE 1931 definition of x and y as specified by ISO/CIE 11664-1.
pub enum ColourPrimaries {
    /// For future use by ITU-T | ISO/IEC.
    Reserved = 0,

    /// Rec. ITU-R BT.709-6.
    ///
    /// This value is also applicable to colour primaries specified in:
    ///  - Rec. ITU-R BT.1361-0 conventional colour gamut system and extended colour gamut system (historical)
    ///  - IEC 61966-2-1 sRGB or sYCC
    ///  - IEC 61966-2-4
    ///  - SMPTE RP 177 Annex B
    Bt709_6 = 1,

    /// Image characteristics are unknown or are determined by the application.
    Unspecified = 2,

    // 3 is reserved for future use by ITU-T | ISO/IEC.
    // We map that back to 0
    /// Rec. ITU-R BT.470-6 System M (historical).
    ///
    /// This value is also applicable to colour primaries specified in:
    /// - United States National Television System Committee 1953 Recommendation for transmission standards for color television
    /// - United States Federal Communications Commission (2003) Title 47 Code of Federal Regulations 73.682 (a) (20)
    Bt470_6M = 4,

    /// Rec. ITU-R BT.470-6 System B, G (historical).
    ///
    /// This value is also applicable to colour primaries specified in:
    /// - Rec. ITU-R BT.601-7 625
    /// - Rec. ITU-R BT.1358-0 625 (historical)
    /// - Rec. ITU-R BT.1700-0 625 PAL and 625 SECAM
    Bt470_6BG = 5,

    /// Rec. ITU-R BT.601-7 525.
    ///
    /// This value is also applicable to colour primaries specified in:
    /// - Rec. ITU-R BT.1358-1 525 or 625 (historical)
    /// - Rec. ITU-R BT.1700-0 NTSC
    /// - SMPTE ST 170
    ///
    /// Note that this value is functionally the same as the value 7 (SmpteSt240)
    Bt601_7 = 6,

    /// SMTPE ST 240
    ///
    /// Note that this value is functionally the same as the value 6 (Bt601_7).
    SmpteSt240 = 7,

    /// Generic film (colour filters using Illuminant C)
    GenericFilm = 8,

    /// Rec. ITU-R BT.2020-2 or Rec. ITU-R BT.2100-2.
    Bt2020_2 = 9,

    /// SMPTE ST 428-1
    ///
    /// (CIE 1931 XYZ as in ISO/CIE 11664-1)
    SmpteSt428_1 = 10,

    /// SMPTE RP 431-2
    SmpteRp431_2 = 11,

    /// SMPTE EG 432-1
    SmpteEg423_1 = 12,

    // Values 13-21 are reserved for future use by ITU-T | ISO/IEC
    // We map those back to zero
    /// Colour primary 22.
    ///
    /// This is included in the standard, but there is no corresponding industry specification identified.
    ColourPrimary22 = 22,
    // Values 23-255 are reserved for future use by ITU-T | ISO/IEC
    // We map those back to zero
}

impl From<u8> for ColourPrimaries {
    fn from(value: u8) -> Self {
        match value {
            0u8 => ColourPrimaries::Reserved,
            1u8 => ColourPrimaries::Bt709_6,
            2u8 => ColourPrimaries::Unspecified,
            3u8 => ColourPrimaries::Reserved,
            4u8 => ColourPrimaries::Bt470_6M,
            5u8 => ColourPrimaries::Bt470_6BG,
            6u8 => ColourPrimaries::Bt601_7,
            7u8 => ColourPrimaries::SmpteSt240,
            8u8 => ColourPrimaries::GenericFilm,
            9u8 => ColourPrimaries::Bt2020_2,
            10u8 => ColourPrimaries::SmpteSt428_1,
            11u8 => ColourPrimaries::SmpteRp431_2,
            12u8 => ColourPrimaries::SmpteEg423_1,
            13u8..=21u8 => ColourPrimaries::Reserved,
            22u8 => ColourPrimaries::ColourPrimary22,
            23u8..=u8::MAX => ColourPrimaries::Reserved,
        }
    }
}

impl Debug for ColourPrimaries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reserved => write!(f, "Reserved"),
            Self::Bt709_6 => write!(f, "ITU-R BT.709-6"),
            Self::Unspecified => write!(f, "Unspecified"),
            Self::Bt470_6M => write!(f, "ITU-R BT.470-6 System M"),
            Self::Bt470_6BG => write!(f, "ITU-R BT.470-6 System B, G"),
            Self::Bt601_7 => write!(f, "ITU-R BT.601-7 525"),
            Self::SmpteSt240 => write!(f, "SMPTE ST 240"),
            Self::GenericFilm => write!(f, "Generic film"),
            Self::Bt2020_2 => write!(f, "ITU-R BT.2020-2"),
            Self::SmpteSt428_1 => write!(f, "SMPTE ST 428-1"),
            Self::SmpteRp431_2 => write!(f, "SMPTE RP 431-2"),
            Self::SmpteEg423_1 => write!(f, "SMPTE EG 423-1"),
            Self::ColourPrimary22 => write!(f, "Colour primary 22"),
        }
    }
}

#[derive(PartialEq, Eq)]
#[repr(u8)]
/// Transfer characteristics.
///
/// TransferCharacteristics either indicates the reference opto-electronic transfer characteristic function of the source
/// picture as a function of a source input linear optical intensity input L<sub>c</sub> with a nominal real-valued range of 0 to 1
/// or indicates the inverse of the reference electro-optical transfer characteristic function as a function of an output
/// linear optical intensity L<sub>o</sub> with a nominal real-valued range of 0 to 1.
pub enum TransferCharacteristics {
    /// Reserved for future use by ITU-T | ISO/IEC.
    Reserved = 0,

    /// Rec. ITU-R BT.709-6.
    ///
    /// This value is also applicable to transfer characteristics specified in Rec. ITU-R BT.1361-0 conventional colour gamut system (historical).
    ///
    /// This value is functionally the same as the values 6, 14 and 15.
    Bt709_6 = 1,

    /// Unspecified.
    ///
    /// Image characteristics are unknown or are determined by the application.
    Unspecified = 2,

    // 3 is reserved for future use by ITU-T | ISO/IEC. We'll map that back to 0.
    /// Rec. ITU-R BT.470-6 System M (historical).
    ///
    /// Assumed display gamma 2.2.
    ///
    /// This value is also applicable to transfer characteristics specified in:
    /// - United States National Television System Committee 1953 Recommendation for transmission standards for colour television
    /// - United States Federal Communications Commission Title 47 Code of Federal Regulations (2003) 73.682 (a) (20)
    /// - Rec. ITU-R BT.1700-0 625 PAL and 625 SECAM
    Bt470_6M = 4,

    /// Rec. ITU-R BT.470-6 System M (historical).
    ///
    /// Assumed display gamma 2.8
    Bt470_6BG = 5,
    // TODO: there are many more
}
