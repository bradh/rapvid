use std::cmp::{max, min};
use std::io::Read;

use byteorder::{BigEndian, ReadBytesExt};
use clap::Parser;
use rapvid::{MB_HEIGHT, MB_WIDTH};
use rapvid::enums::ChromaFormat;
use rapvid::enums::Profile;
use rapvid::pbu::PrimitiveBitstreamUnit;
use rapvid::structs::ApvFrame;
use rapvid::structs::ColourDescription;

#[derive(Parser)]
struct Cli {
    /// The path to the file to read
    path: std::path::PathBuf,
}

struct ApvInfo {
    frame_width_min: u32,
    frame_width_max: u32,
    frame_height_min: u32,
    frame_height_max: u32,
    profiles: Vec<Profile>,
    level_idc_min: u8,
    level_idc_max: u8,
    bands: Vec<u8>,
    chroma_formats: Vec<ChromaFormat>,
    bit_depth_min: u8,
    bit_depth_max: u8,
    capture_time_distance_min: u8,
    capture_time_distance_max: u8,
    colour_descriptions: Vec<ColourDescription>,
    tile_width_in_mbs_min: u32,
    tile_width_in_mbs_max: u32,
    tile_height_in_mbs_min: u32,
    tile_height_in_mbs_max: u32,
    metadata_count: usize,
}

impl Default for ApvInfo {
    fn default() -> Self {
        Self {
            frame_width_min: u32::MAX,
            frame_width_max: u32::MIN,
            frame_height_min: u32::MAX,
            frame_height_max: u32::MIN,
            profiles: vec![],
            level_idc_min: u8::MAX,
            level_idc_max: u8::MIN,
            bands: vec![],
            chroma_formats: vec![],
            bit_depth_min: u8::MAX,
            bit_depth_max: u8::MIN,
            capture_time_distance_min: u8::MAX,
            capture_time_distance_max: u8::MIN,
            colour_descriptions: vec![],
            tile_width_in_mbs_min: u32::MAX,
            tile_width_in_mbs_max: u32::MIN,
            tile_height_in_mbs_min: u32::MAX,
            tile_height_in_mbs_max: u32::MIN,
            metadata_count: 0,
        }
    }
}

