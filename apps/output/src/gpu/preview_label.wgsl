// A line of text at the top of a pop-out preview: white text on a
// transparent background, drawn in one color.

struct LabelParams {
    // Left, top, right and bottom, in clip space.
    rect: vec4<f32>,
    // rgb: the color, already in the surface's color space. a: unused.
    color: vec4<f32>,
}

@group(0) @binding(0) var label_texture: texture_2d<f32>;
@group(0) @binding(1) var label_sampler: sampler;
@group(0) @binding(2) var<uniform> label: LabelParams;

struct LabelVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// Two triangles covering the label's rectangle.
@vertex
fn label_vertex(@builtin(vertex_index) index: u32) -> LabelVertex {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index];
    var output: LabelVertex;
    output.position = vec4<f32>(
        mix(label.rect.x, label.rect.z, corner.x),
        mix(label.rect.y, label.rect.w, corner.y),
        0.0,
        1.0,
    );
    output.uv = corner;
    return output;
}

@fragment
fn label_fragment(input: LabelVertex) -> @location(0) vec4<f32> {
    let coverage = textureSample(label_texture, label_sampler, input.uv).a;
    // Premultiplied.
    return vec4<f32>(label.color.rgb * coverage, coverage);
}
