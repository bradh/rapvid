use std::io::Read as _;

use av_data::pixel::{
    ColorPrimaries, FromPrimitive as _, MatrixCoefficients, TransferCharacteristic, YUVRange,
};
use bitter::{BigEndianReader, BitReader as _};

use crate::enums::{ChromaFormat, Profile};

#[derive(Debug)]
pub struct ApvFrame {
    pub header: FrameHeader,
}

impl ApvFrame {
    pub fn parse_frame(
        cursor: &mut std::io::Cursor<&[u8]>,
        num_bytes: usize,
    ) -> Result<ApvFrame, std::io::Error> {
        let mut frame_data = Vec::with_capacity(num_bytes);
        cursor.read_to_end(&mut frame_data)?;
        let mut bits = BigEndianReader::new(&frame_data);
        let frame_header: FrameHeader = FrameHeader::parse_from(&mut bits)?;
        // TODO: rest
        // println!("frame_header: {frame_header:?}");
        Ok(ApvFrame {
            header: frame_header,
        })
    }
}

#[derive(Debug)]
pub struct FrameInfo {
    pub profile_idc: Profile,
    pub level_idc: u8,
    pub band_idc: u8,
    pub frame_width: u32,
    pub frame_height: u32,
    pub chroma_format_idc: ChromaFormat,
    pub bit_depth_minus8: u8,
    pub capture_time_distance: u8,
}

impl FrameInfo {
    pub fn parse_from(bits: &mut BigEndianReader) -> Result<FrameInfo, std::io::Error> {
        let profile_idc = bits
            .read_u8()
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read profile_idc for frame_info",
                )
            })?
            .into();
        let level_idc = bits.read_u8().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read level_idc for frame_info",
            )
        })?;
        let band_idc = bits.read_bits(3).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read band_idc for frame_info",
            )
        })? as u8;
        let reserved_zero_5bits = bits.read_bits(5).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read reserved_zero_5bits for frame_info",
            )
        })?;
        if reserved_zero_5bits != 0 {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Frame info reserved_zero_5bits not actually zero",
            );
        }
        let frame_width = bits.read_bits(24).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read frame_width for frame_info",
            )
        })? as u32;
        let frame_height = bits.read_bits(24).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read frame_height for frame_info",
            )
        })? as u32;
        let chroma_format_idc = bits
            .read_bits(4)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read chroma_format_idc for frame_info",
                )
            })?
            .into();
        let bit_depth_minus8 = bits.read_bits(4).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read bit_depth_minus8 for frame_info",
            )
        })? as u8;
        let capture_time_distance = bits.read_u8().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read capture_time_distance for frame_info",
            )
        })?;
        let reserved_zero_8bits = bits.read_u8().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read reserved_zero_8bits for frame_info",
            )
        })?;
        if reserved_zero_8bits != 0 {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Frame info reserved_zero_8bits not actually zero",
            );
        }
        Ok(Self {
            profile_idc,
            level_idc,
            band_idc,
            frame_width,
            frame_height,
            chroma_format_idc,
            bit_depth_minus8,
            capture_time_distance,
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct ColourDescription {
    pub color_primaries: ColorPrimaries,
    pub transfer_characteristics: TransferCharacteristic,
    pub matrix_coefficients: MatrixCoefficients,
    pub full_range_flag: YUVRange,
}

#[derive(Debug)]
pub struct QuantisationMatrix {
    pub matrices: Vec<[[u8; 8]; 8]>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct TileInfo {
    pub tile_width_in_mbs: u32,
    pub tile_height_in_mbs: u32,
    // TODO: tile size in frame header
}

impl TileInfo {
    pub fn parse_from(bits: &mut BigEndianReader) -> Result<TileInfo, std::io::Error> {
        let tile_width_in_mbs = bits.read_bits(20).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read tile_width_in_mbs for tile_info",
            )
        })? as u32;
        let tile_height_in_mbs = bits.read_bits(20).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read tile_height_in_mbs for tile_info",
            )
        })? as u32;
        Ok(Self {
            tile_width_in_mbs,
            tile_height_in_mbs,
        })
    }
}

