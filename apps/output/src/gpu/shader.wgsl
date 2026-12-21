// OpenPresenter output shaders.
//
// `crossfade`: draws a full-screen transition between two slide textures:
//              a fade, card, wipe, block, push or confetti (ADR-0002).
// `overlay`: draws one premultiplied-alpha texture in a rectangle (debug overlay).
// `layer`: draws one premultiplied-alpha texture in a rectangle as it is, at a
//          brightness (a slide's layers and its video, ADR-0011).
// `prop`: draws a prop part of the way on (in prop.wgsl, joined to this
//         file when the shaders are built).

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// ---------------------------------------------------------------------------
// Crossfade
// ---------------------------------------------------------------------------

struct CrossfadeParams {
    // x: how far from `from_texture` (0.0) to `to_texture` (1.0). y: the
    // kind (0 fade, 1 card, 2 wipe, 3 block, 4 push, 5 confetti). z: the way the new
    // slide travels (0 left, 1 right, 2 up, 3 down). w: the screen's width
    // / height.
    amount: vec4<f32>,
}

@group(0) @binding(0) var from_texture: texture_2d<f32>;
@group(0) @binding(1) var to_texture: texture_2d<f32>;
@group(0) @binding(2) var slide_sampler: sampler;
@group(0) @binding(3) var<uniform> crossfade: CrossfadeParams;

// One triangle that covers the whole screen; no vertex buffer needed.
@vertex
fn crossfade_vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    return full_screen(index);
}

