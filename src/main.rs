use bitstream_io::BitRead;
use bitstream_io::BitReader;
use byteorder::{BigEndian, ReadBytesExt};
use clap::Parser;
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
        parse_au(access_unit);
    }
    println!(
        "pos: {}, size: {}, difference: {}",
        cursor.position(),
        datalen,
        cursor.position() - datalen
    );
}

fn parse_au(access_unit: Vec<u8>) {
    let au_size: u64 = access_unit.len() as u64;
    let mut cursor = Cursor::new(access_unit);
    let mut signature = vec![0; 4];
    cursor.read_exact(&mut signature).unwrap();
    println!("signature: {:?}", String::from_utf8(signature));
    loop {
        let pbu_size = cursor.read_u32::<BigEndian>().unwrap();
        let mut pbu: Vec<u8> = vec![0; pbu_size as usize];
        cursor.read_exact(&mut pbu).unwrap();
        parse_pbu(pbu);
        if cursor.position() >= au_size {
            break;
        }
    }
}

fn parse_pbu(pbu: Vec<u8>) {
    let mut cursor = Cursor::new(pbu);
    let pbu_type = cursor.read_u8().unwrap();
    let group_id = cursor.read_u16::<BigEndian>().unwrap();
    let reserved_zero_8bits = cursor.read_u8().unwrap();
    println!(
        "pbu_header: pbu_type: {pbu_type}, group_id: {group_id}, reserved_zero_8bits: {reserved_zero_8bits}",
    );
    if reserved_zero_8bits != 0 {
        return;
    }
    match pbu_type {
        1 => parse_frame(&mut cursor),
        2 => todo!(),
        25 => todo!(),
        26 => todo!(),
        27 => todo!(),
        65 => todo!(),
        66 => parse_metadata(&mut cursor),
        67 => todo!(),
        _ => todo!(),
    };
}

struct FrameInfo {
    profile_idc: u8,
    level_idc: u8,
    band_idc: u8,
    reserved_zero_5bits: u8,
    frame_width: u32,
    frame_height: u32,
    chroma_format_idc: u8,
    bit_depth_minus8: u8,
    capture_time_distance: u8,
    reserved_zero_8bits: u8,
}

struct ColourDescription {
    color_primaries: u8,
    transfer_characteristics: u8,
    matrix_coefficients: u8,
    full_range_flag: bool,
}

struct QuantisationMatrix {}

struct TileInfo {
    tile_width_in_mbs: u32,
    tile_height_in_mbs: u32,
}

struct FrameHeader {
    frame_info: FrameInfo,
    reserved_zero_8bits_1: u8,
    colour_description: Option<ColourDescription>,
    q_matrix: Option<QuantisationMatrix>,
    tile_info: TileInfo,
    reserved_zero_8bits_2: u8,
}

fn parse_frame(cursor: &mut Cursor<Vec<u8>>) {
    let frame_header: FrameHeader = parse_frame_header(cursor);
    if frame_header.frame_info.reserved_zero_5bits != 0 {
        return;
    }
    if frame_header.frame_info.reserved_zero_8bits != 0 {
        return;
    }
    if frame_header.reserved_zero_8bits_1 != 0 {
        return;
    }
    if frame_header.reserved_zero_8bits_2 != 0 {
        return;
    }
    // todo; tiles
    // todo: filler
}

fn parse_frame_header(cursor: &mut Cursor<Vec<u8>>) -> FrameHeader {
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
        // TODO: quantization_matrix
        Some(QuantisationMatrix {})
    } else {
        None
    };
    let tile_info = parse_tile_info(&mut bitreader, &frame_info);
    let reserved_zero_8bits_2 = bitreader.read::<8, u8>().unwrap();
    bitreader.byte_align();
    FrameHeader {
        frame_info,
        reserved_zero_8bits_1,
        colour_description,
        q_matrix,
        tile_info,
        reserved_zero_8bits_2,
    }
}

fn parse_frame_info(cursor: &mut Cursor<Vec<u8>>) -> FrameInfo {
    let profile_idc = cursor.read_u8().unwrap();
    let level_idc = cursor.read_u8().unwrap();
    let temp = cursor.read_u8().unwrap();
    let band_idc = temp >> 5;
    let reserved_zero_5bits = temp & 0b11111;
    let frame_width = cursor.read_u24::<BigEndian>().unwrap();
    let frame_height = cursor.read_u24::<BigEndian>().unwrap();
    println!("frame_width: {frame_width}, frame_height: {frame_height}");
    let temp = cursor.read_u8().unwrap();
    let chroma_format_idc = temp >> 4;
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

fn parse_metadata(cursor: &mut Cursor<Vec<u8>>) {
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
    // TODO: handle filler
}

fn parse_metadata_user_defined(cursor: &mut Cursor<Vec<u8>>, payload_size: u32) {
    let mut uuid: Vec<u8> = vec![0; 16];
    cursor.read_exact(&mut uuid).unwrap();
    let mut user_defined_data_payload: Vec<u8> = vec![0; (payload_size - 16) as usize];
    cursor.read_exact(&mut user_defined_data_payload).unwrap();
    println!("user defined metadata: {uuid:02x?}, payload: {user_defined_data_payload:02x?}");
}
