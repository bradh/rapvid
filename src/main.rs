use bitstream_io::BitRead;
use bitstream_io::BitReader;
use byteorder::{BigEndian, ReadBytesExt};
use clap::Parser;
use std::cmp::max;
use std::cmp::min;
use std::fs::File;
use std::io::Error;
use std::io::Seek;
use std::io::SeekFrom;
use std::io::Write;
use std::{
    fs,
    io::{Cursor, Read},
};

const MB_WIDTH: u32 = 16;
const MB_HEIGHT: u32 = 16;
const TR_SIZE: u32 = 8;

/* We could move this to build.rs and generate at build time.

fn generate_scan_order(blk_width: i16, blk_height: i16) -> Vec<i16> {
    let mut pos = 0;
    let mut zig_zag_scan = vec![0i16; (blk_height * blk_width) as usize];
    pos += 1;
    for line in 1..(blk_width + blk_height + 1) {
        if line % 2 == 1 {
            let mut x = min(line, blk_width - 1);
            let mut y = max(0, line - (blk_width - 1));
            while x >= 0 && y < blk_height {
                zig_zag_scan[pos] = y * blk_width  + x;
                pos += 1;
                x -= 1;
                y += 1;
            }
        } else {
            let mut y = min(line, blk_height - 1);
            let mut x = max(0, line - (blk_height - 1));
            while y >= 0 && x < blk_width {
                zig_zag_scan[pos] = y * blk_width + x;
                pos += 1;
                x += 1;
                y -= 1;
            }
        }
    }
    println!("zigZagScan: {zig_zag_scan:?}");
    zig_zag_scan
}

fn generate_inverse_scan(forward_scan: Vec<i16>) -> Vec<i16> {
    let mut inverse_scan = vec![0i16; forward_scan.len()];
    for pos in 0..inverse_scan.len() {
        inverse_scan[forward_scan[pos] as usize] = pos as i16;
    }
    println!("inverse scan: {inverse_scan:?}");
    inverse_scan
}

 */
const SCAN_ORDER: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/*
const INVERSE_SCAN_ORDER: [u8; 64] = [
    0, 1, 5, 6, 14, 15, 27, 28, 2, 4, 7, 13, 16, 26, 29, 42, 3, 8, 12, 17, 25, 30, 41, 43, 9, 11,
    18, 24, 31, 40, 44, 53, 10, 19, 23, 32, 39, 45, 52, 54, 20, 22, 33, 38, 46, 51, 55, 60, 21, 34,
    37, 47, 50, 56, 59, 61, 35, 36, 48, 49, 57, 58, 62, 63,
];
*/