fn byte_aligned(bits: &mut BigEndianReader) -> Result<(), std::io::Error> {
    while !bits.byte_aligned() {
        bits.read_bit().ok_or_else(|| {std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read bit to get byte alignment",
            )
        })?;
    }
    Ok(())
}

#[derive(Debug)]
pub struct FrameHeader {
    pub frame_info: FrameInfo,
    pub colour_description: Option<ColourDescription>,
    pub q_matrix: QuantisationMatrix,
    pub tile_info: TileInfo,
}

impl FrameHeader {
    pub fn parse_from(bits: &mut BigEndianReader) -> Result<FrameHeader, std::io::Error> {
        let frame_info = FrameInfo::parse_from(bits)?;
        let reserved_zero_8bits = bits.read_u8().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read reserved_zero_8bits for frame_header",
            )
        })?;
        if reserved_zero_8bits != 0 {
            // TODO: we are meant to ignore this entire PBU
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Frame header reserved_zero_8bits not actually zero",
            );
        }
        let color_description_present_flag = bits.read_bit().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read color_description_present_flag for frame_header",
            )
        })?;
        let colour_description = if color_description_present_flag {
            let color_primaries_u8 = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read color_primaries for frame_header",
                )
            })?;
            let color_primaries = ColorPrimaries::from_u8(color_primaries_u8).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not convert frame_header colour_primaries into a valid value",
                )
            })?;
            let transfer_characteristics_u8 = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read transfer_characteristics for frame_header",
                )
            })?;
            let transfer_characteristics = TransferCharacteristic::from_u8(
                transfer_characteristics_u8,
            )
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not convert frame_header transfer_characteristics into a valid value",
                )
            })?;
            let matrix_coefficients_u8 = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read matrix_coefficients for frame_header",
                )
            })?;
            let matrix_coefficients = MatrixCoefficients::from_u8(matrix_coefficients_u8)
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Could not convert frame_header matrix_coefficients into a valid value",
                    )
                })?;
            let full_range_flag_bool = bits.read_bit().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read full_range_flag for frame_header",
                )
            })?;
            let full_range_flag = match full_range_flag_bool {
                true => YUVRange::Full,
                false => YUVRange::Limited,
            };
            Some(ColourDescription {
                color_primaries,
                transfer_characteristics,
                matrix_coefficients,
                full_range_flag,
            })
        } else {
            None
        };
        let use_q_matrix = bits.read_bit().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read use_q_matrix flag for frame_header",
            )
        })?;
        let mut matrices = Vec::with_capacity(frame_info.chroma_format_idc.num_comps().into());
        for _i in 0..frame_info.chroma_format_idc.num_comps() {
            let mut matrix: [[u8; 8]; 8] = [[0u8; 8]; 8];
            for y in 0..8 {
                for x in 0..8 {
                    if use_q_matrix {
                        matrix[x][y] = bits.read_u8().ok_or_else(|| {std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Could not read quantization_matrix value at x: {x}, y: {y} for frame_header"))})?;
                    } else {
                        matrix[x][y] = 16u8;
                    }
                }
            }
            matrices.push(matrix);
        }
        let q_matrix = QuantisationMatrix { matrices };
        let tile_info = TileInfo::parse_from(bits)?;
        let reserved_zero_8bits = bits.read_u8().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Could not read reserved_zero_8bits (second set) for frame_header",
            )
        })?;
        if reserved_zero_8bits != 0 {
            // TODO: we are meant to ignore this entire PBU
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Frame header reserved_zero_8bits (second set) not actually zero",
            );
        }
        byte_aligned(bits)?;
        Ok(FrameHeader {
            frame_info,
            colour_description,
            q_matrix,
            tile_info,
        })
    }
}

#[derive(Debug)]
pub struct Metadata {}
