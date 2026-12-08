// Draws 3D meshes with metallic-roughness materials (Cook-Torrance: GGX
// distribution, Smith geometry, Schlick's Fresnel) lit by the frame's
// lights, the sun, some spots and some point lights casting shadows. Each draw binds its own
// transforms and material through a dynamic uniform offset; the lights are
// shared by the whole frame. The `vs_shadow` entry points draw the same
// meshes into a shadow map, as its light sees them.

const PI: f32 = 3.14159265;
const MAX_LIGHTS: u32 = 16u;
// Reflectance of non-metals seen straight on.
const DIELECTRIC_REFLECTANCE: f32 = 0.04;
// Rougher than nothing, so highlights never become infinitely small.
const MIN_ROUGHNESS: f32 = 0.04;
// Keeps divisions away from zero at grazing angles.
const EPSILON: f32 = 0.0001;
// `w` of a light's position for point lights and spots; 0 is a direction.
const POINT: f32 = 1.0;
const SPOT: f32 = 2.0;
// The most spots that cast a shadow; as `MAX_SPOT_SHADOWS` of the renderer.
const MAX_SPOT_SHADOWS: u32 = 4u;
// The same for point lights, each with a cube of six faces.
const MAX_POINT_SHADOWS: u32 = 2u;
const CUBE_FACES: u32 = 6u;
// How far a point is lifted along its surface's normal before its shadow
// is looked up, in texels of the map: a lit surface must not shade itself.
const SHADOW_NORMAL_OFFSET: f32 = 1.5;
// The map is read this many texels around a point, each way, and the
// results averaged (percentage-closer filtering), so shadows have soft
// edges.
const SHADOW_FILTER_REACH: i32 = 1;

struct Draw {
    model_view_projection: mat4x4<f32>,
    model: mat4x4<f32>,
    normal_matrix: mat3x3<f32>,
    base_color: vec4<f32>,
    // metallic, roughness, unused, unused.
    surface: vec4<f32>,
    // xy: how many times the texture fits across its coordinates; zw:
    // how far it is moved after that.
    texture_place: vec4<f32>,
}

// Where the texture is read for `uv`, the mesh's coordinates.
fn placed(uv: vec2<f32>) -> vec2<f32> {
    return uv * draw.texture_place.xy + draw.texture_place.zw;
}

struct Light {
    // xyz: direction (w = 0) or position (w = 1).
    position: vec4<f32>,
    // rgb: color times intensity; a: range of point lights and spots.
    radiance: vec4<f32>,
    // xyz: where a spot points.
    axis: vec4<f32>,
    // x: cosine of the edge of a spot's cone; y: of where it starts to fade;
    // z: one more than the layer of a spot's shadow, or than the cube of a
    // point light's, 0 if it casts none.
    cone: vec4<f32>,
}

struct Lights {
    camera_position: vec4<f32>,
    ambient: vec4<f32>,
    // x: how many lights; y: one more than the place of the light that
    // casts the shadow, 0 if none does.
    count: vec4<u32>,
    lights: array<Light, MAX_LIGHTS>,
    // From the world to the sun's shadow map: x and y from -1 to 1, z its
    // depth.
    sun_view: mat4x4<f32>,
    // x: the width of one texel across the sun's map (from 0 to 1); y: in
    // the world.
    sun_texel: vec4<f32>,
    // The same for each layer of the spots' maps.
    spot_views: array<mat4x4<f32>, MAX_SPOT_SHADOWS>,
    // x: the width of one texel across the spots' maps.
    spot_texel: vec4<f32>,
    // How wide one texel of each spot's map is one world unit away from it.
    spot_spreads: vec4<f32>,
    // The faces of the point lights' cubes: +x, -x, +y, -y, +z, -z of the
    // first, then of the second.
    point_views: array<mat4x4<f32>, MAX_POINT_SHADOWS * CUBE_FACES>,
    // x: the width of one texel across their maps; y, z: how wide one
    // texel of each cube is one world unit away from its light.
    point_texel: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> draw: Draw;

@group(1) @binding(0)
var<uniform> lights: Lights;
@group(1) @binding(1)
var sun_map: texture_depth_2d_array;
@group(1) @binding(2)
var shadow_sampler: sampler_comparison;
@group(1) @binding(3)
var spot_maps: texture_depth_2d_array;
// The view from the light whose shadow map is being drawn; only the
// `vs_shadow` entry points read it.
@group(1) @binding(4)
var<uniform> caster_view: mat4x4<f32>;
@group(1) @binding(5)
var point_maps: texture_depth_2d_array;

@group(2) @binding(0)
var base_color_texture: texture_2d<f32>;
@group(2) @binding(1)
var base_color_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.clip_position = draw.model_view_projection * vec4<f32>(input.position, 1.0);
    output.world_position = (draw.model * vec4<f32>(input.position, 1.0)).xyz;
    output.world_normal = draw.normal_matrix * input.normal;
    output.uv = placed(input.uv);
    return output;
}

