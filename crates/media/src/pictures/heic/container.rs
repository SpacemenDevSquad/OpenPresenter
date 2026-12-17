//! What a HEIC file holds (ISO/IEC 23008-12): numbered items, the main one
//! a picture coded as HEVC, either whole or as a grid of tiles (iPhones use
//! 512 × 512 tiles), with properties such as its size and how to turn it.

use crate::MediaError;
use crate::pictures::heic::boxes::{Reader, boxes, damaged};
use crate::pictures::heic::pixels::{Colors, Turn};

/// The largest picture read, either way: anything bigger is refused rather
/// than filling the memory.
const MAX_SIDE: u32 = 16384;

/// The most tiles read.
const MAX_TILES: usize = 4096;

/// What it takes to draw the main picture.
pub(crate) struct Layout {
    /// The HEVC decoder's setup (the `hvcC` box).
    pub(crate) codec: Vec<u8>,
    /// Each tile's coded picture, row by row.
    pub(crate) tiles: Vec<Vec<u8>>,
    pub(crate) columns: u32,
    /// The size of each tile, and of the whole picture they are cut to.
    pub(crate) tile_width: u32,
    pub(crate) tile_height: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// What to do to it after decoding, in order.
    pub(crate) turns: Vec<Turn>,
    /// How its colors are stored, if the file says.
    pub(crate) colors: Option<Colors>,
}

struct Item {
    id: u32,
    kind: [u8; 4],
    /// 0: in the file; 1: in the `idat` box.
    construction: u16,
    base_offset: u64,
    extents: Vec<(u64, u64)>,
    /// Its properties' places in `ipco` (from 1), in order.
    properties: Vec<u16>,
    /// The items it is made from (`dimg`), in order.
    made_from: Vec<u32>,
}

enum Property<'a> {
    Codec(&'a [u8]),
    Size(u32, u32),
    Turn(Turn),
    Colors(Colors),
    Other,
}

/// Reads where the main picture's parts are.
pub(crate) fn layout(file: &[u8]) -> Result<Layout, MediaError> {
    let top = boxes(file)?;
    let meta = top
        .iter()
        .find(|found| &found.kind == b"meta")
        .ok_or_else(|| damaged("no meta box"))?;
    let mut reader = Reader::new(meta.body);
    reader.version_and_flags()?;
    let meta = boxes(reader.rest())?;
    let find = |kind: &[u8; 4]| meta.iter().find(|found| &found.kind == kind);

    let primary = {
        let pitm = find(b"pitm").ok_or_else(|| damaged("no main picture"))?;
        let mut reader = Reader::new(pitm.body);
        let (version, _) = reader.version_and_flags()?;
        reader.item_id(version > 0)?
    };
    let mut items = item_kinds(find(b"iinf").ok_or_else(|| damaged("no item list"))?.body)?;
    locate(
        find(b"iloc").ok_or_else(|| damaged("no item places"))?.body,
        &mut items,
    )?;
    if let Some(iref) = find(b"iref") {
        references(iref.body, &mut items)?;
    }
    let iprp = find(b"iprp").ok_or_else(|| damaged("no properties"))?;
    let iprp = boxes(iprp.body)?;
    let ipco = iprp
        .iter()
        .find(|found| &found.kind == b"ipco")
        .ok_or_else(|| damaged("no properties"))?;
    let properties: Vec<Property> = boxes(ipco.body)?
        .iter()
        .map(|found| property(found.kind, found.body))
        .collect::<Result<_, _>>()?;
    for ipma in iprp.iter().filter(|found| &found.kind == b"ipma") {
        associate(ipma.body, &mut items)?;
    }
    let idat = find(b"idat").map_or(&[][..], |found| found.body);

    let item = |id: u32| {
        items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| damaged("a missing item"))
    };
    let property_of = |item: &Item, wanted: fn(&Property) -> bool| {
        item.properties
            .iter()
            .filter_map(|index| properties.get(usize::from(*index).checked_sub(1)?))
            .find(|found| wanted(found))
    };
    let size_of = |item: &Item| match property_of(item, |p| matches!(p, Property::Size(..))) {
        Some(Property::Size(width, height)) => Ok((*width, *height)),
        _ => Err(damaged("a picture without a size")),
    };

    let main = item(primary)?;
    let (tile_ids, columns, width, height) = match &main.kind {
        b"hvc1" => {
            let (width, height) = size_of(main)?;
            (vec![main.id], 1, width, height)
        }
        b"grid" => {
            let grid = data(file, idat, main)?;
            let mut reader = Reader::new(&grid);
            reader.u8()?;
            let flags = reader.u8()?;
            let rows = u32::from(reader.u8()?) + 1;
            let columns = u32::from(reader.u8()?) + 1;
            let wide = if flags & 1 == 1 { 4 } else { 2 };
            let width = u32::try_from(reader.sized(wide)?).map_err(|_| damaged("width"))?;
            let height = u32::try_from(reader.sized(wide)?).map_err(|_| damaged("height"))?;
            if main.made_from.len() != (rows * columns) as usize {
                return Err(damaged("a grid with missing tiles"));
            }
            (main.made_from.clone(), columns, width, height)
        }
        other => {
            return Err(MediaError::NotAPicture(format!(
                "HEIC pictures made of \"{}\" items aren't supported",
                String::from_utf8_lossy(other)
            )));
        }
    };
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(damaged("its size"));
    }
    if tile_ids.len() > MAX_TILES {
        return Err(damaged("too many tiles"));
    }

    let first = item(tile_ids[0])?;
    let codec = match property_of(first, |p| matches!(p, Property::Codec(_))) {
        Some(Property::Codec(codec)) => codec.to_vec(),
        _ => return Err(damaged("no decoder setup")),
    };
    let (tile_width, tile_height) = size_of(first)?;
    let mut tiles = Vec::with_capacity(tile_ids.len());
    for id in tile_ids {
        let tile = item(id)?;
        if &tile.kind != b"hvc1" {
            return Err(damaged("a tile that isn't HEVC"));
        }
        tiles.push(data(file, idat, tile)?);
    }
    let mut turns = Vec::new();
    let mut colors = None;
    for index in &main.properties {
        match properties.get(usize::from(*index).wrapping_sub(1)) {
            Some(Property::Turn(turn)) => turns.push(*turn),
            Some(Property::Colors(found)) => colors = Some(*found),
            _ => {}
        }
    }
    // A grid's colors are often only on its tiles.
    if colors.is_none()
        && let Some(Property::Colors(found)) =
            property_of(first, |p| matches!(p, Property::Colors(_)))
    {
        colors = Some(*found);
    }
    Ok(Layout {
        codec,
        tiles,
        columns,
        tile_width,
        tile_height,
        width,
        height,
        turns,
        colors,
    })
}

