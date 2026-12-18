// Turns a video frame's planes (brightness Y, and the blue and red
// differences Cb and Cr, at half size) into RGB on the GPU, instead of on
// the processor (ADR-0011).

struct YuvParams {
    // x: the red weight (Kr), y: the blue weight (Kb) of the frame's color
    // matrix. z: 1.0 for full range (0–255), 0.0 for video range (16–235).
    // w: 1.0 when the target stores sRGB, so the stored bytes are the
    // video's own (the target encodes what this returns).
    colors: vec4<f32>,
    // x: 1.0 when Cb and Cr share one plane (NV12), 0.0 when each has its
    // own (I420). y, z, w unused.
    planes: vec4<f32>,
}

@group(0) @binding(0) var luma_plane: texture_2d<f32>;
@group(0) @binding(1) var blue_plane: texture_2d<f32>;
@group(0) @binding(2) var red_plane: texture_2d<f32>;
@group(0) @binding(3) var plane_sampler: sampler;
@group(0) @binding(4) var<uniform> yuv: YuvParams;

struct YuvVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the whole frame; no vertex buffer needed.
@vertex
fn yuv_vertex(@builtin(vertex_index) index: u32) -> YuvVertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var output: YuvVertexOutput;
    output.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

fn to_linear(encoded: vec3<f32>) -> vec3<f32> {
    let low = encoded / 12.92;
    let high = pow((encoded + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, encoded <= vec3<f32>(0.04045));
}

@fragment
fn yuv_fragment(input: YuvVertexOutput) -> @location(0) vec4<f32> {
    // Sampled every time: sampling may not depend on the layout.
    let luma_sample = textureSample(luma_plane, plane_sampler, input.uv).r;
    let blue_sample = textureSample(blue_plane, plane_sampler, input.uv);
    let red_sample = textureSample(red_plane, plane_sampler, input.uv).r;
    let red_difference = select(red_sample, blue_sample.g, yuv.planes.x > 0.5);
    var luma: f32;
    var blue: f32;
    var red: f32;
    if yuv.colors.z > 0.5 {
        luma = luma_sample;
        blue = blue_sample.r - 128.0 / 255.0;
        red = red_difference - 128.0 / 255.0;
    } else {
        luma = (luma_sample * 255.0 - 16.0) / 219.0;
        blue = (blue_sample.r * 255.0 - 128.0) / 224.0;
        red = (red_difference * 255.0 - 128.0) / 224.0;
    }
    let kr = yuv.colors.x;
    let kb = yuv.colors.y;
    let kg = 1.0 - kr - kb;
    let r = luma + 2.0 * (1.0 - kr) * red;
    let b = luma + 2.0 * (1.0 - kb) * blue;
    let g = (luma - kr * r - kb * b) / kg;
    let rgb = clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
    let stored = select(rgb, to_linear(rgb), yuv.colors.w > 0.5);
    return vec4<f32>(stored, 1.0);
}