// The most joints a skinned draw moves; as `MAX_JOINTS` of `skinning.rs`.
const MAX_JOINTS: u32 = 128u;

struct Joints {
    // Each joint's matrix: from the mesh's space, as it was bound, to where
    // the joint takes it in the model.
    matrices: array<mat4x4<f32>, MAX_JOINTS>,
}

@group(3) @binding(0)
var<uniform> joints: Joints;

struct SkinnedVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
}

// How the joints a vertex follows bend it.
fn skin_of(input: SkinnedVertexInput) -> mat4x4<f32> {
    return joints.matrices[min(input.joints.x, MAX_JOINTS - 1u)] * input.weights.x
        + joints.matrices[min(input.joints.y, MAX_JOINTS - 1u)] * input.weights.y
        + joints.matrices[min(input.joints.z, MAX_JOINTS - 1u)] * input.weights.z
        + joints.matrices[min(input.joints.w, MAX_JOINTS - 1u)] * input.weights.w;
}

// As `vs_main`, after bending the vertex with the joints it follows.
@vertex
fn vs_skinned(input: SkinnedVertexInput) -> VertexOutput {
    let skin = skin_of(input);
    let position = skin * vec4<f32>(input.position, 1.0);
    var output: VertexOutput;
    output.clip_position = draw.model_view_projection * position;
    output.world_position = (draw.model * position).xyz;
    output.world_normal = draw.normal_matrix * (skin * vec4<f32>(input.normal, 0.0)).xyz;
    output.uv = placed(input.uv);
    return output;
}

// Where a vertex lies on the shadow map being drawn.
@vertex
fn vs_shadow(input: VertexInput) -> @builtin(position) vec4<f32> {
    return caster_view * draw.model * vec4<f32>(input.position, 1.0);
}

// As `vs_shadow`, after bending the vertex with the joints it follows.
@vertex
fn vs_shadow_skinned(input: SkinnedVertexInput) -> @builtin(position) vec4<f32> {
    let position = skin_of(input) * vec4<f32>(input.position, 1.0);
    return caster_view * draw.model * position;
}

// How much light reaches a point seen at `on_map` from a light, in
// `layer` of its `maps`, `texel` wide across them: 1 all, 0 none. The map
// is read around the point and the results averaged, so shadows have soft
// edges. Points outside the map are lit.
fn in_light(
    maps: texture_depth_2d_array,
    layer: u32,
    on_map: vec4<f32>,
    texel: f32,
) -> f32 {
    let point = on_map.xyz / on_map.w;
    if on_map.w <= 0.0 || any(abs(point.xy) > vec2<f32>(1.0)) || point.z > 1.0 {
        return 1.0;
    }
    // The map's rows go down from its top, while y goes up.
    let center = vec2<f32>(point.x * 0.5 + 0.5, 0.5 - point.y * 0.5);
    var lit = 0.0;
    for (var row = -SHADOW_FILTER_REACH; row <= SHADOW_FILTER_REACH; row++) {
        for (var column = -SHADOW_FILTER_REACH; column <= SHADOW_FILTER_REACH; column++) {
            let offset = vec2<f32>(f32(column), f32(row)) * texel;
            lit += textureSampleCompareLevel(maps, shadow_sampler, center + offset, layer, point.z);
        }
    }
    let side = f32(2 * SHADOW_FILTER_REACH + 1);
    return lit / (side * side);
}

// How much of the sun that casts a shadow reaches `position`, of a surface
// facing `normal`, lifted along it so the surface does not shade itself.
fn in_sunlight(position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let lifted = position + normal * lights.sun_texel.y * SHADOW_NORMAL_OFFSET;
    return in_light(sun_map, 0u, lights.sun_view * vec4<f32>(lifted, 1.0), lights.sun_texel.x);
}

// How much of the spot whose shadow is in `layer` reaches `position`,
// `distance` away from it: its texels, and so the lift, grow with it.
fn in_spotlight(layer: u32, position: vec3<f32>, normal: vec3<f32>, distance: f32) -> f32 {
    let texel_size = lights.spot_spreads[layer] * distance;
    let lifted = position + normal * texel_size * SHADOW_NORMAL_OFFSET;
    let on_map = lights.spot_views[layer] * vec4<f32>(lifted, 1.0);
    return in_light(spot_maps, layer, on_map, lights.spot_texel.x);
}

// Which face of a cube sees a point `away` from its center: along the
// axis it is farthest along, in the order of `point_views`.
fn cube_face(away: vec3<f32>) -> u32 {
    let size = abs(away);
    if size.x >= size.y && size.x >= size.z {
        return select(1u, 0u, away.x >= 0.0);
    }
    if size.y >= size.z {
        return select(3u, 2u, away.y >= 0.0);
    }
    return select(5u, 4u, away.z >= 0.0);
}