fn main() -> std::io::Result<()> {
    let args = Cli::parse();
    // println!("path: {:?}", args.path);
    println!(
        "Advanced Professional Video (APV) summary information for {:?}:",
        args.path
    );
    let data = std::fs::read(args.path)?;
    let mut apvinfo = ApvInfo::default();
    parse_apv_codestream_data(data, &mut apvinfo)?;
    print!("\t");
    if apvinfo.frame_width_min == apvinfo.frame_width_max {
        println!("frame width: {:?}", apvinfo.frame_width_max);
    } else {
        println!(
            "frame width variable: {:?} to {:?}",
            apvinfo.frame_width_min, apvinfo.frame_width_max
        );
    }
    print!("\t");
    if apvinfo.frame_height_min == apvinfo.frame_height_max {
        println!("frame height: {:?}", apvinfo.frame_height_max);
    } else {
        println!(
            "frame height variable: {:?} to {:?}",
            apvinfo.frame_height_min, apvinfo.frame_height_max
        );
    }
    print!("\t");
    if apvinfo.bit_depth_min == apvinfo.bit_depth_max {
        println!("bit depth: {:?}", apvinfo.bit_depth_max);
    } else {
        println!(
            "bit depth variable: {:?} to {:?}",
            apvinfo.bit_depth_min, apvinfo.bit_depth_max
        );
    }
    print!("\t");
    if apvinfo.profiles.len() == 1 {
        println!(
            "APV profile: {:?}",
            apvinfo.profiles.first().expect("must be one profile")
        );
    } else {
        println!("Multiple APV profiles: {:?}", apvinfo.profiles);
    }
    print!("\t");
    if apvinfo.level_idc_min == apvinfo.level_idc_max {
        println!(
            "level: {:?} ({:?})",
            apvinfo.level_idc_max as f32 / 30.0,
            apvinfo.level_idc_max
        );
    } else {
        println!(
            "level: {:?} ({:?}) to {:?} ({:?})",
            apvinfo.level_idc_min as f32 / 30.0,
            apvinfo.level_idc_min,
            apvinfo.level_idc_max as f32 / 30.0,
            apvinfo.level_idc_max,
        );
    }
    print!("\t");
    if apvinfo.bands.len() == 1 {
        println!(
            "band: {:?}",
            apvinfo.bands.first().expect("must be one band")
        );
    } else {
        println!("Multiple bands: {:?}", apvinfo.bands);
    }
    print!("\t");
    if apvinfo.chroma_formats.len() == 1 {
        let uniform_chroma_format = apvinfo
            .chroma_formats
            .first()
            .expect("must be one chroma_format");
        println!("chroma format: {:?}", uniform_chroma_format,);
    } else {
        println!("Multiple chroma formats: {:?}", apvinfo.chroma_formats);
    }
    print!("\t");
    if apvinfo.capture_time_distance_min == apvinfo.capture_time_distance_max {
        println!(
            "capture time distance: {:?}",
            apvinfo.capture_time_distance_max
        );
    } else {
        println!(
            "capture time distance variable: {:?} to {:?}",
            apvinfo.capture_time_distance_min, apvinfo.capture_time_distance_max,
        );
    }
    print!("\t");
    if apvinfo.colour_descriptions.is_empty() {
        println!("Colour descriptions were not provided");
    } else if apvinfo.colour_descriptions.len() == 1 {
        let colour_description = apvinfo
            .colour_descriptions
            .first()
            .expect("must be one colour_description value");

        println!(
            "Colour primaries: {:?}, transfer characteristics: {:?}, matrix coefficients: {:?}, range: {:?}",
            colour_description.color_primaries,
            colour_description.transfer_characteristics,
            colour_description.matrix_coefficients,
            colour_description.full_range_flag
        );
    } else {
        println!("Colour descriptions: {:?}", apvinfo.colour_descriptions);
    }
    print!("\t");
    if apvinfo.tile_width_in_mbs_min == apvinfo.tile_width_in_mbs_max {
        println!(
            "tile width in macroblocks: {:?}",
            apvinfo.tile_width_in_mbs_min
        );
    } else {
        println!(
            "tile width in macroblock variable: {:?} to {:?}",
            apvinfo.tile_width_in_mbs_min, apvinfo.tile_width_in_mbs_max,
        );
    }
    print!("\t");
    if apvinfo.tile_height_in_mbs_min == apvinfo.tile_height_in_mbs_max {
        println!(
            "tile height in macroblocks: {:?}",
            apvinfo.tile_height_in_mbs_min
        );
    } else {
        println!(
            "tile height in macroblock variable: {:?} to {:?}",
            apvinfo.tile_height_in_mbs_min, apvinfo.tile_height_in_mbs_max,
        );
    }
    if (apvinfo.frame_width_min == apvinfo.frame_width_max) && (apvinfo.frame_height_min == apvinfo.frame_height_max) && (apvinfo.tile_width_in_mbs_min == apvinfo.tile_width_in_mbs_max) && (apvinfo.tile_height_in_mbs_min == apvinfo.tile_height_in_mbs_max) {
        let tile_width_pixels = apvinfo.tile_width_in_mbs_min * MB_WIDTH;
        let tile_height_pixels = apvinfo.tile_height_in_mbs_min * MB_HEIGHT;
        let tile_columns = apvinfo.frame_width_min.div_ceil(tile_width_pixels);
        let tile_rows = apvinfo.frame_height_min.div_ceil(tile_height_pixels);
        let num_tiles = tile_columns * tile_rows;
        println!("\tnumber of tiles: {num_tiles} ({tile_columns} x {tile_rows})");
    }
    print!("\t");
    println!("Total metadata found: {:?}", apvinfo.metadata_count);
    Ok(())
}