fn full_screen(index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var output: VertexOutput;
    output.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

// The transitions are worked out as if the new slide always travels left
// (it comes in from the right): a screen point is turned into that frame,
// and the points to sample are turned back.
fn to_moving(uv: vec2<f32>, direction: i32) -> vec2<f32> {
    switch direction {
        case 1: { return vec2<f32>(1.0 - uv.x, uv.y); }
        case 2: { return vec2<f32>(uv.y, uv.x); }
        case 3: { return vec2<f32>(1.0 - uv.y, uv.x); }
        default: { return uv; }
    }
}

fn from_moving(point: vec2<f32>, direction: i32) -> vec2<f32> {
    switch direction {
        case 1: { return vec2<f32>(1.0 - point.x, point.y); }
        case 2: { return vec2<f32>(point.y, point.x); }
        case 3: { return vec2<f32>(point.y, 1.0 - point.x); }
        default: { return point; }
    }
}

fn sample_from(point: vec2<f32>, direction: i32) -> vec4<f32> {
    return textureSampleLevel(from_texture, slide_sampler, from_moving(point, direction), 0.0);
}

fn sample_to(point: vec2<f32>, direction: i32) -> vec4<f32> {
    return textureSampleLevel(to_texture, slide_sampler, from_moving(point, direction), 0.0);
}

// Block: both slides are faces of a box seen from in front, the old one
// facing the viewer. It turns a quarter turn about its middle, so the new
// face (on its right) comes round to the front, and moves back as it turns
// so its near edge stays inside the screen. `width` is the face's width
// over its height, in the moving frame.
fn block(point: vec2<f32>, t: f32, direction: i32, width: f32) -> vec4<f32> {
    let half = width;
    let angle = t * 1.5707964;
    let back = 0.45 * half * sin(t * 3.1415927);
    let center = vec3<f32>(0.0, 0.0, -half - back);
    // The eye: far enough back that the front face fills the screen at
    // the start and the end.
    let eye = vec3<f32>(0.0, 0.0, 4.0);
    let screen = vec3<f32>((point.x * 2.0 - 1.0) * half, 1.0 - point.y * 2.0, 0.0);
    let ray = screen - eye;
    let turn_cos = cos(angle);
    let turn_sin = sin(angle);
    // The old face's outward direction and its rightward one, turned.
    let old_normal = vec3<f32>(-turn_sin, 0.0, turn_cos);
    let old_right = vec3<f32>(turn_cos, 0.0, turn_sin);
    let new_normal = vec3<f32>(turn_cos, 0.0, turn_sin);
    let new_right = vec3<f32>(turn_sin, 0.0, -turn_cos);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    var nearest = 1.0e9;
    for (var face = 0; face < 2; face++) {
        let normal = select(new_normal, old_normal, face == 0);
        let right = select(new_right, old_right, face == 0);
        let facing = dot(ray, normal);
        if (facing >= 0.0) {
            continue;
        }
        let middle = center + normal * half;
        let distance = dot(middle - eye, normal) / facing;
        let hit = eye + ray * distance;
        let across = dot(hit - middle, right) / half;
        let up = hit.y;
        if (distance < nearest && abs(across) <= 1.0 && abs(up) <= 1.0) {
            nearest = distance;
            let face_point = vec2<f32>((across + 1.0) * 0.5, (1.0 - up) * 0.5);
            // A little darker as a face turns away from the front, as a
            // lit box would be (exactly as it is when facing the front).
            let light = mix(0.55, 1.0, max(normal.z, 0.0));
            let sampled = select(sample_to(face_point, direction), sample_from(face_point, direction), face == 0);
            color = vec4<f32>(sampled.rgb * light, sampled.a);
        }
    }
    return color;
}

// A number from 0 to 1 that looks random: the same for the same piece and
// `salt`, so each piece keeps its own way of falling.
// Whole-number mixing, far cheaper on a GPU than the usual sine trick.
fn scatter(piece: vec2<f32>, salt: f32) -> f32 {
    var mixed = (u32(piece.x) * 73856093u) ^ (u32(piece.y) * 19349663u) ^ (u32(salt) * 83492791u);
    mixed = (mixed ^ (mixed >> 16u)) * 0x7feb352du;
    mixed = (mixed ^ (mixed >> 15u)) * 0x846ca68bu;
    mixed = mixed ^ (mixed >> 16u);
    return f32(mixed) / 4294967295.0;
}

// Confetti: the old slide breaks into small squares that start at
// different moments, tumble and fall away, showing the new slide behind.
// Worked out in squares (a piece is 1 x 1). A pixel looks only at the
// pieces that can be over it: from rows that can have fallen this far by
// now, in its column and the nearer one beside it (a piece drifts a
// quarter of a square, and a turned square reaches 0.71 from its middle:
// less than half a square into the next column); most are left at once,
// by how far they have fallen.
//
// Returns the piece over `uv`, if any: where in the breaking image to
// look (x, y), how bright it is there (z), and 1.0 (w); w is 0.0 where no
// piece is (what is behind shows).
fn confetti(uv: vec2<f32>, t: f32, aspect: f32) -> vec4<f32> {
    let rows = 14.0;
    let columns = max(round(rows * aspect), 1.0);
    let cell = vec2<f32>(1.0 / columns, 1.0 / rows);
    let point = uv / cell;
    let column = floor(point.x);
    // The one column beside it a piece can reach from: the nearer side.
    let beside = select(column + 1.0, column - 1.0, fract(point.x) < 0.5);
    let latest = 0.45;
    let longest = (rows + 2.0) * 2.0;
    // How far the latest piece and the earliest have fallen by now: rows
    // whose pieces can't be here are skipped.
    let slowest = clamp((t - latest) / (1.0 - latest), 0.0, 1.0);
    let fastest = clamp(t / (1.0 - latest), 0.0, 1.0);
    let lowest = min(floor(point.y + 0.75 - slowest * slowest * (rows + 2.0)), rows - 1.0);
    let highest = max(floor(point.y - 0.75 - fastest * fastest * longest), 0.0);
    for (var side = 0; side < 2; side++) {
        let c = select(beside, column, side == 0);
        if (c < 0.0 || c >= columns) {
            continue;
        }
        for (var r = lowest; r >= highest; r -= 1.0) {
            let piece = vec2<f32>(c, r);
            let u = clamp((t - scatter(piece, 0.0) * latest) / (1.0 - latest), 0.0, 1.0);
            // Far enough by the end to be off the screen.
            let fall = u * u * (rows + 2.0) * (1.0 + scatter(piece, 1.0));
            let middle_y = r + 0.5 + fall;
            if (abs(point.y - middle_y) > 0.75) {
                continue;
            }
            let drift = sin(u * 6.2831853 * (0.5 + scatter(piece, 2.0))) * 0.25;
            let spin = u * (scatter(piece, 3.0) * 2.0 - 1.0) * 6.2831853;
            let flip = u * (1.0 + 2.0 * scatter(piece, 4.0)) * 3.1415927;
            let offset = point - vec2<f32>(c + 0.5 + drift, middle_y);
            let spin_cos = cos(spin);
            let spin_sin = sin(spin);
            // Flipping over shows it narrower, and darker edge-on.
            let width = abs(cos(flip));
            if (width < 0.02) {
                continue;
            }
            let local = vec2<f32>(
                (spin_cos * offset.x + spin_sin * offset.y) / width,
                -spin_sin * offset.x + spin_cos * offset.y,
            );
            if (abs(local.x) <= 0.5 && abs(local.y) <= 0.5) {
                let source = (piece + vec2<f32>(0.5, 0.5) + local) * cell;
                return vec4<f32>(source, mix(0.6, 1.0, width), 1.0);
            }
        }
    }
    return vec4<f32>(0.0);
}

@fragment
fn crossfade_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let t = crossfade.amount.x;
    let kind = i32(crossfade.amount.y + 0.5);
    let direction = i32(crossfade.amount.z + 0.5);
    if (kind == 0) {
        let from_color = textureSampleLevel(from_texture, slide_sampler, input.uv, 0.0);
        let to_color = textureSampleLevel(to_texture, slide_sampler, input.uv, 0.0);
        return mix(from_color, to_color, t);
    }
    if (kind == 5) {
        let piece = confetti(input.uv, t, crossfade.amount.w);
        if (piece.w < 0.5) {
            return textureSampleLevel(to_texture, slide_sampler, input.uv, 0.0);
        }
        let old = textureSampleLevel(from_texture, slide_sampler, piece.xy, 0.0);
        return vec4<f32>(old.rgb * piece.z, old.a);
    }
    let point = to_moving(input.uv, direction);
    // Where the new slide's leading edge is.
    let edge = 1.0 - t;
    switch kind {
        // Card: the new slide slides in over the old, which stays, with a
        // soft shadow ahead of it.
        case 1: {
            if (point.x >= edge) {
                return sample_to(vec2<f32>(point.x - edge, point.y), direction);
            }
            let ahead = edge - point.x;
            let strength = 0.35 * min(1.0, t * 8.0) * min(1.0, (1.0 - t) * 8.0);
            let shade = 1.0 - strength * (1.0 - smoothstep(0.0, 0.04, ahead));
            let old = sample_from(point, direction);
            return vec4<f32>(old.rgb * shade, old.a);
        }
        // Wipe: a soft edge a tenth of the screen wide sweeps across.
        case 2: {
            let band = 0.1;
            let travelled = 1.0 - point.x;
            let shown = smoothstep(0.0, 1.0, clamp((t * (1.0 + band) - travelled) / band, 0.0, 1.0));
            return mix(sample_from(point, direction), sample_to(point, direction), shown);
        }
        case 3: {
            let aspect = crossfade.amount.w;
            let width = select(aspect, 1.0 / aspect, direction >= 2);
            return block(point, t, direction, width);
        }
        // Push: the new slide pushes the old one off.
        default: {
            if (point.x < edge) {
                return sample_from(vec2<f32>(point.x + t, point.y), direction);
            }
            return sample_to(vec2<f32>(point.x - edge, point.y), direction);
        }
    }
}

// ---------------------------------------------------------------------------
// Overlay
// ---------------------------------------------------------------------------

struct OverlayParams {
    // Left, top, right, bottom in clip space (-1..1, y up).
    rect: vec4<f32>,
    // x: how bright (1.0 as it is, 0.0 black, 2.0 twice as bright). Used by
    // `layer` only. y: how far the rectangle is turned clockwise about its
    // center, in radians (ADR-0005). z: the screen's width / height, to
    // turn it without stretching. w: how opaque (`layer` only: 1.0 as it
    // is, 0.0 invisible).
    //
    // `prop` covers the whole screen and reads `rect` instead as: x how
    // far on (0.0 off, 1.0 on), y the kind (0 fade, 1 card, 2 wipe,
    // 4 push, 5 confetti, as `crossfade`), z the way it travels as it
    // comes on (as `crossfade`), w the screen's width / height.
    brightness: vec4<f32>,
    // How much of the texture is cut off (`layer` only, ADR-0006): left,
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
