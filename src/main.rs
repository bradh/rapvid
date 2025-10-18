use std::io::Read;

use bitter::{BigEndianReader, BitReader};
use byteorder::{BigEndian, ReadBytesExt};
use clap::Parser;

#[derive(Parser)]
struct Cli {
    /// The path to the file to read
    path: std::path::PathBuf,
}

fn main() {
    let args = Cli::parse();
    // println!("path: {:?}", args.path);
    let data = std::fs::read(args.path).unwrap();
    parse_apv_codestream_data(data).unwrap();
}

fn parse_apv_codestream_data(data: Vec<u8>) -> Result<(), std::io::Error> {
    let datalen: u64 = data.len().try_into().unwrap();
    let mut cursor = std::io::Cursor::new(data);
    while cursor.position() < datalen {
        let au_size = cursor.read_u32::<BigEndian>()?;
        let mut access_unit: Vec<u8> = vec![0; au_size as usize];
        cursor.read_exact(&mut access_unit).unwrap();
        parse_au(&access_unit)?;
    }
    assert_eq!(cursor.position(), datalen);
    Ok(())
}

fn parse_au(access_unit: &[u8]) -> Result<(), std::io::Error> {
    let au_size: u64 = access_unit.len() as u64;
    let mut cursor = std::io::Cursor::new(access_unit);
    let mut signature = [0u8; 4];
    cursor.read_exact(&mut signature).unwrap();
    if signature != [b'a', b'P', b'v', b'1'] {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "APV access_unit did not start with expected signature, got {signature:?}",
        ));
    }
    loop {
        let pbu_size = cursor.read_u32::<BigEndian>()?;
        if pbu_size == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "APV access_unit contained prohibited pbu_size of 0",
            ));
        }
        let mut pbu: Vec<u8> = vec![0; pbu_size as usize];
        cursor.read_exact(&mut pbu).unwrap();
        // TODO: these could be run in parallel
        parse_pbu(&pbu)?;
        if cursor.position() >= au_size {
            break;
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
#[repr(u8)]
enum PbuType {
    PrimaryFrame = 1u8,
    NonPrimaryFrame = 2u8,
    PreviewFrame = 25u8,
    DepthFrame = 26u8,
    AlphaFrame = 27u8,
    AccessUnitInformation = 65u8,
    Metadata = 66u8,
    Filler = 67u8,
}

impl From<u8> for PbuType {
    fn from(value: u8) -> Self {
        match value {
            1u8 => PbuType::PrimaryFrame,
            2u8 => PbuType::NonPrimaryFrame,
            25u8 => PbuType::PreviewFrame,
            26u8 => PbuType::DepthFrame,
            27u8 => PbuType::AlphaFrame,
            65u8 => PbuType::AccessUnitInformation,
            66u8 => PbuType::Metadata,
            67u8 => PbuType::Filler,
            _ => unimplemented!("APV Primitive Bitstream Unit of {} is not valid", value),
        }
    }
}

fn parse_pbu(pbu: &[u8]) -> Result<(), std::io::Error> {
    let mut cursor = std::io::Cursor::new(pbu);
    let pbu_type: PbuType = cursor.read_u8()?.into();
    let _group_id = cursor.read_u16::<BigEndian>()?;
    let reserved_zero_8bits = cursor.read_u8()?;
    if reserved_zero_8bits != 0 {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "PBU header reserved_zero_8bits not actually zero",
        );
    }
    match pbu_type {
        PbuType::PrimaryFrame => parse_frame(&mut cursor, pbu.len()),
        PbuType::NonPrimaryFrame => todo!(),
        PbuType::PreviewFrame => todo!(),
        PbuType::DepthFrame => todo!(),
        PbuType::AlphaFrame => todo!(),
        PbuType::AccessUnitInformation => todo!(),
        PbuType::Metadata => parse_metadata(&mut cursor),
        PbuType::Filler => todo!(),
    }
}

