use std::io::Read;

use flate2::read::DeflateDecoder;

use super::ImportError;

const EOCD_SIG: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const CD_SIG: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
const LOCAL_SIG: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];

#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub data: Vec<u8>,
}

/// Minimal pure-Rust ZIP archive reader supporting Store (0) and Deflate (8) entries.
pub fn read_zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, ImportError> {
    let eocd_offset = find_eocd(bytes).ok_or_else(|| ImportError::InvalidZip("missing end-of-central-directory record".to_owned()))?;

    let entry_count = usize::from(read_u16_le(bytes, eocd_offset + 10)?);
    let cd_size = read_u32_le(bytes, eocd_offset + 12)? as usize;
    let cd_offset = read_u32_le(bytes, eocd_offset + 16)? as usize;
    let cd_end = cd_offset.checked_add(cd_size).ok_or_else(|| ImportError::InvalidZip("central directory overflow".to_owned()))?;
    if cd_end > bytes.len() {
        return Err(ImportError::InvalidZip("central directory extends past end of file".to_owned()));
    }

    let mut pos = cd_offset;
    let mut entries = Vec::with_capacity(entry_count);

    for _ in 0..entry_count {
        if pos + 46 > cd_end || bytes[pos..pos + 4] != CD_SIG {
            return Err(ImportError::InvalidZip("invalid central directory entry header".to_owned()));
        }
        let method = read_u16_le(bytes, pos + 10)?;
        let comp_size = read_u32_le(bytes, pos + 20)? as usize;
        let uncomp_size = read_u32_le(bytes, pos + 24)? as usize;
        let name_len = usize::from(read_u16_le(bytes, pos + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, pos + 30)?);
        let comment_len = usize::from(read_u16_le(bytes, pos + 32)?);
        let local_offset = read_u32_le(bytes, pos + 42)? as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end > cd_end {
            return Err(ImportError::InvalidZip("entry name extends past central directory".to_owned()));
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_end]).into_owned();
        pos = name_end + extra_len + comment_len;

        if name.ends_with('/') {
            continue;
        }

        if local_offset + 30 > bytes.len() || bytes[local_offset..local_offset + 4] != LOCAL_SIG {
            return Err(ImportError::InvalidZip(format!("invalid local header for '{name}'")));
        }
        let local_name_len = usize::from(read_u16_le(bytes, local_offset + 26)?);
        let local_extra_len = usize::from(read_u16_le(bytes, local_offset + 28)?);
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let data_end = data_start.checked_add(comp_size).ok_or_else(|| ImportError::InvalidZip("entry data overflow".to_owned()))?;
        if data_end > bytes.len() {
            return Err(ImportError::InvalidZip(format!("compressed data out of bounds for '{name}'")));
        }
        let compressed = &bytes[data_start..data_end];

        let data = match method {
            0 => compressed.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(compressed);
                let mut out = Vec::with_capacity(uncomp_size);
                decoder.read_to_end(&mut out)?;
                out
            }
            other => {
                return Err(ImportError::InvalidZip(format!("unsupported compression method {other} for '{name}'")));
            }
        };

        entries.push(ZipEntry { name, data });
    }

    Ok(entries)
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let min_pos = bytes.len().saturating_sub(22 + 65_535);
    (min_pos..=bytes.len() - 22).rev().find(|&i| bytes[i..i + 4] == EOCD_SIG)
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, ImportError> {
    let slice = bytes.get(offset..offset + 2).ok_or_else(|| ImportError::InvalidZip("unexpected EOF".to_owned()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, ImportError> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(|| ImportError::InvalidZip("unexpected EOF".to_owned()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
