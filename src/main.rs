use bitstream_io::BitRead;
use bitstream_io::BitReader;
use byteorder::{BigEndian, ReadBytesExt};
use clap::Parser;
use std::io::Error;
use std::io::Seek;
use std::io::SeekFrom;
use std::ops::Div;
use std::{
    fs,
    io::{Cursor, Read},
};

const MB_WIDTH: u32 = 16;
const MB_HEIGHT: u32 = 16;

#[derive(Parser)]
struct Cli {
    /// The path to the file to read
    path: std::path::PathBuf,
}

fn main() {
    let args = Cli::parse();
    println!("path: {:?}", args.path);
    let data = fs::read(args.path).unwrap();
    let datalen: u64 = data.len().try_into().unwrap();
    let mut cursor = Cursor::new(data);
    while cursor.position() < datalen {
        let au_size = cursor.read_u32::<BigEndian>().unwrap();
        println!("au_size: {au_size}");
        let mut access_unit: Vec<u8> = vec![0; au_size as usize];
        cursor.read_exact(&mut access_unit).unwrap();
        parse_au(access_unit).unwrap();
    }
    println!(
        "pos: {}, size: {}, difference: {}",
        cursor.position(),
        datalen,
        cursor.position() - datalen
    );
}

fn parse_au(access_unit: Vec<u8>) -> Result<(), Error> {
    let au_size: u64 = access_unit.len() as u64;
    let mut cursor = Cursor::new(access_unit);
    let mut signature = vec![0; 4];
    cursor.read_exact(&mut signature).unwrap();
    println!("signature: {:?}", String::from_utf8(signature));
    loop {
        let pbu_size = cursor.read_u32::<BigEndian>().unwrap();
        let mut pbu: Vec<u8> = vec![0; pbu_size as usize];
        cursor.read_exact(&mut pbu).unwrap();
        parse_pbu(pbu)?;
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

#[derive(Debug, PartialEq, Eq)]
enum ChromaFormat {
    Mono = 0,
    HorizSubsample = 2,
    NoSubsample = 3,
    FourChannel = 4,
}

impl ChromaFormat {
    fn sub_width_c(&self) -> u32 {
        match self {
            ChromaFormat::Mono => 1,
            ChromaFormat::HorizSubsample => 2,
            ChromaFormat::NoSubsample => 1,
            ChromaFormat::FourChannel => 1,
        }
    }

    fn sub_height_c(&self) -> u32 {
        match self {
            ChromaFormat::Mono => 1,
            ChromaFormat::HorizSubsample => 1,
            ChromaFormat::NoSubsample => 1,
            ChromaFormat::FourChannel => 1,
        }
    }

    fn num_comps(&self) -> u8 {
        match self {
            ChromaFormat::Mono => 1,
            ChromaFormat::HorizSubsample => 3,
            ChromaFormat::NoSubsample => 3,
            ChromaFormat::FourChannel => 4,
        }
    }
}

impl From<u8> for ChromaFormat {
    fn from(value: u8) -> Self {
        match value {
            0u8 => ChromaFormat::Mono,
            2u8 => ChromaFormat::HorizSubsample,
            3u8 => ChromaFormat::NoSubsample,
            4u8 => ChromaFormat::FourChannel,
            _ => unimplemented!("APV chroma format of {} is not valid", value),
        }
    }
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

#[derive(Debug)]
struct FrameInfo {
    profile_idc: Profile,
    level_idc: u8,
    band_idc: u8,
    reserved_zero_5bits: u8,
    frame_width: u32,
    frame_height: u32,
    chroma_format_idc: ChromaFormat,
    bit_depth_minus8: u8,
    capture_time_distance: u8,
    reserved_zero_8bits: u8,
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

#[derive(Debug)]
struct TileInfo {
    tile_width_in_mbs: u32,
    tile_height_in_mbs: u32,
}

#[derive(Debug)]
struct FrameHeader {
    frame_info: FrameInfo,
    reserved_zero_8bits_1: u8,
    colour_description: Option<ColourDescription>,
    q_matrix: Option<QuantisationMatrix>,
    tile_info: TileInfo,
    reserved_zero_8bits_2: u8,
}

impl FrameHeader {
    fn get_num_tiles(&self) -> u32 {
        let tile_width = self.tile_info.tile_width_in_mbs * MB_WIDTH;
        let tile_height = self.tile_info.tile_height_in_mbs * MB_HEIGHT;
        let tile_cols = self.frame_info.frame_width.div_ceil(tile_width);
        let tile_rows = self.frame_info.frame_height.div_ceil(tile_height);
        tile_cols * tile_rows
    }

    fn get_num_components(&self) -> u8 {
        self.frame_info.chroma_format_idc.num_comps()
    }
}

fn parse_pbu(pbu: Vec<u8>) -> Result<(), Error> {
    let mut cursor = Cursor::new(pbu);
    let pbu_type: PbuType = cursor.read_u8().unwrap().into();
    let group_id = cursor.read_u16::<BigEndian>().unwrap();
    let reserved_zero_8bits = cursor.read_u8().unwrap();
    println!("pbu_header: pbu_type: {pbu_type:?}, group_id: {group_id}",);
    if reserved_zero_8bits != 0 {
        Error::new(
            std::io::ErrorKind::InvalidData,
            "PBU header reserved zero 8 bits not actually zero",
        );
    }
    match pbu_type {
        PbuType::PrimaryFrame => parse_frame(&mut cursor),
        PbuType::NonPrimaryFrame => todo!(),
        PbuType::PreviewFrame => todo!(),
        PbuType::DepthFrame => todo!(),
        PbuType::AlphaFrame => todo!(),
        PbuType::AccessUnitInformation => todo!(),
        PbuType::Metadata => parse_metadata(&mut cursor),
        PbuType::Filler => todo!(),
    }
}

fn parse_frame(cursor: &mut Cursor<Vec<u8>>) -> Result<(), Error> {
    let frame_header: FrameHeader = parse_frame_header(cursor)?;
    if frame_header.frame_info.reserved_zero_5bits != 0 {
        Error::new(
            std::io::ErrorKind::InvalidData,
            "header frame_info reserved bits zero 5 bits not actually zero",
        );
    }
    if frame_header.frame_info.reserved_zero_8bits != 0 {
        Error::new(
            std::io::ErrorKind::InvalidData,
            "header frame_info reserved bits zero 8 bits not actually zero",
        );
    }
    if frame_header.reserved_zero_8bits_1 != 0 {
        Error::new(
            std::io::ErrorKind::InvalidData,
            "header frame_info reserved bits zero 8 bits (second lot) not actually zero",
        );
    }
    if frame_header.reserved_zero_8bits_2 != 0 {
        Error::new(
            std::io::ErrorKind::InvalidData,
            "header frame_info reserved bits zero 8 bits (third lot) not actually zero",
        );
    }
    println!("frame_info: {:?}", frame_header.frame_info);
    let num_tiles = frame_header.get_num_tiles();
    println!("num_tiles: {num_tiles}");
    let num_components = frame_header.get_num_components();
    println!("num_components: {num_components}");
    for _ in 0..num_tiles {
        let tile_size = cursor.read_u32::<BigEndian>().unwrap();
        // println!("tile_size: {tile_size}");
        let initial_position = cursor.position();
        let tile_header = parse_tile_header(cursor, num_components);
        // println!("tile_header: {:?}", tile_header);

        for component_index in 0..num_components {
            let component_data_len = tile_header.tile_data_size[component_index as usize];
            let mut component_data: Vec<u8> = vec![0; component_data_len as usize];
            cursor.read_exact(&mut component_data).unwrap();
            parse_tile_data(
                &frame_header.tile_info,
                &frame_header.frame_info.chroma_format_idc,
                component_data,
                component_index,
            );
        }
        let remaining_bytes_in_tile = initial_position + tile_size as u64 - cursor.position();
        if remaining_bytes_in_tile != 0 {
            cursor
                .seek(SeekFrom::Current(remaining_bytes_in_tile as i64))
                .unwrap();
        }
    }
    // todo: filler
    Ok(())
}

fn parse_tile_data(
    tile_info: &TileInfo,
    chroma_format: &ChromaFormat,
    component_data: Vec<u8>,
    component_index: u8,
) {
    let sub_w = if component_index == 0 {
        1
    } else {
        chroma_format.sub_width_c()
    };
    let sub_h = if component_index == 0 {
        1
    } else {
        chroma_format.sub_height_c()
    };
    let block_w = MB_WIDTH.div(sub_w);
    let block_h = MB_HEIGHT.div(sub_h);
    let cursor = Cursor::new(component_data);
    let mut bitreader = BitReader::endian(cursor, bitstream_io::BigEndian);
    for _mb_row in 0..tile_info.tile_height_in_mbs {
        for _mb_col in 0..tile_info.tile_width_in_mbs {
            let k_param_dc = 5u8; // Why?
            let _k_param_ac = 0u8; // Why?
            let _prev_dc = 0;
            let _prev_dc_diff = 20;
            let _prev_1st_ac_level = 0;
            for _y in (0..block_h).step_by(8) {
                for _x in (0..block_w).step_by(8) {
                    let symbol = read_variable_length_code(&mut bitreader, k_param_dc);
                    // println!("symbol: {symbol}");
                    let sign_dc_coeff_diff = if symbol != 0 {
                        bitreader.read_bit().unwrap()
                    } else {
                        false
                    };
                    let dc_diff: i32 = if sign_dc_coeff_diff { -symbol } else { symbol };
                    let k_param_dc = if symbol > 0 {
                        (symbol >> 1).clamp(0, 5)
                    } else {
                        0
                    };
                    // println!("abs_dc_diff:{symbol}, dc_diff: {dc_diff}, kparam_dc: {k_param_dc}");
                    /*
                    TransCoeff[cIdx][xMb // subW + x][yMb // subH + y] = PrevDC + abs_dc_coeff_diff * (1 - 2*sign_dc_coeff_diff)
                    PrevDC = TransCoeff[cIdx][xMb // subW + x][yMb // subH + y]
                    PrevDcDiff = abs_dc_coeff_diff
                    ac_coeff_coding(xMb // subW + x, yMb // subH + y, log2(TrSize), log2(TrSize), cIdx)
                    */
                }
            }
        }
    }
}

fn read_variable_length_code(
    bitreader: &mut BitReader<Cursor<Vec<u8>>, bitstream_io::BigEndian>,
    k_param: u8,
) -> i32 {
    let mut k: u32 = k_param as u32;
    let mut symbol_value = 0i32;
    let parse_exp_golomb;
    if bitreader.read_bit().unwrap() {
        parse_exp_golomb = false;
    } else {
        if !bitreader.read_bit().unwrap() {
            symbol_value += 1 << k;
            parse_exp_golomb = false;
        } else {
            symbol_value += 2 << k;
            parse_exp_golomb = true;
        }
    }

    if parse_exp_golomb {
        loop {
            if bitreader.read_bit().unwrap() {
                break;
            } else {
                symbol_value += 1 << k;
                k += 1;
            }
        }
    }
    if k > 0 {
        symbol_value += bitreader.read_unsigned_var::<u32>(k).unwrap() as i32;
    }
    symbol_value
}

fn parse_frame_header(cursor: &mut Cursor<Vec<u8>>) -> Result<FrameHeader, Error> {
    let frame_info = parse_frame_info(cursor);
    let reserved_zero_8bits_1 = cursor.read_u8().unwrap();
    let mut bitreader = BitReader::endian(cursor, bitstream_io::BigEndian);
    let color_description_present_flag = bitreader.read_bit().unwrap();
    let colour_description = if color_description_present_flag {
        let color_primaries = bitreader.read::<8, u8>().unwrap();
        let transfer_characteristics = bitreader.read::<8, u8>().unwrap();
        let matrix_coefficients = bitreader.read::<8, u8>().unwrap();
        let full_range_flag = bitreader.read_bit().unwrap();
        Some(ColourDescription {
            color_primaries,
            transfer_characteristics,
            matrix_coefficients,
            full_range_flag,
        })
    } else {
        None
    };
    let use_q_matrix = bitreader.read_bit().unwrap();
    println!("use_q_matrix: {use_q_matrix}");
    let q_matrix = if use_q_matrix {
        let mut matrices = Vec::with_capacity(frame_info.chroma_format_idc.num_comps().into());
        for _i in 0..frame_info.chroma_format_idc.num_comps() {
            let mut matrix: [[u8; 8]; 8] = [[0u8; 8]; 8];
            for y in 0..8 {
                for x in 0..8 {
                    matrix[x][y] = bitreader.read::<8, u8>().unwrap();
                }
            }
            matrices.push(matrix);
        }
        Some(QuantisationMatrix { matrices })
    } else {
        None
    };
    let tile_info = parse_tile_info(&mut bitreader, &frame_info);
    let reserved_zero_8bits_2 = bitreader.read::<8, u8>().unwrap();
    bitreader.byte_align();
    Ok(FrameHeader {
        frame_info,
        reserved_zero_8bits_1,
        colour_description,
        q_matrix,
        tile_info,
        reserved_zero_8bits_2,
    })
}

fn parse_frame_info(cursor: &mut Cursor<Vec<u8>>) -> FrameInfo {
    let profile_idc: Profile = cursor.read_u8().unwrap().into();
    println!("profile level: {profile_idc:?}");
    let level_idc = cursor.read_u8().unwrap();
    println!("level: {}", (level_idc as f32) / 30.0);
    let temp = cursor.read_u8().unwrap();
    let band_idc = temp >> 5;
    let reserved_zero_5bits = temp & 0b11111;
    let frame_width = cursor.read_u24::<BigEndian>().unwrap();
    let frame_height = cursor.read_u24::<BigEndian>().unwrap();
    println!("frame_width: {frame_width}, frame_height: {frame_height}");
    let temp = cursor.read_u8().unwrap();
    let chroma_format_idc: ChromaFormat = (temp >> 4).into();
    let bit_depth_minus8 = temp & 0b1111;
    let capture_time_distance = cursor.read_u8().unwrap();
    let reserved_zero_8bits = cursor.read_u8().unwrap();
    FrameInfo {
        profile_idc,
        level_idc,
        band_idc,
        reserved_zero_5bits,
        frame_width,
        frame_height,
        chroma_format_idc,
        bit_depth_minus8,
        capture_time_distance,
        reserved_zero_8bits,
    }
}

fn parse_tile_info(
    bitreader: &mut BitReader<&mut Cursor<Vec<u8>>, bitstream_io::BigEndian>,
    frame_info: &FrameInfo,
) -> TileInfo {
    let tile_width_in_mbs = bitreader.read::<20, u32>().unwrap();
    let tile_height_in_mbs = bitreader.read::<20, u32>().unwrap();
    let tile_width = tile_width_in_mbs * MB_WIDTH;
    let tile_height = tile_height_in_mbs * MB_HEIGHT;
    let tile_cols = frame_info.frame_width.div_ceil(tile_width);
    let tile_rows = frame_info.frame_height.div_ceil(tile_height);
    let num_tiles: u32 = tile_cols * tile_rows;
    let tile_size_present_in_fh_flag = bitreader.read_bit().unwrap();
    if tile_size_present_in_fh_flag {
        // TODO: option for tile sizes vector or array
        for _ in 0..num_tiles {
            let _tile_size_in_fh = bitreader.read::<32, u32>().unwrap();
            // println!("tile_size_in_fh: {tile_size_in_fh}");
        }
    }
    TileInfo {
        tile_width_in_mbs,
        tile_height_in_mbs,
    }
}

#[derive(Debug)]
struct TileHeader {
    tile_header_size: u16,
    tile_index: u16,
    tile_data_size: Vec<u32>,
    tile_qp: Vec<u8>,
    reserved_zero_8bits: u8,
}

fn parse_tile_header(cursor: &mut Cursor<Vec<u8>>, num_components: u8) -> TileHeader {
    let initial_pos = cursor.position();
    let tile_header_size = cursor.read_u16::<BigEndian>().unwrap();
    let tile_index = cursor.read_u16::<BigEndian>().unwrap();
    let mut tile_data_size: Vec<u32> = vec![];
    for _ in 0..num_components {
        tile_data_size.push(cursor.read_u32::<BigEndian>().unwrap());
    }
    let mut tile_qp: Vec<u8> = vec![];
    for _ in 0..num_components {
        tile_qp.push(cursor.read_u8().unwrap());
    }
    let reserved_zero_8bits = cursor.read_u8().unwrap();
    // println!(
    //     "cursor position: {}, initial_position: {initial_pos}, tile_header_size: {tile_header_size}",
    //    cursor.position()
    //);
    assert!(cursor.position() == initial_pos + tile_header_size as u64);
    TileHeader {
        tile_header_size,
        tile_index,
        tile_data_size,
        tile_qp,
        reserved_zero_8bits,
    }
}

fn parse_metadata(cursor: &mut Cursor<Vec<u8>>) -> Result<(), Error> {
    let metadata_size = cursor.read_u32::<BigEndian>().unwrap();
    let metadata_end_position = cursor.position() + metadata_size as u64;
    loop {
        let mut payload_type = 0u32;
        loop {
            let f8 = cursor.read_u8().unwrap() as u32;
            payload_type += f8;
            if f8 != 0xff {
                break;
            }
        }
        let mut payload_size = 0u32;
        loop {
            let f8 = cursor.read_u8().unwrap() as u32;
            payload_size += f8;
            if f8 != 0xff {
                break;
            }
        }
        match payload_type {
            4 => {
                todo!()
            }
            5 => {
                todo!()
            }
            6 => {
                todo!()
            }
            10 => {
                todo!()
            }
            170 => {
                parse_metadata_user_defined(cursor, payload_size);
            }
            _ => {
                todo!()
            }
        };
        if cursor.position() >= metadata_end_position {
            break;
        }
    }
    Ok(())
    // TODO: handle filler
}

fn parse_metadata_user_defined(cursor: &mut Cursor<Vec<u8>>, payload_size: u32) {
    let mut uuid: Vec<u8> = vec![0; 16];
    cursor.read_exact(&mut uuid).unwrap();
    let mut user_defined_data_payload: Vec<u8> = vec![0; (payload_size - 16) as usize];
    cursor.read_exact(&mut user_defined_data_payload).unwrap();
    println!("user defined metadata: {uuid:02x?}, payload: {user_defined_data_payload:02x?}");
}
