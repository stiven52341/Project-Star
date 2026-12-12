//! Tests that draw on a real GPU, without a window, and read the pixels back.
//!
//! Ignored by default, since CI machines may have no GPU; run them with
//! `cargo test -p star_render -- --ignored`.

use std::f32::consts::FRAC_PI_2;

use star_assets::CompressionQuality;
use star_math::{Mat4, Vec2, Vec3};

use crate::compressed_texture::compression_features;
use crate::scene_renderer::SceneRenderer;
use crate::{
    AmbientLight, BlockFormat, Camera, Color, DirectionalLight, FitMode, Frame, Image, LightShadow,
    Material, MeshData, PointLight, ScreenFit, ShadowResolution, ShadowSettings, Sprite,
    TextureFilter, TextureId, TextureOptions,
};

/// Width and height of the target, in pixels.
const SIZE: u32 = 8;
/// Stores the values unchanged, so the expected bytes are easy to write.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The camera shows from -1 to 1 in both axes on the square target.
const VIEW_HEIGHT: f32 = 2.0;
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

struct Gpu {
    scene: SceneRenderer,
    target: wgpu::Texture,
}

impl Gpu {
    fn new() -> Self {
        Self::on(wgpu::Backends::all())
    }

    /// As [`Gpu::new`], on one of `backends`.
    fn on(backends: wgpu::Backends) -> Self {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("these tests need a GPU");
        let descriptor = wgpu::DeviceDescriptor {
            required_features: compression_features(&adapter),
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).unwrap();
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test target"),
            size: extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            scene: SceneRenderer::new(device, queue, FORMAT, SIZE, SIZE),
            target,
        }
    }

    /// A texture of `width` x `height` pixels with the given colors.
    fn texture(&mut self, width: u32, height: u32, pixels: &[[u8; 4]]) -> TextureId {
        let image = Image::from_rgba8(width, height, pixels.as_flattened().to_vec()).unwrap();
        self.scene
            .create_texture(&image, TextureFilter::Pixelated)
            .unwrap()
    }

    /// Draws `sprites` and returns the pixels of the target, row by row.
    fn draw(&mut self, sprites: &[Sprite]) -> Vec<[u8; 4]> {
        let mut frame = Frame::new();
        frame.set_camera(Camera::new_2d(VIEW_HEIGHT));
        for sprite in sprites {
            frame.draw_sprite(*sprite);
        }
        self.render(&frame)
    }

    /// Draws `frame` and returns the pixels of the target, row by row.
    fn render(&mut self, frame: &Frame) -> Vec<[u8; 4]> {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.scene.render(&view, (SIZE, SIZE), frame).unwrap();
        self.read_target()
    }

    fn read_target(&self) -> Vec<[u8; 4]> {
        let device = self.scene.device();
        let padded_row = (SIZE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test readback"),
            size: u64::from(padded_row * SIZE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: None,
                },
            },
            extent(),
        );
        self.scene.queue().submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        bytes
            .chunks(padded_row as usize)
            .flat_map(|row| row[..(SIZE * 4) as usize].as_chunks::<4>().0)
            .copied()
            .collect()
    }
}

const fn extent() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 1,
    }
}

/// The pixel at `column`, `row` (from the top-left corner).
fn pixel(pixels: &[[u8; 4]], column: u32, row: u32) -> [u8; 4] {
    pixels[(row * SIZE + column) as usize]
}

/// A sprite that covers the whole target.
fn full_screen(texture: TextureId) -> Sprite {
    Sprite::new(texture, Vec2::ZERO, Vec2::new(VIEW_HEIGHT, VIEW_HEIGHT))
}

#[test]
#[ignore = "needs a GPU"]
fn textures_know_their_size_in_pixels() {
    let mut gpu = Gpu::new();
    let texture = gpu.texture(2, 1, &[[0, 0, 0, 255], [255, 255, 255, 255]]);

    assert_eq!(gpu.scene.texture_size(texture), Some([2, 1]));
    assert_eq!(gpu.scene.texture_size(TextureId(99)), None);
}

#[test]
#[ignore = "needs a GPU"]
fn games_with_bars_are_drawn_in_their_shape_with_black_around() {
    let mut gpu = Gpu::new();
    gpu.scene
        .fit_screen(ScreenFit::new(FitMode::Bars, (2, 1)))
        .unwrap();
    let white = gpu.texture(1, 1, &[[255; 4]]);

    // The view is twice as wide as tall: the sprite covers all of it.
    let whole_view = Sprite::new(white, Vec2::ZERO, Vec2::new(2.0 * VIEW_HEIGHT, VIEW_HEIGHT));

    let pixels = gpu.draw(&[whole_view.with_color(Color::rgb(1.0, 0.0, 0.0))]);

    let rows: Vec<&[[u8; 4]]> = pixels.chunks(SIZE as usize).collect();
    let quarter = SIZE as usize / 4;
    for (index, row) in rows.iter().enumerate() {
        let expected = if (quarter..SIZE as usize - quarter).contains(&index) {
            RED
        } else {
            BLACK
        };
        assert!(
            row.iter().all(|&pixel| pixel == expected),
            "row {index}: {row:?}"
        );
    }
}