fn parse_frame(
    cursor: &mut std::io::Cursor<&[u8]>,
    num_bytes: usize,
) -> Result<(), std::io::Error> {
    let mut frame_data = Vec::with_capacity(num_bytes);
    cursor.read_to_end(&mut frame_data)?;
    let mut bits = BigEndianReader::new(&frame_data);
    let frame_header: FrameHeader = FrameHeader::parse_from(&mut bits)?;
    // TODO: rest
    // println!("frame_header: {frame_header:?}");
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Profile {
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

#[derive(Debug, PartialEq, Eq)]
enum ChromaFormat {
    Mono = 0,
    HorizSubsample = 2,
    NoSubsample = 3,
    FourChannel = 4,
}

impl ChromaFormat {
    fn num_comps(&self) -> u8 {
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

#[derive(Debug)]
struct FrameInfo {
    profile_idc: Profile,
    level_idc: u8,
    band_idc: u8,
    frame_width: u32,
    frame_height: u32,
    chroma_format_idc: ChromaFormat,
    bit_depth_minus8: u8,
    capture_time_distance: u8,
}

impl FrameInfo {
    fn parse_from(bits: &mut BigEndianReader) -> Result<FrameInfo, std::io::Error> {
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

#[derive(Debug)]
struct ColourDescription {
    color_primaries: u8,
    transfer_characteristics: u8,
    matrix_coefficients: u8,
    full_range_flag: bool,
}

#[derive(Debug)]
struct QuantisationMatrix {
    matrices: Vec<[[u8; 8]; 8]>,
}

/*
#[derive(Debug)]
struct TileInfo {
    tile_width_in_mbs: u32,
    tile_height_in_mbs: u32,
    num_tiles: u32,
    col_starts: Vec<u32>,
    tile_cols: u32,
    row_starts: Vec<u32>,
    tile_rows: u32,
}
*/

#[derive(Debug)]
struct FrameHeader {
    frame_info: FrameInfo,
    _colour_description: Option<ColourDescription>,
    q_matrix: QuantisationMatrix,
    // tile_info: TileInfo,
}

impl FrameHeader {
    fn parse_from(bits: &mut BigEndianReader) -> Result<FrameHeader, std::io::Error> {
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
            let color_primaries = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read color_primaries for frame_header",
                )
            })?;
            let transfer_characteristics = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read transfer_characteristics for frame_header",
                )
            })?;
            let matrix_coefficients = bits.read_u8().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read matrix_coefficients for frame_header",
                )
            })?;
            let full_range_flag = bits.read_bit().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Could not read full_range_flag for frame_header",
                )
            })?;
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
        // TODO: parse tile info
        // TODO: parse reserved bits
        // TODO: byte alignment
        Ok(FrameHeader {
            frame_info,
            _colour_description: colour_description,
            q_matrix,
        })
    }
}

fn parse_metadata(cursor: &mut std::io::Cursor<&[u8]>) -> Result<(), std::io::Error> {
    let metadata_size = cursor.read_u32::<BigEndian>()?;
    let metadata_end_position = cursor.position() + metadata_size as u64;
    loop {
        let payload_type = read_extensible_uint(cursor)?;
        let payload_size = read_extensible_uint(cursor)?;
        // TODO: add these to some kind of vector of metadata
        match payload_type {
            4 => {
                parse_metadata_itu_t_35(cursor, payload_size)?;
            }
            5 => {
                parse_metadata_mdcv(cursor, payload_size)?;
            }
            6 => {
                parse_metadata_cll(cursor, payload_size)?;
            }
            10 => {
                parse_metadata_filler(cursor, payload_size)?;
            }
            170 => {
                parse_metadata_user_defined(cursor, payload_size)?;
            }
            _ => {
                parse_metadata_undefined(cursor, payload_size)?;
            }
        };
        if cursor.position() >= metadata_end_position {
            break;
        }
    }
    Ok(())
    // TODO: handle filler
}

fn read_extensible_uint(cursor: &mut std::io::Cursor<&[u8]>) -> Result<u32, std::io::Error> {
    let mut value = 0u32;
    loop {
        let ff_byte = cursor.read_u8()? as u32;
        value += ff_byte;
        if ff_byte != 0xff {
            break;
        }
    }
    Ok(value)
}

fn parse_metadata_itu_t_35(
    _cursor: &mut std::io::Cursor<&[u8]>,
    _payload_size: u32,
) -> Result<(), std::io::Error> {
    todo!("implement ITU-T35 metadata parsing")
}

fn parse_metadata_mdcv(
    _cursor: &mut std::io::Cursor<&[u8]>,
    _payload_size: u32,
) -> Result<(), std::io::Error> {
    todo!("implement mastering display color volume metadata parsing")
}

fn parse_metadata_cll(
    _cursor: &mut std::io::Cursor<&[u8]>,
    _payload_size: u32,
) -> Result<(), std::io::Error> {
    todo!("implement content light level metadata parsing")
}

fn parse_metadata_filler(
    _cursor: &mut std::io::Cursor<&[u8]>,
    _payload_size: u32,
) -> Result<(), std::io::Error> {
    todo!("implement filler metadata parsing")
}

// TODO: once we have the API sorted, this should return the uuid and payload
fn parse_metadata_user_defined(
    cursor: &mut std::io::Cursor<&[u8]>,
    payload_size: u32,
) -> Result<(), std::io::Error> {
    let mut uuid: Vec<u8> = vec![0; 16];
    cursor.read_exact(&mut uuid)?;
    let mut user_defined_data_payload: Vec<u8> = vec![0; (payload_size - 16) as usize];
    cursor.read_exact(&mut user_defined_data_payload)?;
    // println!("\tuser defined metadata: {uuid:02x?}, payload: {user_defined_data_payload:02x?}");
    Ok(())
}

fn parse_metadata_undefined(
    _cursor: &mut std::io::Cursor<&[u8]>,
    _payload_size: u32,
) -> Result<(), std::io::Error> {
    todo!("implement undefined metadata parsing")
}
