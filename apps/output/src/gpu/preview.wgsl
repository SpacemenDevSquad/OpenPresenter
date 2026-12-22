// The pop-out preview: a display's picture with rounded corners and a soft
// shadow, on the operator's backdrop (a linear gradient, as in CSS).

struct PreviewParams {
    // x, y: the window's size in pixels. z: 1.0 if the window shows linear
    // colors (an sRGB surface). w: the picture's corner radius in pixels.
    window: vec4<f32>,
    // x, y: the picture's top-left corner; z, w: its size; in pixels.
    picture: vec4<f32>,
    // x: how far the shadow spreads, in pixels. y: how many stops. z, w:
    // which way the backdrop's colors run.
    extra: vec4<f32>,
    // rgb: an sRGB color. a: where it is along the backdrop, 0.0 to 1.0.
    stops: array<vec4<f32>, 8>,
}

@group(0) @binding(0) var picture_texture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> preview: PreviewParams;

// One triangle that covers the whole window.
@vertex
fn preview_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn backdrop(pixel: vec2<f32>) -> vec3<f32> {
    let size = preview.window.xy;
    let direction = preview.extra.zw;
    // As in CSS: long enough that the corners are at 0 and 1.
    let span_length = max(abs(size.x * direction.x) + abs(size.y * direction.y), 1.0);
    let along = dot(pixel - size * 0.5, direction) / span_length + 0.5;
    let count = u32(preview.extra.y);
    var color = preview.stops[0].rgb;
    for (var index = 1u; index < count; index++) {
        let start = preview.stops[index - 1u];
        let end = preview.stops[index];
        if along >= start.a {
            let span = max(end.a - start.a, 0.0001);
            color = mix(start.rgb, end.rgb, clamp((along - start.a) / span, 0.0, 1.0));
        }
    }
    return color;
}

fn to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(
        pow((color + 0.055) / 1.055, vec3<f32>(2.4)),
        color / 12.92,
        color <= vec3<f32>(0.04045),
    );
}

// How far `pixel` is outside the picture's rounded rectangle (negative
// inside).
fn outside_picture(pixel: vec2<f32>) -> f32 {
    let radius = preview.window.w;
    let half_size = preview.picture.zw * 0.5;
    let from_center = abs(pixel - (preview.picture.xy + half_size)) - half_size + radius;
    return length(max(from_center, vec2<f32>(0.0))) + min(max(from_center.x, from_center.y), 0.0) - radius;
}

@fragment
fn preview_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = position.xy;
    var color = backdrop(pixel);
    if preview.window.z > 0.5 {
        color = to_linear(color);
    }
    // The shadow falls a little below the picture.
    let spread = preview.extra.x;
    let shadow_at = outside_picture(pixel - vec2<f32>(0.0, spread * 0.3));
    color *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, spread, shadow_at));

    let uv = (pixel - preview.picture.xy) / max(preview.picture.zw, vec2<f32>(1.0));
    let picture = textureSampleLevel(picture_texture, picture_sampler, uv, 0.0).rgb;
    // Smooth edges: how much of this pixel the picture covers.
    let coverage = clamp(0.5 - outside_picture(pixel), 0.0, 1.0);
    return vec4<f32>(mix(color, picture, coverage), 1.0);
}
