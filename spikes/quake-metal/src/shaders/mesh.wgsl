// quake-metal 3D mesh shader (wgpu / Metal via naga).
//
// Vertex layout (must match renderer::MeshVertex, bytemuck Pod):
//   @location(0) pos: vec3f
//   @location(1) normal: vec3f
//   @location(2) uv: vec2f        (tile-space, tiled by face size / 64)
//   @location(3) tile: f32        (atlas tile id 0..5)
//   @location(4) light: vec3f     (baked RGB lighting)
//
// Uniforms: view-proj matrix, camera position, fog params, atlas tiling.

struct Camera {
    view_proj: mat4x4f,
    cam_pos: vec4f,        // xyz = position, w = unused
    fog_color: vec4f,      // rgb = fog color, a = fog fade rate (1 / range)
    fog_params: vec4f,     // x = fog start distance, yzw = unused
    lava_glow: vec4f,      // rgb = glow color, a = glow strength
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var atlas_tex: texture_2d<f32>;
@group(0) @binding(2) var atlas_samp: sampler;

struct VertexInput {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tile: f32,
    @location(4) light: vec3f,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4f,
    @location(0) world_pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tile: f32,
    @location(4) light: vec3f,
};

// Atlas is 4 columns x 2 rows of 64x64 tiles.
const ATLAS_COLS: f32 = 4.0;
const ATLAS_ROWS: f32 = 2.0;
const TILE_PX: f32 = 64.0;
const ATLAS_PX_X: f32 = TILE_PX * ATLAS_COLS;
const ATLAS_PX_Y: f32 = TILE_PX * ATLAS_ROWS;

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_pos = camera.view_proj * vec4f(input.pos, 1.0);
    out.world_pos = input.pos;
    out.normal = input.normal;
    out.uv = input.uv;
    out.tile = input.tile;
    out.light = input.light;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    // Map tile id -> atlas cell, then offset within the cell by tiled UVs.
    let col: f32 = input.tile - floor(input.tile / ATLAS_COLS) * ATLAS_COLS;
    let row: f32 = floor(input.tile / ATLAS_COLS);
    let tile_origin = vec2f(col, row) * vec2f(TILE_PX, TILE_PX);

    // uv is in tile-space (0..1 per 64 units), tiled across the face.
    let local_px = fract(input.uv) * TILE_PX;
    let atlas_px = tile_origin + local_px;
    let atlas_uv = atlas_px / vec2f(ATLAS_PX_X, ATLAS_PX_Y);

    var albedo = textureSample(atlas_tex, atlas_samp, atlas_uv).rgb;

    // Baked vertex lighting.
    var color = albedo * input.light;

    // Warm lava glow: brighten downward-facing surfaces near the lava pit.
    let glow_dir = normalize(vec3f(-176.0, -80.0, 24.0) - input.world_pos);
    let glow_dist = length(vec3f(-176.0, -80.0, 24.0) - input.world_pos);
    let glow_atten = clamp(1.0 - glow_dist / 220.0, 0.0, 1.0);
    let lava_contribution = max(dot(input.normal, glow_dir), 0.0) * glow_atten;
    color += camera.lava_glow.rgb * camera.lava_glow.a * lava_contribution * albedo;

    // Distance fog: no fog before `fog_params.x` (start), then fades in over
    // a range controlled by `fog_color.a` (fade rate = 1 / range). This keeps
    // the near/mid arena crisp while softly hazying the far bridge/lava room.
    let dist = length(camera.cam_pos.xyz - input.world_pos);
    let fog = clamp((dist - camera.fog_params.x) * camera.fog_color.a, 0.0, 1.0);
    color = mix(color, camera.fog_color.rgb, fog);

    return vec4f(color, 1.0);
}