const LEVEL_SCALE: [u8; 6] = [40, 45, 51, 57, 64, 71];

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

    fn mb_width_c(&self) -> u32 {
        MB_WIDTH / self.sub_width_c()
    }

    fn mb_height_c(&self) -> u32 {
        MB_HEIGHT / self.sub_height_c()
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

impl FrameInfo {
    fn get_frame_width_in_samples_y(&self) -> u32 {
        self.frame_width
    }

    fn get_frame_height_in_samples_y(&self) -> u32 {
        self.frame_height
    }

    fn get_frame_width_in_mbs_y(&self) -> u32 {
        (self.get_frame_width_in_samples_y() + MB_WIDTH - 1) / MB_WIDTH
    }

    fn get_frame_height_in_mbs_y(&self) -> u32 {
        (self.get_frame_height_in_samples_y() + MB_HEIGHT - 1) / MB_HEIGHT
    }

    fn get_frame_width_in_samples_c(&self) -> u32 {
        self.get_frame_width_in_samples_y() / self.chroma_format_idc.sub_width_c()
    }

    fn get_frame_height_in_samples_c(&self) -> u32 {
        self.get_frame_height_in_samples_y() / self.chroma_format_idc.sub_height_c()
    }

    fn get_frame_size_in_mbs_y(&self) -> u32 {
        self.get_frame_width_in_mbs_y() * self.get_frame_height_in_mbs_y()
    }

    fn get_frame_size_im_sample_y(&self) -> u32 {
        self.get_frame_width_in_samples_y() * self.get_frame_height_in_samples_y()
    }

    fn get_bit_depth(&self) -> u8 {
        self.bit_depth_minus8 + 8
    }

    fn get_qp_bd_offset(&self) -> u8 {
        self.bit_depth_minus8 * 6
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

#[derive(Debug)]
struct FrameHeader {
    frame_info: FrameInfo,
    reserved_zero_8bits_1: u8,
    colour_description: Option<ColourDescription>,
    q_matrix: QuantisationMatrix,
    tile_info: TileInfo,
    reserved_zero_8bits_2: u8,
}

impl FrameHeader {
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
    println!("\tframe_info: {:?}", frame_header.frame_info);
    println!("\tnum_tiles: {:?}", frame_header.tile_info.num_tiles);
    let num_components = frame_header.get_num_components();
    println!("\tnum_components: {num_components}");
    let mut trans_coeff = vec![
        vec![
            vec![0i16; frame_header.frame_info.frame_height as usize];
            frame_header.frame_info.frame_width as usize
        ];
        num_components as usize
    ];
    // TODO: fix this
    assert!(frame_header.tile_info.num_tiles == 1);
    let tile_index = 0;
    // for tile_index in 0..frame_header.tile_info.num_tiles {
    let tile_size = cursor.read_u32::<BigEndian>().unwrap();
    // println!("tile_size: {tile_size}");
    let initial_position = cursor.position();
    let tile_header = parse_tile_header(cursor, num_components);
    println!("tile_header: {:?}", tile_header);

    for component_index in 0..num_components {
        let component_data_len = tile_header.tile_data_size[component_index as usize];
        let mut component_data: Vec<u8> = vec![0; component_data_len as usize];
        cursor.read_exact(&mut component_data).unwrap();
        parse_tile_data(
            &frame_header.frame_info,
            &frame_header.tile_info,
            component_data,
            tile_index,
            component_index,
            &frame_header.q_matrix,
            &tile_header,
            &mut trans_coeff,
        );
    }
    let remaining_bytes_in_tile = initial_position + tile_size as u64 - cursor.position();
    if remaining_bytes_in_tile != 0 {
        cursor
            .seek(SeekFrom::Current(remaining_bytes_in_tile as i64))
            .unwrap();
    }
    // }
    // todo: filler
    let mut result_luma = vec![
        0u16;
        (frame_header.frame_info.get_frame_height_in_samples_y() * frame_header.frame_info.get_frame_width_in_samples_y())
            as usize
    ];
    for y_mb in
        (0..frame_header.frame_info.get_frame_height_in_samples_y()).step_by(MB_HEIGHT as usize)
    {
        for x_mb in
            (0..frame_header.frame_info.get_frame_width_in_samples_y()).step_by(MB_WIDTH as usize)
        {
            // process luma macroblock
            // let num_blk_x = MB_WIDTH / TR_SIZE;
            // let num_blk_y = MB_HEIGHT / TR_SIZE;
            let bd_shift = frame_header.frame_info.get_bit_depth() - 2;
            // println!("bd_shift: {bd_shift}");
            let qp = tile_header.tile_qp[0 as usize];
            for y_blk in (0..MB_HEIGHT).step_by(TR_SIZE as usize) {
                let y_blk_y = (y_mb + y_blk) as usize;
                // println!("y_mb: {y_mb}, x_mb: {x_mb}, num_blk_y: {num_blk_y}, y_blk: {y_blk}, y_blk_y: {y_blk_y}");
                for x_blk in (0..MB_WIDTH).step_by(TR_SIZE as usize) {
                    let x_blk_y = (x_mb + x_blk) as usize;
                    // scale transform coefficients per RFC section 6.3.1
                    let mut scaled_trans_coeff =
                        vec![vec![0i16; TR_SIZE as usize]; TR_SIZE as usize];
                    for y in 0..TR_SIZE {
                        for x in 0..TR_SIZE {
                            scaled_trans_coeff[x as usize][y as usize] =
                                (((trans_coeff[0][x_blk_y + x as usize][y_blk_y + y as usize]
                                    as i32
                                    * frame_header.q_matrix.matrices[0][x as usize][y as usize]
                                        as i32
                                    * LEVEL_SCALE[(qp % 6) as usize] as i32)
                                    << (qp / 6))
                                    + (1 << (bd_shift - 1))
                                    >> bd_shift) as i16;
                            /*
                            println!(
                                "scaled trans coeff for [{x},{y}] = {:?}, coef: {:?}",
                                scaled_trans_coeff[x as usize][y as usize],
                                trans_coeff[0][x_blk_y + x as usize][y_blk_y + y as usize]
                            );
                            */
                        }
                    }

                    // reconstruct samples
                    let mut e = vec![vec![0i32; TR_SIZE as usize]; TR_SIZE as usize];
                    for x in 0..TR_SIZE {
                        transform_6_3_2_2(&scaled_trans_coeff[x as usize], &mut e[x as usize]);
                    }
                    let mut g = vec![vec![0i16; TR_SIZE as usize]; TR_SIZE as usize];
                    for x in 0..TR_SIZE {
                        for y in 0..TR_SIZE {
                            g[x as usize][y as usize] =
                                ((e[x as usize][y as usize] + 64) >> 7) as i16;
                            /*
                            println!(
                                "g[{x},{y}] = {:?}, e: {:?}",
                                g[x as usize][y as usize], e[x as usize][y as usize]
                            );
                            */
                        }
                    }
                    let mut r = vec![vec![0i32; TR_SIZE as usize]; TR_SIZE as usize];
                    for y in 0..TR_SIZE as usize {
                        let mut in_row = vec![0i16; TR_SIZE as usize];
                        let mut out_row = vec![0i32; TR_SIZE as usize];
                        for x in 0..TR_SIZE {
                            in_row[x as usize] = g[x as usize][y];
                        }
                        transform_6_3_2_2(&in_row, &mut out_row);
                        for x in 0..TR_SIZE {
                            r[x as usize][y] = out_row[x as usize];
                        }
                    }
                    let bd_shift = 20 - frame_header.frame_info.get_bit_depth();
                    let offset = 1 << (bd_shift - 1) as i16;
                    for x in 0..TR_SIZE {
                        for y in 0..TR_SIZE {
                            // println!("prior r[{x},{y}] = {:?}", r[x as usize][y as usize]);
                            r[x as usize][y as usize] =
                                ((r[x as usize][y as usize] + offset) >> bd_shift) + offset;
                            // println!("post r[{x},{y}] = {:?}", r[x as usize][y as usize]);
                        }
                    }
                    for x in 0..TR_SIZE as usize {
                        for y in 0..TR_SIZE as usize {
                            let luma_x = x_blk_y + x;
                            let luma_y = y_blk_y + y;
                            let luma_idx =
                                luma_y * frame_header.frame_info.get_frame_width_in_samples_y() as usize + luma_x;
                            // println!("luma_index: {luma_idx}, luma_x: {luma_x}, luma_y: {luma_y}");
                            result_luma[luma_idx] = r[x as usize][y as usize] as u16;
                        }
                    }
                }
            }
        }
    }
    let mut f = File::create("out.yuv").expect("Unable to create file");
    for i in result_luma {
        f.write(&i.to_le_bytes())?;
    }
    Ok(())
}

const TR_MATRIX: [[i32; 8]; 8] = [
    [64, 64, 64, 64, 64, 64, 64, 64],
    [89, 75, 50, 18, -18, -50, -75, -89],
    [84, 35, -35, -84, -84, -35, 35, 84],
    [75, -18, -89, -50, 50, 89, 18, -75],
    [64, -64, -64, 64, 64, -64, -64, 64],
    [50, -89, 18, 75, -75, -18, 89, -50],
    [35, -84, 84, -35, -35, 84, -84, 35],
    [18, -50, 75, -89, 89, -75, 50, -18],
];

fn transform_6_3_2_2(x: &Vec<i16>, y: &mut Vec<i32>) {
    for i in 0..TR_SIZE as usize {
        y[i] = 0;
        for j in 0..TR_SIZE as usize {
            y[i] += TR_MATRIX[j][i] * x[j] as i32;
        }
    }
}

struct ParseState {
    prev_dc: i32,
    prev_dc_diff: i32,
    prev_1st_ac_level: i32,
}

impl ParseState {
    fn new() -> ParseState {
        ParseState {
            prev_dc: 0,
            prev_dc_diff: 20,
            prev_1st_ac_level: 0,
        }
    }
}
fn parse_tile_data(
    frame_info: &FrameInfo,
    tile_info: &TileInfo,
    component_data: Vec<u8>,
    tile_index: u32,
    component_index: u8,
    q_matrix: &QuantisationMatrix,
    tile_header: &TileHeader,
    mut trans_coeff: &mut Vec<Vec<Vec<i16>>>,
) {
    let column_index = (tile_index % tile_info.tile_cols) as usize;
    let x0 = tile_info.col_starts.get(column_index).unwrap();
    let row_index = (tile_index / tile_info.tile_cols) as usize;
    let y0 = tile_info.row_starts.get(row_index).unwrap();
    let num_mb_cols_in_tile = (tile_info
        .col_starts
        .get((tile_index % tile_info.tile_cols + 1) as usize)
        .unwrap()
        - tile_info
            .col_starts
            .get((tile_index / tile_info.tile_cols) as usize)
            .unwrap())
        / MB_WIDTH;
    let num_mb_rows_in_tile = (tile_info
        .row_starts
        .get((tile_index / tile_info.tile_cols + 1) as usize)
        .unwrap()
        - tile_info
            .row_starts
            .get((tile_index / tile_info.tile_rows) as usize)
            .unwrap())
        / MB_HEIGHT;
    let num_mbs_in_tile = num_mb_cols_in_tile * num_mb_rows_in_tile;
    let cursor = Cursor::new(component_data);
    let mut bitreader = BitReader::endian(cursor, bitstream_io::BigEndian);
    let mut parse_state = ParseState::new();
    for i in 0..num_mbs_in_tile {
        let x_mb = x0 + ((i % num_mb_cols_in_tile) * MB_WIDTH);
        let y_mb = y0 + ((i / num_mb_cols_in_tile) * MB_HEIGHT);
        macroblock_layer(
            x_mb,
            y_mb,
            &frame_info.chroma_format_idc,
            component_index,
            &mut bitreader,
            &mut parse_state,
            frame_info,
            q_matrix,
            tile_header,
            &mut trans_coeff,
        );
    }
}

fn macroblock_layer(
    x_mb: u32,
    y_mb: u32,
    chroma_format: &ChromaFormat,
    component_index: u8,
    bitreader: &mut BitReader<Cursor<Vec<u8>>, bitstream_io::BigEndian>,
    parse_state: &mut ParseState,
    frame_info: &FrameInfo,
    q_matrix: &QuantisationMatrix,
    tile_header: &TileHeader,
    trans_coeff: &mut Vec<Vec<Vec<i16>>>,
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
    let blk_width = if component_index == 0 {
        MB_WIDTH
    } else {
        chroma_format.mb_width_c()
    };
    let blk_height = if component_index == 0 {
        MB_HEIGHT
    } else {
        chroma_format.mb_height_c()
    };
    let bd_shift = frame_info.get_bit_depth() - 2;
    // println!("bd_shift: {bd_shift}");
    let qp = tile_header.tile_qp[component_index as usize];
    // println!("qp: {qp}, q_matrix: {:?}, level_scale: {:?}, product: {:?}", q_matrix.matrices[0][0][0], level_scale[0], q_matrix.matrices[0][0][0] as i32 * level_scale[0] as i32);
    for y in (0..blk_height).step_by(TR_SIZE as usize) {
        for x in (0..blk_width).step_by(TR_SIZE as usize) {
            let abs_dc_coeff_diff = read_variable_length_code(
                bitreader,
                clip(0u8, 5u8, (parse_state.prev_dc_diff >> 1) as u8),
            );
            // println!("abs_dc_coeff_diff: {abs_dc_coeff_diff}");
            let sign_dc_coeff_diff = if abs_dc_coeff_diff != 0 {
                bitreader.read_bit().unwrap()
            } else {
                false
            };
            let dc = if sign_dc_coeff_diff {
                parse_state.prev_dc - abs_dc_coeff_diff
            } else {
                parse_state.prev_dc + abs_dc_coeff_diff
            };
            // println!("dc: {dc:?}");
            // let scaled_dc = (((dc * q_matrix.matrices[component_index as usize][0][0] as i32 * level_scale[(qp % 6) as usize] as i32) << (qp / 6)) + (1 << (bd_shift - 1)) >> bd_shift) as i16;
            // println!("scaled_dc: {scaled_dc}");
            trans_coeff[component_index as usize][(x_mb / sub_w + x) as usize]
                [(y_mb / sub_h + y) as usize] = dc as i16;
            // println!("{component_index}, X: {:?}, Y: {:?}, dc={dc}", (x_mb / sub_w + x), (y_mb / sub_h + y));
            parse_state.prev_dc = dc;
            parse_state.prev_dc_diff = abs_dc_coeff_diff;
            ac_coeff_coding(
                x_mb / sub_w + x,
                y_mb / sub_h + y,
                component_index,
                bitreader,
                parse_state,
                bd_shift,
                q_matrix,
                qp,
                trans_coeff,
            );
        }
    }
}

fn ac_coeff_coding(
    x0: u32,
    y0: u32,
    component_index: u8,
    bitreader: &mut BitReader<Cursor<Vec<u8>>, bitstream_io::BigEndian>,
    parse_state: &mut ParseState,
    bd_shift: u8,
    q_matrix: &QuantisationMatrix,
    qp: u8,
    trans_coeff: &mut Vec<Vec<Vec<i16>>>,
) {
    let mut scan_pos = 1;
    let mut first_ac = true;
    let mut prev_level = parse_state.prev_1st_ac_level;
    let mut prev_run = 0i32;
    while scan_pos < (1 << 6) {
        let coeff_zero_run = read_variable_length_code(bitreader, clip(0, 2, prev_run >> 2) as u8);
        // println!("coeff_zero_run: {coeff_zero_run:?}");
        for _ in 0..coeff_zero_run {
            let blk_pos = SCAN_ORDER[scan_pos];
            let x_c = (blk_pos & 7) as u32;
            let y_c = (blk_pos >> 3) as u32;
            // println!("x0 + x_c: {:?}, y0 + y_c: {:?}, level: 0", x0 + x_c, y0 + y_c);
            trans_coeff[component_index as usize][(x0 + x_c) as usize][(y0 + y_c) as usize] = 0;
            // println!("scaled_level for pixel {:?}: 0", y_c * TR_SIZE + x_c);
            scan_pos += 1;
        }
        prev_run = coeff_zero_run;
        if scan_pos < (1 << 6) {
            let abs_ac_coeff_minus_1 =
                read_variable_length_code(bitreader, clip(0, 4, prev_level >> 2) as u8);
            let sign_ac_coeff = bitreader.read_bit().unwrap();
            let level = if sign_ac_coeff {
                -1 * (abs_ac_coeff_minus_1 + 1)
            } else {
                abs_ac_coeff_minus_1 + 1
            };
            // println!("level: {level}");
            let blk_pos = SCAN_ORDER[scan_pos];
            let x_c = (blk_pos & 7) as u32;
            let y_c = (blk_pos >> 3) as u32;
            trans_coeff[component_index as usize][(x0 + x_c) as usize][(y0 + y_c) as usize] =
                level as i16;
            // println!("x0 + x_c: {:?}, y0 + y_c: {:?}, level: {level}", x0 + x_c, y0 + y_c);
            let scaled_level = ((level
                * q_matrix.matrices[component_index as usize][x_c as usize][y_c as usize] as i32
                * LEVEL_SCALE[(qp % 6) as usize] as i32)
                << (qp / 6))
                + (1 << (bd_shift - 1))
                >> bd_shift;
            /*
            println!(
                "scaled_level for pixel {:?}: {scaled_level}",
                y_c * TR_SIZE + x_c
            );
            */
            scan_pos += 1;
            prev_level = abs_ac_coeff_minus_1 + 1;
            if first_ac {
                first_ac = false;
                parse_state.prev_1st_ac_level = prev_level;
            }
        }
    }
}

fn clip<T: Ord>(lower_bound: T, upper_bound: T, value: T) -> T {
    max(lower_bound, min::<T>(value, upper_bound))
}

fn read_variable_length_code(
    bitreader: &mut BitReader<Cursor<Vec<u8>>, bitstream_io::BigEndian>,
    k_param: u8,
) -> i32 {
    let mut k: u32 = k_param as u32;
    let mut symbol_value = 0i32;
    let mut parse_exp_golomb: bool = true;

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
    println!("\tuse_q_matrix: {use_q_matrix}");
    let mut matrices = Vec::with_capacity(frame_info.chroma_format_idc.num_comps().into());
    for _i in 0..frame_info.chroma_format_idc.num_comps() {
        let mut matrix: [[u8; 8]; 8] = [[0u8; 8]; 8];
        for y in 0..8 {
            for x in 0..8 {
                if use_q_matrix {
                    matrix[x][y] = bitreader.read::<8, u8>().unwrap();
                } else {
                    matrix[x][y] = 16u8;
                }
            }
        }
        matrices.push(matrix);
    }
    let q_matrix = QuantisationMatrix { matrices };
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
    println!("\tprofile level: {profile_idc:?}");
    let level_idc = cursor.read_u8().unwrap();
    println!("\tlevel: {}", (level_idc as f32) / 30.0);
    let temp = cursor.read_u8().unwrap();
    let band_idc = temp >> 5;
    let reserved_zero_5bits = temp & 0b11111;
    let frame_width = cursor.read_u24::<BigEndian>().unwrap();
    let frame_height = cursor.read_u24::<BigEndian>().unwrap();
    println!("\tframe_width: {frame_width}, frame_height: {frame_height}");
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
    let mut start_mb = 0;
    let mut i = 0;
    let mut col_starts = vec![];
    while start_mb < frame_info.get_frame_width_in_mbs_y() {
        col_starts.push(start_mb * MB_WIDTH);
        start_mb += tile_width_in_mbs;
        i += 1;
    }
    col_starts.push(frame_info.get_frame_width_in_mbs_y() * MB_WIDTH);
    let tile_cols = i;
    i = 0;
    start_mb = 0;
    let mut row_starts = vec![];
    while start_mb < frame_info.get_frame_height_in_mbs_y() {
        row_starts.push(start_mb * MB_HEIGHT);
        start_mb += tile_width_in_mbs;
        i += 1;
    }
    row_starts.push(frame_info.get_frame_height_in_mbs_y() * MB_HEIGHT);
    let tile_rows = i;
    let num_tiles: u32 = tile_cols * tile_rows;
    let tile_size_present_in_fh_flag = bitreader.read_bit().unwrap();
    if tile_size_present_in_fh_flag {
        // TODO: option for tile sizes vector or array
        for _ in 0..num_tiles {
            let _tile_size_in_fh = bitreader.read::<32, u32>().unwrap();
            // println!("tile_size_in_fh: {tile_size_in_fh}");
        }
    }
    let tile_info = TileInfo {
        tile_width_in_mbs,
        tile_height_in_mbs,
        num_tiles,
        col_starts,
        tile_cols,
        row_starts,
        tile_rows,
    };
    println!("\ttile_info: {tile_info:?}");
    tile_info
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
    println!("\tuser defined metadata: {uuid:02x?}, payload: {user_defined_data_payload:02x?}");
}
