use super::{PlaneLayout, YuvColors, YuvConverter, YuvFrame};
use crate::gpu::textures::VideoTexture;

/// A GPU device without a window, or `None` (skipped) where there is none.
fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

/// A 4 × 2 texture to convert into, as the output makes them.
fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> VideoTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 4,
            height: 2,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    VideoTexture {
        view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        texture,
        width: 4,
        height: 2,
        planes: std::cell::RefCell::new(None),
    }
}

/// The texture's pixels, read back.
fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, video: &VideoTexture) -> Vec<[u8; 4]> {
    // Rows are copied 256 bytes apart.
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 2,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        video.texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(2),
            },
        },
        wgpu::Extent3d {
            width: 4,
            height: 2,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = buffer
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec();
    (0..2)
        .flat_map(|row| {
            let bytes = &bytes;
            (0..4).map(move |column| {
                let at = row * 256 + column * 4;
                [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
            })
        })
        .collect()
}

fn near(found: [u8; 4], wanted: [u8; 4]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| found.abs_diff(wanted) <= 2)
}

/// Video-range BT.709: the left half pure red (Y 63, Cb 102, Cr 240), the
/// right half white (Y 235, Cb and Cr 128).
const LUMA: [u8; 8] = [63, 63, 235, 235, 63, 63, 235, 235];
const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn nv12_and_i420_frames_become_rgb() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU: skipped");
        return;
    };
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ] {
        let converter = YuvConverter::new(&device, format);
        // Rows of 4 bytes (Y) and 4 (interleaved Cb Cr), padded to 8 as
        // decoders pad them.
        let mut luma = Vec::new();
        for row in LUMA.chunks(4) {
            luma.extend_from_slice(row);
            luma.extend_from_slice(&[0; 4]);
        }
        let colors = [102, 240, 128, 128, 0, 0, 0, 0];
        let video = texture(&device, format);
        converter.convert(
            &device,
            &queue,
            &video,
            &YuvFrame {
                layout: PlaneLayout::Nv12,
                width: 4,
                height: 2,
                planes: [&luma, &colors, &[]],
                strides: [8, 8, 0],
                colors: YuvColors::BT709,
            },
        );
        let found = pixels(&device, &queue, &video);
        // Linear filtering blends the two halves' colors where they meet,
        // so only the outer columns are exact.
        for row in 0..2 {
            assert!(
                near(found[row * 4], RED),
                "NV12 {format:?}: {:?}",
                found[row * 4]
            );
            assert!(
                near(found[row * 4 + 3], WHITE),
                "NV12 {format:?}: {:?}",
                found[row * 4 + 3]
            );
        }

        let video = texture(&device, format);
        converter.convert(
            &device,
            &queue,
            &video,
            &YuvFrame {
                layout: PlaneLayout::I420,
                width: 4,
                height: 2,
                planes: [&LUMA, &[102, 128], &[240, 128]],
                strides: [4, 2, 2],
                colors: YuvColors::BT709,
            },
        );
        let found = pixels(&device, &queue, &video);
        for row in 0..2 {
            assert!(
                near(found[row * 4], RED),
                "I420 {format:?}: {:?}",
                found[row * 4]
            );
            assert!(
                near(found[row * 4 + 3], WHITE),
                "I420 {format:?}: {:?}",
                found[row * 4 + 3]
            );
        }
    }
}

#[test]
fn frames_of_another_size_or_too_short_are_skipped() {
    let Some((device, queue)) = device() else {
        return;
    };
    let converter = YuvConverter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let video = texture(&device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = |width, luma: &'static [u8]| YuvFrame {
        layout: PlaneLayout::I420,
        width,
        height: 2,
        planes: [luma, &[128, 128], &[128, 128]],
        strides: [width, 2, 2],
        colors: YuvColors::BT709,
    };
    converter.convert(&device, &queue, &video, &frame(6, &[0; 12]));
    assert!(video.planes.borrow().is_none());
    // The right size, but missing bytes: nothing is read past the end.
    converter.convert(&device, &queue, &video, &frame(4, &[0; 5]));
    assert!(
        pixels(&device, &queue, &video)
            .iter()
            .all(|pixel| pixel[3] == 0)
    );
}