// How much of the point light at `center` whose shadows are in `cube`
// reaches `position`, `distance` away from it.
fn in_lamplight(
    cube: u32,
    center: vec3<f32>,
    position: vec3<f32>,
    normal: vec3<f32>,
    distance: f32,
) -> f32 {
    let spread = select(lights.point_texel.z, lights.point_texel.y, cube == 0u);
    let lifted = position + normal * spread * distance * SHADOW_NORMAL_OFFSET;
    let layer = cube * CUBE_FACES + cube_face(lifted - center);
    let on_map = lights.point_views[layer] * vec4<f32>(lifted, 1.0);
    return in_light(point_maps, layer, on_map, lights.point_texel.x);
}

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    let alpha_squared = alpha * alpha;
    let denominator = n_dot_h * n_dot_h * (alpha_squared - 1.0) + 1.0;
    return alpha_squared / (PI * denominator * denominator);
}

fn geometry_schlick(n_dot_x: f32, roughness: f32) -> f32 {
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    return n_dot_x / (n_dot_x * (1.0 - k) + k);
}

fn fresnel_schlick(cos_theta: f32, reflectance: vec3<f32>) -> vec3<f32> {
    return reflectance + (vec3<f32>(1.0) - reflectance) * pow(1.0 - cos_theta, 5.0);
}

// The light that leaves toward the camera (`view`) from light arriving
// along `to_light` with `radiance`. Scaled by PI, so a light of intensity 1
// on a white matte surface gives white.
fn reflected(
    normal: vec3<f32>,
    view: vec3<f32>,
    to_light: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
) -> vec3<f32> {
    let n_dot_l = max(dot(normal, to_light), 0.0);
    if n_dot_l <= 0.0 {
        return vec3<f32>(0.0);
    }
    let halfway = normalize(view + to_light);
    let n_dot_v = max(dot(normal, view), EPSILON);
    let n_dot_h = max(dot(normal, halfway), 0.0);
    let reflectance = mix(vec3<f32>(DIELECTRIC_REFLECTANCE), albedo, metallic);
    let fresnel = fresnel_schlick(max(dot(halfway, view), 0.0), reflectance);
    let geometry = geometry_schlick(n_dot_v, roughness) * geometry_schlick(n_dot_l, roughness);
    let specular = distribution_ggx(n_dot_h, roughness) * geometry * fresnel
        / (4.0 * n_dot_v * n_dot_l + EPSILON);
    let diffuse = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic) * albedo / PI;
    return (diffuse + specular) * radiance * n_dot_l * PI;
}

// Light that fades with the square of the distance, smoothly reaching
// zero at `range`.
fn attenuation(distance: f32, range: f32) -> f32 {
    let ratio = distance / range;
    let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
    return window * window / max(distance * distance, EPSILON);
}

// How much of a spot reaches a point seen at `cosine` from its axis: all
// inside where it starts to fade (`edges.y`), nothing beyond its edge
// (`edges.x`), smoothly between them.
fn in_cone(cosine: f32, edges: vec2<f32>) -> f32 {
    let fading = clamp((cosine - edges.x) / max(edges.y - edges.x, EPSILON), 0.0, 1.0);
    return fading * fading;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Materials without a texture get a white one.
    let color = draw.base_color * textureSample(base_color_texture, base_color_sampler, input.uv);
    let metallic = clamp(draw.surface.x, 0.0, 1.0);
    let roughness = clamp(draw.surface.y, MIN_ROUGHNESS, 1.0);
    let normal = normalize(input.world_normal);
    let view = normalize(lights.camera_position.xyz - input.world_position);
    var lit = lights.ambient.rgb * color.rgb;
    for (var index = 0u; index < min(lights.count.x, MAX_LIGHTS); index++) {
        let light = lights.lights[index];
        var to_light = -light.position.xyz;
        var radiance = light.radiance.rgb;
        var distance = 0.0;
        if light.position.w >= POINT {
            let offset = light.position.xyz - input.world_position;
            distance = length(offset);
            to_light = offset / max(distance, EPSILON);
            radiance = radiance * attenuation(distance, light.radiance.a);
        }
        if light.position.w == SPOT {
            radiance = radiance * in_cone(dot(-to_light, light.axis.xyz), light.cone.xy);
            if light.cone.z > 0.0 {
                let layer = min(u32(light.cone.z) - 1u, MAX_SPOT_SHADOWS - 1u);
                radiance = radiance * in_spotlight(layer, input.world_position, normal, distance);
            }
        }
        if light.position.w == POINT && light.cone.z > 0.0 {
            let cube = min(u32(light.cone.z) - 1u, MAX_POINT_SHADOWS - 1u);
            let center = light.position.xyz;
            radiance = radiance * in_lamplight(cube, center, input.world_position, normal, distance);
        }
        if index + 1u == lights.count.y {
            radiance = radiance * in_sunlight(input.world_position, normal);
        }
        lit += reflected(normal, view, to_light, radiance, color.rgb, metallic, roughness);
    }
    return vec4<f32>(lit, color.a);
}
