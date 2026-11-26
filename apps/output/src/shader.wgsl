// OpenPresenter output shaders.
//
// `crossfade`: draws a full-screen blend of two slide textures.
// `overlay`: draws one premultiplied-alpha texture in a rectangle (debug overlay).
// `layer`: draws one premultiplied-alpha texture in a rectangle as it is, at a
//          brightness (a slide's layers and its video, ADR-0037, ADR-0041).

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// ---------------------------------------------------------------------------
// Crossfade
// ---------------------------------------------------------------------------

struct CrossfadeParams {
    // x: how far from `from_texture` (0.0) to `to_texture` (1.0). y, z, w unused.
    amount: vec4<f32>,
}

@group(0) @binding(0) var from_texture: texture_2d<f32>;
@group(0) @binding(1) var to_texture: texture_2d<f32>;
@group(0) @binding(2) var slide_sampler: sampler;
@group(0) @binding(3) var<uniform> crossfade: CrossfadeParams;

// One triangle that covers the whole screen; no vertex buffer needed.
@vertex
fn crossfade_vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var output: VertexOutput;
    output.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

@fragment
fn crossfade_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let from_color = textureSample(from_texture, slide_sampler, input.uv);
    let to_color = textureSample(to_texture, slide_sampler, input.uv);
    return mix(from_color, to_color, crossfade.amount.x);
}

// ---------------------------------------------------------------------------
// Overlay
// ---------------------------------------------------------------------------

struct OverlayParams {
    // Left, top, right, bottom in clip space (-1..1, y up).
    rect: vec4<f32>,
    // x: how bright (1.0 as it is, 0.0 black, 2.0 twice as bright). Used by
    // `layer` only. y: how far the rectangle is turned clockwise about its
    // center, in radians (ADR-0060). z: the screen's width / height, to
    // turn it without stretching. w: how opaque (`layer` only: 1.0 as it
    // is, 0.0 invisible; props fade on and off with it, ADR-0069).
    brightness: vec4<f32>,
    // How much of the texture is cut off (`layer` only, ADR-0077): left,
    // top, right, bottom, as fractions of it. All 0.0 (as buffers start)
    // shows all of it.
    crop: vec4<f32>,
}

@group(0) @binding(0) var overlay_texture: texture_2d<f32>;
@group(0) @binding(1) var overlay_sampler: sampler;
@group(0) @binding(2) var<uniform> overlay: OverlayParams;

// Two triangles (six vertices) covering `overlay.rect`.
@vertex
fn overlay_vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    return rectangle_corner(index);
}

@vertex
fn layer_vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    return rectangle_corner(index);
}

fn rectangle_corner(index: u32) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let uv = corners[index];
    var corner = vec2<f32>(
        mix(overlay.rect.x, overlay.rect.z, uv.x),
        mix(overlay.rect.y, overlay.rect.w, uv.y),
    );
    let angle = overlay.brightness.y;
    if (angle != 0.0) {
        // Turned in screen proportions (clip space is stretched to the
        // screen), clockwise on screen (clip space's y points up).
        let aspect = overlay.brightness.z;
        let center = vec2<f32>(
            (overlay.rect.x + overlay.rect.z) * 0.5,
            (overlay.rect.y + overlay.rect.w) * 0.5,
        );
        let offset = (corner - center) * vec2<f32>(aspect, 1.0);
        let turned = vec2<f32>(
            offset.x * cos(angle) + offset.y * sin(angle),
            -offset.x * sin(angle) + offset.y * cos(angle),
        );
        corner = center + turned / vec2<f32>(aspect, 1.0);
    }
    var output: VertexOutput;
    output.position = vec4<f32>(corner, 0.0, 1.0);
    output.uv = vec2<f32>(
        overlay.crop.x + uv.x * (1.0 - overlay.crop.x - overlay.crop.z),
        overlay.crop.y + uv.y * (1.0 - overlay.crop.y - overlay.crop.w),
    );
    return output;
}

@fragment
fn overlay_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let text = textureSample(overlay_texture, overlay_sampler, input.uv);
    // Text over a translucent dark box, so it stays readable on any slide.
    let box_color = vec4<f32>(0.0, 0.0, 0.0, 0.6);
    return text + box_color * (1.0 - text.a);
}

// A layer as it is (no box behind it), its colors scaled by the
// brightness (premultiplied, so see-through stays see-through).
@fragment
fn layer_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(overlay_texture, overlay_sampler, input.uv);
    let opacity = overlay.brightness.w;
    return vec4<f32>(min(color.rgb * overlay.brightness.x, vec3<f32>(color.a)), color.a) * opacity;
}