/// The `iinf` box: each item's number and kind.
fn item_kinds(body: &[u8]) -> Result<Vec<Item>, MediaError> {
    let mut reader = Reader::new(body);
    let (version, _) = reader.version_and_flags()?;
    reader.item_id(version > 0)?;
    let mut items = Vec::new();
    for infe in boxes(reader.rest())?
        .iter()
        .filter(|found| &found.kind == b"infe")
    {
        let mut reader = Reader::new(infe.body);
        let (version, _) = reader.version_and_flags()?;
        if version < 2 {
            continue; // Older entries describe files, not pictures.
        }
        let id = reader.item_id(version > 2)?;
        reader.u16()?;
        items.push(Item {
            id,
            kind: reader.kind()?,
            construction: 0,
            base_offset: 0,
            extents: Vec::new(),
            properties: Vec::new(),
            made_from: Vec::new(),
        });
    }
    Ok(items)
}

/// The `iloc` box: where each item's bytes are.
fn locate(body: &[u8], items: &mut [Item]) -> Result<(), MediaError> {
    let mut reader = Reader::new(body);
    let (version, _) = reader.version_and_flags()?;
    let sizes = reader.u8()?;
    let (offset_size, length_size) = (sizes >> 4, sizes & 15);
    let sizes = reader.u8()?;
    let base_offset_size = sizes >> 4;
    let index_size = if version > 0 { sizes & 15 } else { 0 };
    let count = if version < 2 {
        u32::from(reader.u16()?)
    } else {
        reader.u32()?
    };
    for _ in 0..count {
        let id = reader.item_id(version > 1)?;
        let construction = if version > 0 { reader.u16()? & 15 } else { 0 };
        reader.u16()?;
        let base_offset = reader.sized(base_offset_size)?;
        let extent_count = reader.u16()?;
        let mut extents = Vec::new();
        for _ in 0..extent_count {
            reader.sized(index_size)?;
            extents.push((reader.sized(offset_size)?, reader.sized(length_size)?));
        }
        if let Some(item) = items.iter_mut().find(|item| item.id == id) {
            item.construction = construction;
            item.base_offset = base_offset;
            item.extents = extents;
        }
    }
    Ok(())
}

