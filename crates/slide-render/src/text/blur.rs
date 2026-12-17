//! Blurring a shadow.

/// How far a blur of this `radius` (in pixels) can reach.
pub(crate) fn reach(radius: f32) -> usize {
    boxes(radius).iter().sum()
}

/// Blurs an image of one byte per pixel, so that its edges fade out over
/// about `radius` pixels, as in CSS. Three averages in a row look like the
/// true (bell-shaped) blur and cost the same at any radius.
pub(crate) fn blur(pixels: &mut [u8], width: usize, height: usize, radius: f32) {
    if width == 0 || height == 0 {
        return;
    }
    let mut line = Vec::new();
    for reach in boxes(radius) {
        if reach == 0 {
            continue;
        }
        for row in pixels.chunks_exact_mut(width) {
            average_row(row, reach, &mut line);
        }
        average_columns(pixels, width, height, reach);
    }
}

/// How many pixels each average takes on either side.
fn boxes(radius: f32) -> [usize; 3] {
    // The bell curve's width is half the radius. Averages over these many
    // pixels have the same width.
    let deviation = radius.max(0.0) / 2.0;
    let ideal = (12.0 * deviation * deviation / 3.0 + 1.0).sqrt();
    let smaller = (((ideal - 1.0) / 2.0).floor()).max(0.0);
    let size = 2.0 * smaller + 1.0;
    let count = (12.0 * deviation * deviation - 3.0 * size * size - 12.0 * size - 9.0)
        / (-4.0 * size - 4.0);
    let small = count.round().clamp(0.0, 3.0) as usize;
    std::array::from_fn(|index| smaller as usize + usize::from(index >= small))
}

/// Turns the sum of `2 * reach + 1` pixels into their average. A
/// multiplication and a shift: dividing is several times slower.
fn averager(reach: usize) -> impl Fn(u32) -> u8 {
    let factor = (1u64 << 32) / (2 * reach as u64 + 1) + 1;
    move |sum| ((u64::from(sum) * factor + (1 << 31)) >> 32) as u8
}

/// How many times smaller, across and down, a shape can be blurred without
/// it showing: a soft edge has no fine detail.
pub(crate) fn shrink_factor(radius: f32) -> usize {
    match radius {
        radius if radius < 8.0 => 1,
        radius if radius < 16.0 => 2,
        radius if radius < 32.0 => 4,
        _ => 8,
    }
}

/// An image of one byte per pixel, `factor` times smaller across and down
/// (both sizes are multiples of it).
pub(crate) fn shrink(pixels: &[u8], width: usize, factor: usize) -> Vec<u8> {
    let small_width = width / factor;
    let mut small = Vec::with_capacity(pixels.len() / (factor * factor));
    let area = (factor * factor) as u32;
    let mut sums = vec![0u32; small_width];
    for rows in pixels.chunks_exact(width * factor) {
        sums.fill(0);
        for row in rows.chunks_exact(width) {
            for (sum, block) in sums.iter_mut().zip(row.chunks_exact(factor)) {
                *sum += block.iter().map(|&value| u32::from(value)).sum::<u32>();
            }
        }
        small.extend(sums.iter().map(|sum| ((sum + area / 2) / area) as u8));
    }
    small
}

/// Fills `row` with part of an image made by [`shrink`], back at its full
/// size and smooth in between: the pixels from `start` (across, down) on.
pub(crate) fn enlarge_row(
    small: &[u8],
    (width, height): (usize, usize),
    factor: usize,
    start: (usize, usize),
    row: &mut [u8],
) {
    if factor == 1 {
        let from = start.1 * width + start.0;
        row.copy_from_slice(&small[from..from + row.len()]);
        return;
    }
    // The two small pixels around a place, and how far it is from the
    // first to the second, in 256ths.
    let around = |place: usize, count: usize| {
        let at = ((2 * place + 1) * 128 / factor).saturating_sub(128);
        let first = (at / 256).min(count - 1);
        (first, (first + 1).min(count - 1), (at % 256) as u32)
    };
    let (above, below, down) = around(start.1, height);
    let mixed: Vec<u32> = small[above * width..(above + 1) * width]
        .iter()
        .zip(&small[below * width..(below + 1) * width])
        .map(|(&above, &below)| u32::from(above) * (256 - down) + u32::from(below) * down)
        .collect();
    for (index, pixel) in row.iter_mut().enumerate() {
        let (first, second, across) = around(start.0 + index, width);
        *pixel = ((mixed[first] * (256 - across) + mixed[second] * across + (1 << 15)) >> 16) as u8;
    }
}

/// Each pixel of `row` becomes the average of itself and `reach` pixels on
/// either side (nothing beyond the ends).
fn average_row(row: &mut [u8], reach: usize, copy: &mut Vec<u8>) {
    copy.clear();
    copy.extend_from_slice(row);
    let average = averager(reach);
    let mut sum: u32 = copy.iter().take(reach).map(|&value| u32::from(value)).sum();
    for (index, pixel) in row.iter_mut().enumerate() {
        sum += copy.get(index + reach).map_or(0, |&value| u32::from(value));
        *pixel = average(sum);
        if let Some(left) = index.checked_sub(reach) {
            sum -= u32::from(copy[left]);
        }
    }
}

/// The same for every column, a row at a time (which the processor's cache
/// likes far better than a column at a time).
fn average_columns(pixels: &mut [u8], width: usize, height: usize, reach: usize) {
    let copy = pixels.to_vec();
    let row = |index: usize| &copy[index * width..(index + 1) * width];
    let average = averager(reach);
    let mut sums = vec![0u32; width];
    for index in 0..reach.min(height) {
        for (sum, &value) in sums.iter_mut().zip(row(index)) {
            *sum += u32::from(value);
        }
    }
    for (index, out) in pixels.chunks_exact_mut(width).enumerate() {
        if index + reach < height {
            for (sum, &value) in sums.iter_mut().zip(row(index + reach)) {
                *sum += u32::from(value);
            }
        }
        for (pixel, &sum) in out.iter_mut().zip(&sums) {
            *pixel = average(sum);
        }
        if let Some(top) = index.checked_sub(reach) {
            for (sum, &value) in sums.iter_mut().zip(row(top)) {
                *sum -= u32::from(value);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/blur.rs"]
mod tests;
