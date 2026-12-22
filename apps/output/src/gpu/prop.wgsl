// OpenPresenter's prop shader (ADR-0014): draws a prop (a premultiplied-alpha
// texture the size of the screen) part of the way on, with a fade, card,
// wipe, push or confetti. Joined to the end of shader.wgsl, whose overlay
// bindings, moving frame and confetti it uses.

@vertex
fn prop_vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    return full_screen(index);
}

fn sample_prop(point: vec2<f32>, direction: i32) -> vec4<f32> {
    return textureSampleLevel(overlay_texture, overlay_sampler, from_moving(point, direction), 0.0);
}

// A prop part of the way on, over what is showing. Going off runs the
// same transition backwards (the amount goes down), so a prop that came
// in from the right leaves to the right.
@fragment
fn prop_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let on = overlay.rect.x;
    let kind = i32(overlay.rect.y + 0.5);
    let direction = i32(overlay.rect.z + 0.5);
    let point = to_moving(input.uv, direction);
    switch kind {
        // Card and push: it slides in (with nothing under it to push).
        case 1, 4: {
            let edge = 1.0 - on;
            if (point.x < edge) {
                return vec4<f32>(0.0);
            }
            return sample_prop(vec2<f32>(point.x - edge, point.y), direction);
        }
        // Wipe: a soft edge a tenth of the screen wide sweeps across.
        case 2: {
            let band = 0.1;
            let travelled = 1.0 - point.x;
            let shown = smoothstep(0.0, 1.0, clamp((on * (1.0 + band) - travelled) / band, 0.0, 1.0));
            return sample_prop(point, direction) * shown;
        }
        // Confetti: it falls away in pieces going off, and the pieces fly
        // back together coming on.
        case 5: {
            let piece = confetti(input.uv, 1.0 - on, overlay.rect.w);
            if (piece.w < 0.5) {
                return vec4<f32>(0.0);
            }
            let color = textureSampleLevel(overlay_texture, overlay_sampler, piece.xy, 0.0);
            return vec4<f32>(color.rgb * piece.z, color.a);
        }
        default: {
            return textureSampleLevel(overlay_texture, overlay_sampler, input.uv, 0.0) * on;
        }
    }
}