/// The `iref` box: which items a grid is made from.
fn references(body: &[u8], items: &mut [Item]) -> Result<(), MediaError> {
    let mut reader = Reader::new(body);
    let (version, _) = reader.version_and_flags()?;
    for reference in boxes(reader.rest())? {
        let mut reader = Reader::new(reference.body);
        let from = reader.item_id(version > 0)?;
        let count = reader.u16()?;
        let mut to = Vec::new();
        for _ in 0..count {
            to.push(reader.item_id(version > 0)?);
        }
        if &reference.kind == b"dimg"
            && let Some(item) = items.iter_mut().find(|item| item.id == from)
        {
            item.made_from = to;
        }
    }
    Ok(())
}

/// The `ipma` box: which properties each item has.
fn associate(body: &[u8], items: &mut [Item]) -> Result<(), MediaError> {
    let mut reader = Reader::new(body);
    let (version, flags) = reader.version_and_flags()?;
    for _ in 0..reader.u32()? {
        let id = reader.item_id(version > 0)?;
        let count = reader.u8()?;
        let mut indexes = Vec::new();
        for _ in 0..count {
            // The top bit says whether it is essential.
            let index = if flags & 1 == 1 {
                reader.u16()? & 0x7fff
            } else {
                u16::from(reader.u8()? & 0x7f)
            };
            indexes.push(index);
        }
        if let Some(item) = items.iter_mut().find(|item| item.id == id) {
            item.properties.extend(indexes);
        }
    }
    Ok(())
}

fn property<'a>(kind: [u8; 4], body: &'a [u8]) -> Result<Property<'a>, MediaError> {
    let mut reader = Reader::new(body);
    Ok(match &kind {
        b"hvcC" => Property::Codec(body),
        b"ispe" => {
            reader.version_and_flags()?;
            Property::Size(reader.u32()?, reader.u32()?)
        }
        // Turned anticlockwise in quarters.
        b"irot" => Property::Turn(Turn::Rotate(reader.u8()? & 3)),
        // Bit 0: 0 mirrors left to right, 1 top to bottom.
        b"imir" => Property::Turn(Turn::Mirror {
            top_to_bottom: reader.u8()? & 1 == 1,
        }),
        b"clap" => {
            let mut fraction = || -> Result<f64, MediaError> {
                // The offsets are signed.
                let numerator = reader.u32()? as i32;
                let denominator = reader.u32()?;
                Ok(if denominator == 0 {
                    f64::NAN
                } else {
                    f64::from(numerator) / f64::from(denominator)
                })
            };
            let (width, height) = (fraction()?, fraction()?);
            let (horizontal, vertical) = (fraction()?, fraction()?);
            Property::Turn(Turn::Crop {
                width,
                height,
                horizontal,
                vertical,
            })
        }
        b"colr" if reader.kind()? == *b"nclx" => {
            reader.u16()?; // primaries
            reader.u16()?; // transfer
            let matrix = reader.u16()?;
            let full_range = reader.u8()? & 0x80 != 0;
            Property::Colors(Colors { matrix, full_range })
        }
        _ => Property::Other,
    })
}

/// An item's bytes.
fn data(file: &[u8], idat: &[u8], item: &Item) -> Result<Vec<u8>, MediaError> {
    let source = match item.construction {
        0 => file,
        1 => idat,
        _ => return Err(damaged("an item stored in an unsupported way")),
    };
    let mut bytes = Vec::new();
    for (offset, length) in &item.extents {
        let start = item
            .base_offset
            .checked_add(*offset)
            .and_then(|start| usize::try_from(start).ok())
            .ok_or_else(|| damaged("an item's place"))?;
        // A length of 0 runs to the end.
        let end = if *length == 0 {
            source.len()
        } else {
            usize::try_from(*length)
                .ok()
                .and_then(|length| start.checked_add(length))
                .ok_or_else(|| damaged("an item's length"))?
        };
        bytes.extend_from_slice(
            source
                .get(start..end)
                .ok_or_else(|| damaged("an item outside the file"))?,
        );
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "../../../tests/unit/pictures/heic/container.rs"]
mod tests;