fn parse_apv_codestream_data(data: Vec<u8>, apvinfo: &mut ApvInfo) -> Result<(), std::io::Error> {
    let datalen: u64 = data.len().try_into().unwrap();
    let mut cursor = std::io::Cursor::new(data);
    while cursor.position() < datalen {
        let au_size = cursor.read_u32::<BigEndian>()?;
        let mut access_unit: Vec<u8> = vec![0; au_size as usize];
        cursor.read_exact(&mut access_unit).unwrap();
        parse_au(&access_unit, apvinfo)?;
    }
    assert_eq!(cursor.position(), datalen);
    Ok(())
}

fn parse_au(access_unit: &[u8], apvinfo: &mut ApvInfo) -> Result<(), std::io::Error> {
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
        let mut pbu_data: Vec<u8> = vec![0; pbu_size as usize];
        cursor.read_exact(&mut pbu_data).unwrap();
        let pbu = PrimitiveBitstreamUnit::parse_pbu(&pbu_data)?;
        match pbu {
            PrimitiveBitstreamUnit::PrimaryFrame(frame) => {
                update_summary_with_primary_frame(apvinfo, frame);
            }
            PrimitiveBitstreamUnit::Metadata(metadatas) => {
                apvinfo.metadata_count += metadatas.len();
            }
        }
        if cursor.position() >= au_size {
            break;
        }
    }
    Ok(())
}

fn update_summary_with_primary_frame(apvinfo: &mut ApvInfo, frame: ApvFrame) {
    apvinfo.frame_width_min = min(frame.header.frame_info.frame_width, apvinfo.frame_width_min);
    apvinfo.frame_width_max = max(frame.header.frame_info.frame_width, apvinfo.frame_width_max);
    let frame_info = &(frame.header.frame_info);
    apvinfo.frame_height_min = min(frame_info.frame_height, apvinfo.frame_height_min);
    apvinfo.frame_height_max = max(frame_info.frame_height, apvinfo.frame_height_max);
    if !apvinfo.profiles.contains(&frame_info.profile_idc) {
        apvinfo.profiles.push(frame_info.profile_idc);
    }
    apvinfo.level_idc_min = min(frame_info.level_idc, apvinfo.level_idc_min);
    apvinfo.level_idc_max = max(frame.header.frame_info.level_idc, apvinfo.level_idc_max);
    if !apvinfo.bands.contains(&frame_info.band_idc) {
        apvinfo.bands.push(frame.header.frame_info.band_idc);
    }
    if !apvinfo
        .chroma_formats
        .contains(&frame_info.chroma_format_idc)
    {
        apvinfo.chroma_formats.push(frame_info.chroma_format_idc);
    }
    apvinfo.bit_depth_min = min(frame_info.bit_depth_minus8 + 8, apvinfo.bit_depth_min);
    apvinfo.bit_depth_max = max(frame_info.bit_depth_minus8 + 8, apvinfo.bit_depth_max);
    apvinfo.capture_time_distance_min = min(
        frame_info.capture_time_distance,
        apvinfo.capture_time_distance_min,
    );
    apvinfo.capture_time_distance_max = max(
        frame_info.capture_time_distance,
        apvinfo.capture_time_distance_max,
    );
    if let Some(colour_description) = frame.header.colour_description
        && !apvinfo.colour_descriptions.contains(&colour_description)
    {
        apvinfo.colour_descriptions.push(colour_description);
    }
    let tile_info = &(frame.header.tile_info);
    apvinfo.tile_width_in_mbs_min = min(tile_info.tile_width_in_mbs, apvinfo.tile_width_in_mbs_min);
    apvinfo.tile_width_in_mbs_max = max(tile_info.tile_width_in_mbs, apvinfo.tile_width_in_mbs_max);
    apvinfo.tile_height_in_mbs_min =
        min(tile_info.tile_height_in_mbs, apvinfo.tile_height_in_mbs_min);
    apvinfo.tile_height_in_mbs_max =
        max(tile_info.tile_height_in_mbs, apvinfo.tile_height_in_mbs_max);
}
