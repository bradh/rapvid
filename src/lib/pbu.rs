use std::io::Read as _;

use byteorder::{BigEndian, ReadBytesExt as _};

use crate::structs::{ApvFrame, Metadata};

#[derive(Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PbuType {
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

#[derive(Debug)]
pub enum PrimitiveBitstreamUnit {
    PrimaryFrame(ApvFrame),
    Metadata(Vec<Metadata>),
}

impl PrimitiveBitstreamUnit {
    pub fn parse_pbu(pbu: &[u8]) -> Result<PrimitiveBitstreamUnit, std::io::Error> {
        let mut cursor = std::io::Cursor::new(pbu);
        let pbu_type: PbuType = cursor.read_u8()?.into();
        let _group_id = cursor.read_u16::<BigEndian>()?;
        let reserved_zero_8bits = cursor.read_u8()?;
        if reserved_zero_8bits != 0 {
            std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "PBU header reserved_zero_8bits not actually zero",
            );
        }
        Ok(match pbu_type {
            PbuType::PrimaryFrame => {
                PrimitiveBitstreamUnit::PrimaryFrame(ApvFrame::parse_frame(&mut cursor, pbu.len())?)
            }
            PbuType::NonPrimaryFrame => todo!(),
            PbuType::PreviewFrame => todo!(),
            PbuType::DepthFrame => todo!(),
            PbuType::AlphaFrame => todo!(),
            PbuType::AccessUnitInformation => todo!(),
            PbuType::Metadata => {
                PrimitiveBitstreamUnit::Metadata(Self::parse_metadata(&mut cursor)?)
            }
            PbuType::Filler => todo!(),
        })
    }

    fn parse_metadata(
        cursor: &mut std::io::Cursor<&[u8]>,
    ) -> Result<Vec<Metadata>, std::io::Error> {
        let mut metadatas = vec![];
        let metadata_size = cursor.read_u32::<BigEndian>()?;
        let metadata_end_position = cursor.position() + metadata_size as u64;
        loop {
            let payload_type = Self::read_extensible_uint(cursor)?;
            let payload_size = Self::read_extensible_uint(cursor)?;
            let metadata = match payload_type {
                4 => Self::parse_metadata_itu_t_35(cursor, payload_size)?,
                5 => Self::parse_metadata_mdcv(cursor, payload_size)?,
                6 => Self::parse_metadata_cll(cursor, payload_size)?,
                10 => Self::parse_metadata_filler(cursor, payload_size)?,
                170 => Self::parse_metadata_user_defined(cursor, payload_size)?,
                _ => Self::parse_metadata_undefined(cursor, payload_size)?,
            };
            metadatas.push(metadata);
            if cursor.position() >= metadata_end_position {
                break;
            }
        }
        // TODO: handle filler
        Ok(metadatas)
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
    ) -> Result<Metadata, std::io::Error> {
        todo!("implement ITU-T35 metadata parsing")
    }

    fn parse_metadata_mdcv(
        _cursor: &mut std::io::Cursor<&[u8]>,
        _payload_size: u32,
    ) -> Result<Metadata, std::io::Error> {
        todo!("implement mastering display color volume metadata parsing")
    }

    fn parse_metadata_cll(
        _cursor: &mut std::io::Cursor<&[u8]>,
        _payload_size: u32,
    ) -> Result<Metadata, std::io::Error> {
        todo!("implement content light level metadata parsing")
    }

    fn parse_metadata_filler(
        _cursor: &mut std::io::Cursor<&[u8]>,
        _payload_size: u32,
    ) -> Result<Metadata, std::io::Error> {
        todo!("implement filler metadata parsing")
    }

    // TODO: once we have the API sorted, this should return the uuid and payload
    fn parse_metadata_user_defined(
        cursor: &mut std::io::Cursor<&[u8]>,
        payload_size: u32,
    ) -> Result<Metadata, std::io::Error> {
        let mut uuid: Vec<u8> = vec![0; 16];
        cursor.read_exact(&mut uuid)?;
        let mut user_defined_data_payload: Vec<u8> = vec![0; (payload_size - 16) as usize];
        cursor.read_exact(&mut user_defined_data_payload)?;
        // println!("\tuser defined metadata: {uuid:02x?}, payload: {user_defined_data_payload:02x?}");
        Ok(Metadata {})
    }

    fn parse_metadata_undefined(
        _cursor: &mut std::io::Cursor<&[u8]>,
        _payload_size: u32,
    ) -> Result<Metadata, std::io::Error> {
        todo!("implement undefined metadata parsing")
    }
}