#[test]
#[ignore = "needs a GPU"]
fn sprites_are_tinted_by_their_color() {
    let mut gpu = Gpu::new();
    let white = gpu.texture(1, 1, &[[255; 4]]);

    let pixels = gpu.draw(&[full_screen(white).with_color(Color::rgb(1.0, 0.0, 0.0))]);

    assert!(pixels.iter().all(|&pixel| pixel == RED));
}

#[test]
#[ignore = "needs a GPU"]
fn targets_of_other_sizes_are_drawn_with_their_own_depth() {
    let mut gpu = Gpu::new();
    let white = gpu.texture(1, 1, &[[255; 4]]);
    let bigger = SIZE * 2;
    let device = gpu.scene.device().clone();
    let other = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("other target"),
            size: wgpu::Extent3d {
                width: bigger,
                height: bigger,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default());
    let depth = crate::depth::DepthBuffer::new(&device, bigger, bigger);
    let mut frame = Frame::new();
    frame.set_camera(Camera::new_2d(VIEW_HEIGHT));
    frame.draw_sprite(full_screen(white).with_color(Color::rgb(0.0, 0.0, 1.0)));

    gpu.scene
        .render_with_depth(&other, Some(depth.view()), (bigger, bigger), &frame)
        .unwrap();
    let pixels = gpu.draw(&[full_screen(white).with_color(Color::rgb(1.0, 0.0, 0.0))]);

    assert!(
        pixels.iter().all(|&pixel| pixel == RED),
        "each frame keeps its own sprites"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn overlays_are_drawn_over_everything_in_window_pixels() {
    let mut gpu = Gpu::new();
    let white = gpu.texture(1, 1, &[[255; 4]]);
    let mut frame = Frame::new();
    // Far from the overlays, and in the dark: neither reaches them.
    frame.set_camera(Camera::centered_2d(Vec2::new(50.0, 50.0), VIEW_HEIGHT));
    frame.set_ambient_light_2d(AmbientLight::NONE);
    let half = f32::from(u8::try_from(SIZE / 2).unwrap());
    let corner = Sprite::new(white, Vec2::ZERO, Vec2::new(half, half))
        .with_anchor(Vec2::new(0.0, 1.0))
        .with_color(Color::rgb(0.0, 0.0, 1.0));
    frame.draw_overlay(corner);

    let pixels = gpu.render(&frame);

    assert_eq!(pixel(&pixels, 0, 0), BLUE, "the top-left corner");
    assert_eq!(pixel(&pixels, SIZE / 2 - 1, SIZE / 2 - 1), BLUE);
    assert_ne!(pixel(&pixels, SIZE / 2, SIZE / 2), BLUE, "only the corner");
    assert_ne!(pixel(&pixels, 0, SIZE - 1), BLUE, "not the bottom");
}

/// A white full-screen sprite in the dark, lit by `light`: the red of its
/// left edge, center and right edge (the screen is two units wide).
fn lit_sprite(light: impl Into<crate::Light2d>) -> [u8; 3] {
    let mut gpu = Gpu::new();
    let white = gpu.texture(1, 1, &[[255; 4]]);
    let mut frame = Frame::new();
    frame.set_camera(Camera::new_2d(VIEW_HEIGHT));
    frame.set_ambient_light_2d(AmbientLight::NONE);
    frame.add_light_2d(light);
    frame.draw_sprite(full_screen(white));
    let pixels = gpu.render(&frame);
    let middle = SIZE / 2;
    [0, middle, SIZE - 1].map(|column| pixel(&pixels, column, middle)[0])
}

#[test]
#[ignore = "needs a GPU"]
fn sprites_show_their_own_colors_without_2d_lights() {
    let mut gpu = Gpu::new();
    let white = gpu.texture(1, 1, &[[255; 4]]);

    let pixels = gpu.draw(&[full_screen(white)]);

    assert!(pixels.iter().all(|&pixel| pixel == [255; 4]));
}

#[test]
#[ignore = "needs a GPU"]
fn point_lights_2d_fade_towards_their_range() {
    let [left, center, right] = lit_sprite(crate::PointLight2d {
        position: Vec2::ZERO,
        color: Color::WHITE,
        intensity: 1.0,
        range: 0.9,
    });

    assert!(center > 200, "{center}");
    assert_eq!((left, right), (0, 0));
}

#[test]
#[ignore = "needs a GPU"]
fn spots_2d_light_inside_their_cone_only() {
    let [left, _, right] = lit_sprite(crate::SpotLight2d {
        position: Vec2::ZERO,
        direction: Vec2::new(1.0, 0.0),
        color: Color::WHITE,
        intensity: 4.0,
        range: 10.0,
        angle: crate::DEFAULT_SPOT_ANGLE,
        blend: 0.0,
    });

    assert!(right > 0, "{right}");
    assert_eq!(left, 0);
}

#[test]
#[ignore = "needs a GPU"]
fn sprites_show_their_texture_the_right_way_up() {
    let mut gpu = Gpu::new();
    // Green on top, blue below.
    let texture = gpu.texture(1, 2, &[GREEN, BLUE]);

    let pixels = gpu.draw(&[full_screen(texture)]);

    assert_eq!(pixel(&pixels, 4, 0), GREEN);
    assert_eq!(pixel(&pixels, 4, SIZE - 1), BLUE);
}

#[test]
#[ignore = "needs a GPU"]
fn higher_layers_are_drawn_on_top() {
    let mut gpu = Gpu::new();
    let red = gpu.texture(1, 1, &[RED]);
    let blue = gpu.texture(1, 1, &[BLUE]);

    let pixels = gpu.draw(&[full_screen(red).with_layer(1), full_screen(blue)]);

    assert_eq!(pixel(&pixels, 4, 4), RED);
}

#[test]
#[ignore = "needs a GPU"]
fn sprites_only_cover_their_area() {
    let mut gpu = Gpu::new();
    let red = gpu.texture(1, 1, &[RED]);
    // The left half of the screen.
    let left_half = Sprite::new(red, Vec2::new(-0.5, 0.0), Vec2::new(1.0, 2.0));

    let pixels = gpu.draw(&[left_half]);

    assert_eq!(pixel(&pixels, 1, 4), RED);
    assert_eq!(pixel(&pixels, SIZE - 2, 4), [0, 0, 0, 255]);
}

#[test]
#[ignore = "needs a GPU"]
fn many_sprites_grow_the_buffers() {
    let mut gpu = Gpu::new();
    let red = gpu.texture(1, 1, &[RED]);
    let sprites = vec![full_screen(red); 1000];

    let pixels = gpu.draw(&sprites);

    assert_eq!(pixel(&pixels, 4, 4), RED);
}

#[test]
#[ignore = "needs a GPU"]
fn replaced_textures_show_their_new_image() {
    let mut gpu = Gpu::new();
    let texture = gpu.texture(1, 1, &[RED]);
    let blue_and_green = Image::from_rgba8(2, 1, [BLUE, GREEN].as_flattened().to_vec()).unwrap();

    gpu.scene
        .replace_texture(texture, &blue_and_green, TextureFilter::Pixelated)
        .unwrap();
    let pixels = gpu.draw(&[full_screen(texture)]);

    assert_eq!(pixel(&pixels, 0, 0), BLUE);
    assert_eq!(pixel(&pixels, SIZE - 1, 0), GREEN);
    assert!(
        gpu.scene
            .replace_texture(TextureId(7), &blue_and_green, TextureFilter::Smooth)
            .is_err()
    );
}

#[test]
#[ignore = "needs a GPU"]
fn unknown_textures_are_an_error() {
    let mut gpu = Gpu::new();
    let mut frame = Frame::new();
    frame.draw_sprite(full_screen(TextureId(7)));
    let view = gpu
        .target
        .create_view(&wgpu::TextureViewDescriptor::default());

    assert!(gpu.scene.render(&view, (SIZE, SIZE), &frame).is_err());
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// A frame that looks at the origin from 5 units away along z, lit by an
/// ambient light that shows colors as they are.
fn frame_3d() -> Frame {
    let mut frame = Frame::new();
    frame.set_camera(Camera::new_3d(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO));
    frame.set_ambient_light(AmbientLight::new(Color::WHITE, 1.0));
    frame
}

/// A white square 2 units wide, facing up.
fn plane(gpu: &mut Gpu) -> crate::Mesh3dId {
    gpu.scene
        .create_mesh_3d(&MeshData::plane(Vec2::new(2.0, 2.0)).unwrap())
        .unwrap()
}

/// Turns a plane to face the camera of [`frame_3d`].
const FACE_THE_CAMERA: f32 = FRAC_PI_2;
const MATTE_WHITE: Material = Material::new(Color::WHITE).with_roughness(1.0);

#[test]
#[ignore = "needs a GPU"]
fn meshes_3d_show_their_material() {
    let mut gpu = Gpu::new();
    let cube = gpu
        .scene
        .create_mesh_3d(&MeshData::cube(Vec3::ONE).unwrap())
        .unwrap();
    let mut frame = frame_3d();
    frame.draw_mesh_3d(
        cube,
        Material::new(Color::rgb(1.0, 0.0, 0.0)),
        Mat4::from_rotation_y(0.5),
    );

    let pixels = gpu.render(&frame);

    assert_eq!(pixel(&pixels, SIZE / 2, SIZE / 2), RED);
    assert_eq!(pixel(&pixels, 0, 0), BLACK);
}

#[test]
#[ignore = "needs a GPU"]
fn the_back_of_3d_meshes_is_not_drawn() {
    let mut gpu = Gpu::new();
    let plane = plane(&mut gpu);
    let green = Material::new(Color::rgb(0.0, 1.0, 0.0));
    let mut center = |turn: f32| {
        let mut frame = frame_3d();
        frame.draw_mesh_3d(plane, green, Mat4::from_rotation_x(turn));
        pixel(&gpu.render(&frame), SIZE / 2, SIZE / 2)
    };

    // Turned to face the camera, then away from it.
    assert_eq!(center(FACE_THE_CAMERA), GREEN);
    assert_eq!(center(-FACE_THE_CAMERA), BLACK);
}

/// The red of the center of a matte white square facing the camera, lit
/// only by `light`.
fn lit_center(light: impl Into<crate::Light>) -> u8 {
    let mut gpu = Gpu::new();
    let plane = plane(&mut gpu);
    let mut frame = frame_3d();
    frame.set_ambient_light(AmbientLight::NONE);
    frame.add_light(light);
    frame.draw_mesh_3d(plane, MATTE_WHITE, Mat4::from_rotation_x(FACE_THE_CAMERA));
    pixel(&gpu.render(&frame), SIZE / 2, SIZE / 2)[0]
}

#[test]
#[ignore = "needs a GPU"]
fn surfaces_facing_a_light_are_lit_and_the_others_are_not() {
    let sun = |direction| DirectionalLight {
        direction,
        color: Color::WHITE,
        intensity: 1.0,
        shadow: LightShadow::NONE,
    };

    let facing = lit_center(sun(Vec3::new(0.0, 0.0, -1.0)));
    let behind = lit_center(sun(Vec3::new(0.0, 0.0, 1.0)));

    assert!(facing > 230, "{facing}");
    assert_eq!(behind, 0);
}

#[test]
#[ignore = "needs a GPU"]
fn point_lights_fade_with_distance_and_end_at_their_range() {
    let lamp = |distance: f32, range: f32| PointLight {
        position: Vec3::new(0.0, 0.0, distance),
        color: Color::WHITE,
        intensity: 1.0,
        range,
        shadow: LightShadow::NONE,
    };

    let near = lit_center(lamp(0.5, 10.0));
    let far = lit_center(lamp(2.0, 10.0));
    let out_of_range = lit_center(lamp(2.0, 1.0));

    assert!(near > far && far > 0, "{near} {far}");
    assert_eq!(out_of_range, 0);
}

#[test]
#[ignore = "needs a GPU"]
fn spots_light_inside_their_cone_only() {
    // Two units in front of the plane's center, pointing at it or away
    // to the side.
    let spot = |direction| crate::SpotLight {
        position: Vec3::new(0.0, 0.0, 2.0),
        direction,
        color: Color::WHITE,
        intensity: 4.0,
        range: 10.0,
        angle: crate::DEFAULT_SPOT_ANGLE,
        blend: crate::DEFAULT_SPOT_BLEND,
        shadow: LightShadow::NONE,
    };

    let at_it = lit_center(spot(Vec3::new(0.0, 0.0, -1.0)));
    let aside = lit_center(spot(Vec3::new(1.0, 0.0, -1.0)));

    assert!(at_it > 0, "{at_it}");
    assert_eq!(aside, 0);
}

#[test]
#[ignore = "needs a GPU"]
fn textures_tint_3d_surfaces() {
    let mut gpu = Gpu::new();
    let plane = plane(&mut gpu);
    let blue = gpu.texture(1, 1, &[BLUE]);
    let mut frame = frame_3d();

    frame.draw_mesh_3d(
        plane,
        Material::default().with_texture(blue),
        Mat4::from_rotation_x(FACE_THE_CAMERA),
    );

    assert_eq!(pixel(&gpu.render(&frame), SIZE / 2, SIZE / 2), BLUE);
}

/// The left and right of the middle row of a square filling the view,
/// showing a texture of a red pixel beside a green one, repeated, placed
/// by `tiling` and `offset`.
fn tiled_sides(tiling: Vec2, offset: Vec2) -> ([u8; 4], [u8; 4]) {
    let mut gpu = Gpu::new();
    let wide = gpu
        .scene
        .create_mesh_3d(&MeshData::plane(Vec2::new(8.0, 8.0)).unwrap())
        .unwrap();
    let image = Image::from_rgba8(2, 1, [RED, GREEN].as_flattened().to_vec()).unwrap();
    let halves = gpu
        .scene
        .create_texture(
            &image,
            TextureOptions {
                wrap: crate::TextureWrap::Repeat,
                ..TextureFilter::Pixelated.into()
            },
        )
        .unwrap();
    let mut frame = frame_3d();
    frame.draw_mesh_3d(
        wide,
        Material::default()
            .with_texture(halves)
            .with_tiling(tiling, offset),
        Mat4::from_rotation_x(FACE_THE_CAMERA),
    );
    let pixels = gpu.render(&frame);
    (
        pixel(&pixels, 1, SIZE / 2),
        pixel(&pixels, SIZE - 2, SIZE / 2),
    )
}

#[test]
#[ignore = "needs a GPU"]
fn textures_are_tiled_and_moved_over_surfaces() {
    let plain = tiled_sides(Vec2::ONE, Vec2::ZERO);
    let moved = tiled_sides(Vec2::ONE, Vec2::new(0.5, 0.0));
    let half = tiled_sides(Vec2::new(0.5, 1.0), Vec2::ZERO);

    assert_eq!(plain, (RED, GREEN));
    assert_eq!(moved, (GREEN, RED), "moved by half, the halves swap");
    assert_eq!(half, (RED, RED), "half of it fits: only its red half");
}

#[test]
#[ignore = "needs a GPU"]
fn skinned_meshes_follow_their_joints() {
    let mut gpu = Gpu::new();
    let flat = MeshData::plane(Vec2::new(2.0, 2.0)).unwrap();
    let follow_first = crate::VertexSkin {
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    };
    let skin = vec![follow_first; flat.vertices().len()];
    let skinned = gpu
        .scene
        .create_mesh_3d(&flat.with_skin(skin).unwrap())
        .unwrap();
    let turned = Mat4::from_rotation_x(FACE_THE_CAMERA);
    let draw = |joint: Mat4| {
        let mut frame = frame_3d();
        frame
            .draw_skinned_mesh_3d(skinned, MATTE_WHITE, turned, &[joint])
            .unwrap();
        frame
    };

    let still = gpu.render(&draw(Mat4::IDENTITY));
    let moved = gpu.render(&draw(Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0))));

    assert_ne!(
        pixel(&still, SIZE / 2, SIZE / 2),
        BLACK,
        "the joint keeps it"
    );
    assert_eq!(
        pixel(&moved, SIZE / 2, SIZE / 2),
        BLACK,
        "the joint takes it away"
    );
}

/// A sunlit ground seen from above, with a box between the sun and the
/// ground under the center of the view (left of it, and out of sight).
struct ShadowScene {
    gpu: Gpu,
    ground: crate::Mesh3dId,
    block: crate::Mesh3dId,
}

/// Where the block floats: the sun, slanted along +x, casts its shadow on
/// the ground at the origin.
const BLOCK_PLACE: Vec3 = Vec3::new(-2.0, 2.0, 0.0);

impl ShadowScene {
    fn new() -> Self {
        Self::on(Gpu::new())
    }

    /// The scene, drawn by `gpu`.
    fn on(mut gpu: Gpu) -> Self {
        let ground = gpu
            .scene
            .create_mesh_3d(&MeshData::plane(Vec2::new(20.0, 20.0)).unwrap())
            .unwrap();
        let block = gpu
            .scene
            .create_mesh_3d(&MeshData::cube(Vec3::ONE * 2.0).unwrap())
            .unwrap();
        Self { gpu, ground, block }
    }

    /// A frame of the scene, its sun casting a shadow of `resolution`.
    fn frame(&self, resolution: Option<ShadowResolution>) -> Frame {
        self.frame_with_sun(resolution.map_or(LightShadow::NONE, LightShadow::of))
    }

    /// A frame of the scene, its sun asking for `shadow`.
    fn frame_with_sun(&self, shadow: LightShadow) -> Frame {
        self.frame_lit_by(&[DirectionalLight {
            direction: Vec3::new(1.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            shadow,
        }
        .into()])
    }

    /// A frame of the ground alone, lit by `lights`.
    fn frame_lit_by(&self, lights: &[crate::Light]) -> Frame {
        let mut frame = Frame::new();
        frame.set_camera(Camera::new_3d(Vec3::new(0.0, 4.0, 4.0), Vec3::ZERO));
        for &light in lights {
            frame.add_light(light);
        }
        frame.draw_mesh_3d(self.ground, MATTE_WHITE, Mat4::IDENTITY);
        frame
    }

    /// The red of the center of the view, and of a point of the ground to
    /// its right, out of the shadow.
    fn center_and_side(&mut self, frame: &Frame) -> (u8, u8) {
        let pixels = self.gpu.render(frame);
        (
            pixel(&pixels, SIZE / 2, SIZE / 2)[0],
            pixel(&pixels, SIZE - 1, SIZE / 2)[0],
        )
    }
}

#[test]
#[ignore = "needs a GPU"]
fn suns_cast_shadows_of_what_stands_in_their_way() {
    let mut scene = ShadowScene::new();
    let block = Mat4::from_translation(BLOCK_PLACE);
    let mut without = scene.frame(None);
    without.draw_mesh_3d(scene.block, MATTE_WHITE, block);
    let mut with = scene.frame(Some(ShadowResolution::High));
    with.draw_mesh_3d(scene.block, MATTE_WHITE, block);

    let (lit, _) = scene.center_and_side(&without);
    let (shaded, side) = scene.center_and_side(&with);

    assert!(lit > 100, "{lit}");
    assert_eq!(shaded, 0);
    assert_eq!(side, lit, "the ground does not shade itself");
}

/// Regression: on OpenGL wgpu took the sun's map, of one layer, for a
/// plain texture, and everything was drawn in shadow.
#[test]
#[ignore = "needs a GPU"]
fn suns_cast_shadows_on_opengl_too() {
    let mut scene = ShadowScene::on(Gpu::on(wgpu::Backends::GL));
    let mut frame = scene.frame(Some(ShadowResolution::Low));
    frame.draw_mesh_3d(
        scene.block,
        MATTE_WHITE,
        Mat4::from_translation(BLOCK_PLACE),
    );

    let (shaded, side) = scene.center_and_side(&frame);

    assert_eq!(shaded, 0);
    assert!(side > 100, "the rest is lit: {side}");
}

#[test]
#[ignore = "needs a GPU"]
fn games_can_make_every_shadow_less_sharp() {
    let mut scene = ShadowScene::new();
    let gpu_largest = scene.gpu.scene.max_shadow_texels();
    scene
        .gpu
        .scene
        .set_shadow_settings(ShadowSettings::default().with_max_resolution(ShadowResolution::Low));
    let mut frame = scene.frame(Some(ShadowResolution::Ultra));
    frame.draw_mesh_3d(
        scene.block,
        MATTE_WHITE,
        Mat4::from_translation(BLOCK_PLACE),
    );

    let (shaded, side) = scene.center_and_side(&frame);

    assert_eq!(scene.gpu.scene.max_shadow_texels(), 512);
    assert_eq!(shaded, 0, "still a shadow");
    assert!(side > 100, "{side}");
    scene
        .gpu
        .scene
        .set_shadow_settings(ShadowSettings::default());
    assert_eq!(scene.gpu.scene.max_shadow_texels(), gpu_largest.min(4096));
}

#[test]
#[ignore = "needs a GPU"]
fn suns_that_follow_the_project_cast_when_it_says() {
    let mut scene = ShadowScene::new();
    let block = Mat4::from_translation(BLOCK_PLACE);
    let mut frame = scene.frame_with_sun(LightShadow::PROJECT);
    frame.draw_mesh_3d(scene.block, MATTE_WHITE, block);

    let (lit, _) = scene.center_and_side(&frame);
    scene
        .gpu
        .scene
        .set_shadow_settings(ShadowSettings::default().with_directional(true));
    let (shaded, side) = scene.center_and_side(&frame);

    assert!(lit > 100, "the project casts none by default: {lit}");
    assert_eq!(shaded, 0);
    assert_eq!(side, lit);
}

#[test]
#[ignore = "needs a GPU"]
fn skinned_meshes_cast_shadows_where_their_joints_take_them() {
    let mut scene = ShadowScene::new();
    let cube = MeshData::cube(Vec3::ONE * 2.0).unwrap();
    let follow_first = crate::VertexSkin {
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    };
    let skin = vec![follow_first; cube.vertices().len()];
    let skinned = scene
        .gpu
        .scene
        .create_mesh_3d(&cube.with_skin(skin).unwrap())
        .unwrap();
    let mut shaded_with = |joint: Mat4| {
        let mut frame = scene.frame(Some(ShadowResolution::Low));
        frame
            .draw_skinned_mesh_3d(skinned, MATTE_WHITE, Mat4::IDENTITY, &[joint])
            .unwrap();
        scene.center_and_side(&frame).0
    };

    let in_the_way = shaded_with(Mat4::from_translation(BLOCK_PLACE));
    let away = shaded_with(Mat4::from_translation(Vec3::new(-2.0, 2.0, 8.0)));

    assert_eq!(in_the_way, 0);
    assert!(away > 100, "{away}");
}

/// A spot above `x` on the ground, shining straight down on it.
fn spot_over(x: f32, shadow: Option<ShadowResolution>) -> crate::Light {
    crate::SpotLight {
        position: Vec3::new(x, 6.0, 0.0),
        direction: Vec3::new(0.0, -1.0, 0.0),
        color: Color::WHITE,
        intensity: 40.0,
        range: 20.0,
        angle: crate::DEFAULT_SPOT_ANGLE,
        blend: crate::DEFAULT_SPOT_BLEND,
        shadow: shadow.map_or(LightShadow::NONE, LightShadow::of),
    }
    .into()
}

#[test]
#[ignore = "needs a GPU"]
fn spots_cast_shadows_of_what_stands_in_their_cone() {
    let mut scene = ShadowScene::new();
    let small = scene
        .gpu
        .scene
        .create_mesh_3d(&MeshData::cube(Vec3::ONE).unwrap())
        .unwrap();
    // Between the spot and the ground at the center of the view.
    let block = Mat4::from_translation(Vec3::new(0.0, 3.0, 0.0));
    let elsewhere = spot_over(10.0, Some(ShadowResolution::Low));
    let mut shaded_by = |spot| {
        // Another spot casts its shadow first, in the first layer.
        let mut frame = scene.frame_lit_by(&[elsewhere, spot]);
        frame.draw_mesh_3d(small, MATTE_WHITE, block);
        scene.center_and_side(&frame)
    };

    let (lit, lit_side) = shaded_by(spot_over(0.0, None));
    let (shaded, side) = shaded_by(spot_over(0.0, Some(ShadowResolution::Medium)));

    assert!(lit > 100, "{lit}");
    assert_eq!(shaded, 0);
    assert!(lit_side > 20, "{lit_side}");
    assert!(lit_side.abs_diff(side) <= 2, "{lit_side} {side}: no acne");
}

/// A point light at `position`, casting a shadow of `shadow`.
fn lamp_at(position: Vec3, shadow: Option<ShadowResolution>) -> PointLight {
    PointLight {
        position,
        color: Color::WHITE,
        intensity: 40.0,
        range: 20.0,
        shadow: shadow.map_or(LightShadow::NONE, LightShadow::of),
    }
}

/// The center and side of the view of the ground lit by `lamp`, with a
/// block of `size` at `block` in its way, after another point light that
/// casts its shadows first, in the first cube.
fn lamp_shades(lamp: PointLight, block: Vec3, size: f32) -> (u8, u8) {
    let mut scene = ShadowScene::new();
    let cube = scene
        .gpu
        .scene
        .create_mesh_3d(&MeshData::cube(Vec3::ONE * size).unwrap())
        .unwrap();
    // Far enough not to light the view.
    let elsewhere = PointLight {
        range: 5.0,
        ..lamp_at(Vec3::new(10.0, 6.0, 0.0), Some(ShadowResolution::Low))
    };
    let mut frame = scene.frame_lit_by(&[elsewhere.into(), lamp.into()]);
    frame.draw_mesh_3d(cube, MATTE_WHITE, Mat4::from_translation(block));
    scene.center_and_side(&frame)
}

#[test]
#[ignore = "needs a GPU"]
fn point_lights_cast_shadows_below_them() {
    let above = Vec3::new(0.0, 6.0, 0.0);
    let block = Vec3::new(0.0, 3.0, 0.0);

    let (lit, lit_side) = lamp_shades(lamp_at(above, None), block, 1.0);
    let (shaded, side) = lamp_shades(lamp_at(above, Some(ShadowResolution::Medium)), block, 1.0);

    assert!(lit > 100, "{lit}");
    assert_eq!(shaded, 0);
    assert!(lit_side > 20, "{lit_side}");
    assert!(lit_side.abs_diff(side) <= 2, "{lit_side} {side}: no acne");
}

#[test]
#[ignore = "needs a GPU"]
fn point_lights_cast_shadows_to_their_sides() {
    // Low and to the left, looking at the center of the view along +x.
    let beside = Vec3::new(-3.0, 0.5, 0.0);
    let block = Vec3::new(-1.5, 0.25, 0.0);

    let (lit, _) = lamp_shades(lamp_at(beside, None), block, 0.5);
    let (shaded, _) = lamp_shades(lamp_at(beside, Some(ShadowResolution::Medium)), block, 0.5);

    assert!(lit > 100, "{lit}");
    assert_eq!(shaded, 0);
}

#[test]
fn skinned_draws_take_at_most_their_joints() {
    let mut frame = Frame::new();
    let joints = vec![Mat4::IDENTITY; crate::MAX_JOINTS + 1];

    let drawn = frame.draw_skinned_mesh_3d(
        crate::Mesh3dId::from_index(0),
        MATTE_WHITE,
        Mat4::IDENTITY,
        &joints,
    );

    assert!(drawn.is_err());
}

/// A checkerboard of black and white pixels, `side` pixels square.
fn checkerboard(side: u32) -> Image {
    let pixels: Vec<[u8; 4]> = (0..side * side)
        .map(|index| {
            let (x, y) = (index % side, index / side);
            if (x + y) % 2 == 0 {
                [0, 0, 0, 255]
            } else {
                [255; 4]
            }
        })
        .collect();
    Image::from_rgba8(side, side, pixels.as_flattened().to_vec()).unwrap()
}

#[test]
#[ignore = "needs a GPU"]
fn mipmaps_blend_textures_drawn_small() {
    // 64 pixels drawn on 8: each pixel of the view covers 8 by 8 of them.
    // Pixelated, so without mipmaps each shows only one of them.
    let board = checkerboard(64);
    let mut gpu = Gpu::new();
    let sharp = gpu
        .scene
        .create_texture(&board, TextureFilter::Pixelated)
        .unwrap();
    let blended = gpu
        .scene
        .create_texture(
            &board,
            TextureOptions {
                mipmaps: true,
                ..TextureFilter::Pixelated.into()
            },
        )
        .unwrap();

    let without = gpu.draw(&[full_screen(sharp)]);
    let with = gpu.draw(&[full_screen(blended)]);

    let gray = pixel(&with, 3, 3)[0];
    assert!((170..=205).contains(&gray), "an even gray: {gray}");
    assert!(
        without.iter().all(|seen| seen[0] == 0 || seen[0] == 255),
        "without mipmaps each pixel shows one of the board's"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn big_images_are_shrunk_to_their_largest_side() {
    let mut gpu = Gpu::new();
    let texture = gpu
        .scene
        .create_texture(
            &checkerboard(64),
            TextureOptions {
                max_size: Some(16),
                ..TextureFilter::Smooth.into()
            },
        )
        .unwrap();

    assert_eq!(gpu.scene.texture_size(texture), Some([16, 16]));
}

/// An 8 x 8 image of four squares of 4 x 4 pixels, one block each: red,
/// green on the top; blue, white below.
fn four_blocks() -> Image {
    let pixels: Vec<[u8; 4]> = (0..8)
        .flat_map(|row| {
            (0..8).map(move |column| match (column < 4, row < 4) {
                (true, true) => RED,
                (false, true) => GREEN,
                (true, false) => BLUE,
                (false, false) => [255; 4],
            })
        })
        .collect();
    Image::from_rgba8(8, 8, pixels.as_flattened().to_vec()).unwrap()
}

/// Whether `seen` is `expected`, give or take what compressing loses.
fn close_to(seen: [u8; 4], expected: [u8; 4]) -> bool {
    const LOSS: u8 = 12;
    seen.iter()
        .zip(expected)
        .all(|(&seen, expected)| seen.abs_diff(expected) <= LOSS)
}

/// Draws `four_blocks` compressed in every format `gpu` reads, and checks
/// that each shows its colors; returns the formats drawn.
fn draw_compressed_blocks(gpu: &mut Gpu) -> Vec<BlockFormat> {
    let image = four_blocks();
    let formats = gpu.scene.compressed_formats();
    for &format in &formats {
        let compressed = star_assets::compress_image(
            std::slice::from_ref(&image),
            format,
            CompressionQuality::Normal,
        )
        .unwrap();
        let texture = gpu
            .scene
            .create_compressed_texture(&compressed, TextureFilter::Pixelated)
            .unwrap();

        let pixels = gpu.draw(&[full_screen(texture)]);

        for (column, row, expected) in [(1, 1, RED), (6, 1, GREEN), (1, 6, BLUE), (6, 6, [255; 4])]
        {
            let seen = pixel(&pixels, column, row);
            assert!(
                close_to(seen, expected),
                "{format:?} at {column}, {row}: {seen:?}"
            );
        }
    }
    formats
}

#[test]
#[ignore = "needs a GPU"]
fn compressed_textures_show_their_colors() {
    let formats = draw_compressed_blocks(&mut Gpu::new());

    println!("compressed formats this GPU reads: {formats:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn compressed_textures_show_their_colors_on_opengl_too() {
    let formats = draw_compressed_blocks(&mut Gpu::on(wgpu::Backends::GL));

    println!("compressed formats this GPU reads on OpenGL: {formats:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn compressed_textures_keep_their_mipmaps_only_if_asked() {
    let mut gpu = Gpu::new();
    let Some(&format) = gpu.scene.compressed_formats().first() else {
        return;
    };
    // The board, then even grays: what its mipmaps average to.
    let gray = |side: u32| {
        let pixels = vec![[128, 128, 128, 255]; (side * side) as usize];
        Image::from_rgba8(side, side, pixels.as_flattened().to_vec()).unwrap()
    };
    let levels: Vec<Image> = std::iter::once(checkerboard(64))
        .chain((0..6).map(|level| gray(32 >> level)))
        .collect();
    let compressed =
        star_assets::compress_image(&levels, format, CompressionQuality::Normal).unwrap();
    let with = TextureOptions {
        mipmaps: true,
        ..TextureFilter::Pixelated.into()
    };
    let blended = gpu
        .scene
        .create_compressed_texture(&compressed, with)
        .unwrap();
    let sharp = gpu
        .scene
        .create_compressed_texture(&compressed, TextureFilter::Pixelated)
        .unwrap();

    let without = gpu.draw(&[full_screen(sharp)]);
    let mipmapped = gpu.draw(&[full_screen(blended)]);

    assert_eq!(gpu.scene.texture_size(blended), Some([64, 64]));
    assert!(
        without.iter().all(|seen| seen[0] < 40 || seen[0] > 215),
        "without mipmaps each pixel shows one of the board's"
    );
    let shown = pixel(&mipmapped, 3, 3)[0];
    assert!(close_to([shown; 4], [128; 4]), "an even gray: {shown}");
}

#[test]
#[ignore = "needs a GPU"]
fn formats_the_gpu_does_not_read_are_an_error() {
    let mut gpu = Gpu::new();
    let readable = gpu.scene.compressed_formats();
    let Some(unread) = BlockFormat::ALL
        .into_iter()
        .find(|format| !readable.contains(format))
    else {
        return;
    };
    let compressed =
        star_assets::compress_image(&[four_blocks()], unread, CompressionQuality::Fast).unwrap();

    let result = gpu
        .scene
        .create_compressed_texture(&compressed, TextureFilter::Pixelated);

    assert!(result.is_err());
    assert!(!gpu.scene.reads_compressed(unread));
}
