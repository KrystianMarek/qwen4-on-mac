// quake-metal 2D HUD overlay shader (rendered in NDC after the 3D pass).
//
// The HUD is drawn as axis-aligned quads in NDC space (-1..1) with a simple
// orthographic projection. Each HUD element is a colored rectangle; the
// crosshair is two thin quads. Baked lighting is white (UI is unlit).
//
// Vertex layout:
//   @location(0) pos: vec2f   (NDC x,y)
//   @location(1) color: vec4f (rgba)

struct VertexInput {
    @location(0) pos: vec2f,
    @location(1) color: vec4f,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4f,
    @location(0) color: vec4f,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // NDC passthrough (z=0, w=1). Depth test is disabled for the HUD pass.
    out.clip_pos = vec4f(input.pos, 0.0, 1.0);
    out.color = input.color;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    return input.color;
}
