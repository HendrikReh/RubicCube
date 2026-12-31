//! The 3D side: studio, camera, lights and the cube's meshes.

use crate::my_cube::{Swatch, sticker_index};
use crate::puzzle::{Puzzle, axis_vector};
use crate::theme;
use crate::view::View;
use bevy::asset::{RenderAssetUsages, embedded_asset, load_embedded_asset};
use bevy::camera::Viewport;
use bevy::gltf::GltfAssetLabel;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver,
};
use bevy::pbr::generate::{GeneratorPipelines, RenderEnvironmentMap};
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use bevy::render::sync_world::SyncToRenderWorld;
use bevy::render::view::Tonemapping;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;
use cube::{Cube, Face, Rot, Turn, Vec3i};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Half the width of a cubie body, where the tiles sit (see art/build_assets.py).
const TILE_OFFSET: f32 = 0.985 / 2.0;
/// The floor leaves room for the cube to be turned any way without touching it.
const FLOOR: f32 = -2.95;
/// From the side of the key softbox, but higher, so that the shadow stays below
/// the cube.
const KEY_LIGHT: Vec3 = Vec3::new(-3.6, 10.0, 6.5);
const REFLECTION_FACE: u32 = 256;
static REFLECTIONS: &[u8] = include_bytes!("../assets/textures/studio.rgba16f");

/// The camera consumes the previous layout. The HUD publishes its new
/// coverage after placement for the next frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaceScene;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "../assets/models/body.glb");
        embedded_asset!(app, "../assets/models/tile.glb");
        embedded_asset!(app, "../assets/models/core.glb");
        embedded_asset!(app, "../assets/models/backdrop.glb");
        // Few, large texels make the shadow on the floor soft.
        app.insert_resource(DirectionalLightShadowMap { size: 512 })
            .insert_resource(ClearColor(theme::BACKDROP))
            .insert_resource(GlobalAmbientLight::NONE)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (fit_viewport.before(crate::frame::Frame::Pointer), use_reflections),
            )
            .add_systems(
                PostUpdate,
                (place_cube, apply_highlight)
                    .in_set(PlaceScene)
                    .before(TransformSystems::Propagate),
            );
        let runs = FilterRuns::default();
        app.insert_resource(runs.clone());
        app.sub_app_mut(RenderApp)
            .insert_resource(runs)
            .add_systems(Render, count_filter_runs.in_set(RenderSystems::Cleanup));
    }
}

/// Pieces to point out, by home cell. The rest of the cube is toned down.
#[derive(Resource, Default, PartialEq)]
pub struct Highlight(pub Option<HashSet<Vec3i>>);

impl Highlight {
    pub fn show(&mut self, pieces: &[Vec3i]) {
        self.0 = (!pieces.is_empty()).then(|| pieces.iter().copied().collect());
    }

    /// The pieces of a step, and the centres, which every explanation refers to.
    pub fn show_step(&mut self, pieces: &[Vec3i]) {
        self.show(pieces);
        if let Some(set) = &mut self.0 {
            set.extend(Face::ALL.map(Face::normal));
        }
    }
}

/// Stickers to show in place of the puzzle, which keeps its own. They may be
/// incomplete or impossible, so there is no cube they could belong to.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Preview {
    stickers: Option<[Sticker; 54]>,
    turning: Option<Turning>,
}

/// A turn on its way from the position in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    pub turn: Turn,
    /// From 0 to 1.
    pub done: f32,
}

impl Turning {
    /// Where that takes a piece in this cell.
    fn rotation(self, cell: Vec3i) -> Quat {
        let axis = self.turn.axis();
        if !self.turn.contains_layer(cell[axis.index()]) {
            return Quat::IDENTITY;
        }
        let angle = f32::from(self.turn.quarters()) * std::f32::consts::FRAC_PI_2 * self.done;
        Quat::from_axis_angle(axis_vector(axis), angle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sticker {
    pub swatch: Option<Swatch>,
    pub dimmed: bool,
}

impl Preview {
    pub fn new(stickers: [Sticker; 54]) -> Self {
        Self { stickers: Some(stickers), turning: None }
    }

    pub fn moving(stickers: [Sticker; 54], turning: Option<Turning>) -> Self {
        Self { stickers: Some(stickers), turning }
    }

    #[cfg(test)]
    pub fn stickers(&self) -> Option<&[Sticker; 54]> {
        self.stickers.as_ref()
    }

    #[cfg(test)]
    pub fn turning(&self) -> Option<Turning> {
        self.turning
    }
}

#[derive(Component)]
pub struct CubeRoot;

#[derive(Component)]
pub struct MainCamera;

#[derive(Component)]
struct CubieView(usize);

#[derive(Component)]
struct Tile {
    home: Vec3i,
    color: Face,
}

#[derive(Resource)]
struct TileMaterials {
    normal: [Handle<StandardMaterial>; 6],
    dimmed: [Handle<StandardMaterial>; 6],
    /// In the order of [Swatch::ALL], normal and dimmed.
    swatches: [[Handle<StandardMaterial>; Swatch::ALL.len()]; 2],
    unknown: Handle<StandardMaterial>,
}

impl TileMaterials {
    fn sticker(&self, sticker: Sticker) -> &Handle<StandardMaterial> {
        match sticker.swatch {
            Some(swatch) => &self.swatches[usize::from(sticker.dimmed)][swatch as usize],
            None => &self.unknown,
        }
    }
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mesh = |scene: Handle<Gltf>| -> Handle<Mesh> {
        let path = scene.path().expect("loaded from a path").clone();
        assets.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(path))
    };
    let body = mesh(load_embedded_asset!(&*assets, "../assets/models/body.glb"));
    let tile = mesh(load_embedded_asset!(&*assets, "../assets/models/tile.glb"));
    let core = mesh(load_embedded_asset!(&*assets, "../assets/models/core.glb"));
    let backdrop = mesh(load_embedded_asset!(&*assets, "../assets/models/backdrop.glb"));

    let plastic = materials.add(StandardMaterial {
        base_color: theme::PLASTIC,
        perceptual_roughness: 0.38,
        ..default()
    });
    let mut tile_material = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.30,
            reflectance: 0.35,
            ..default()
        })
    };
    let normal = Face::ALL.map(|f| tile_material(theme::sticker(f)));
    let dimmed = Face::ALL.map(|f| tile_material(theme::dimmed(theme::sticker(f))));
    let swatches = [
        Swatch::ALL.map(|s| tile_material(s.color())),
        Swatch::ALL.map(|s| tile_material(theme::dimmed(s.color()))),
    ];
    let unknown = tile_material(theme::UNKNOWN);

    commands.spawn((CubeRoot, Transform::default(), Visibility::default())).with_children(|root| {
        root.spawn((Mesh3d(core), MeshMaterial3d(plastic.clone()), NotShadowReceiver));
        for (index, cubie) in Cube::solved().cubies().iter().enumerate() {
            root.spawn((
                CubieView(index),
                Mesh3d(body.clone()),
                MeshMaterial3d(plastic.clone()),
                // The shadow map is too coarse for the cube itself.
                NotShadowReceiver,
            ))
            .with_children(|parent| {
                for color in Face::ALL {
                    let normal_axis = vec3(color.normal());
                    if normal_axis.dot(vec3(cubie.home())) < 0.5 {
                        continue;
                    }
                    parent.spawn((
                        Tile { home: cubie.home(), color },
                        Mesh3d(tile.clone()),
                        MeshMaterial3d(normal[color.index()].clone()),
                        NotShadowReceiver,
                        NotShadowCaster,
                        Transform {
                            translation: normal_axis * TILE_OFFSET,
                            rotation: Quat::from_rotation_arc(Vec3::Y, normal_axis),
                            ..default()
                        },
                    ));
                }
            });
        }
    });
    commands.insert_resource(TileMaterials { normal, dimmed, swatches, unknown });

    // Light from the surroundings would show faint bands on something this large
    // and plain. Full occlusion keeps it off, and an even glow stands in for it.
    let occluded = images.add(Image::new_fill(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    ));
    commands.spawn((
        Mesh3d(backdrop),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: theme::BACKDROP,
            emissive: theme::BACKDROP.to_linear() * 0.40,
            occlusion_texture: Some(occluded),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })),
        NotShadowCaster,
        Transform::from_xyz(0.0, FLOOR, 0.0),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 1700.0,
            color: Color::srgb(1.0, 0.97, 0.93),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(KEY_LIGHT).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 4.0,
            maximum_distance: 34.0,
            ..default()
        }
        .build(),
    ));

    // Keeps yellow yellow and white white on the sides that face the viewer.
    commands.spawn((
        DirectionalLight { illuminance: 2100.0, shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(5.0, 1.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Camera { order: 0, ..default() },
        Projection::from(PerspectiveProjection { fov: View::FOV, ..default() }),
        Tonemapping::KhronosPbrNeutral,
        Msaa::Sample4,
        Transform::from_xyz(0.0, 0.0, 14.0),
    ));
    commands.spawn((
        ReflectionFilter,
        SyncToRenderWorld::default(),
        GeneratedEnvironmentMapLight {
            environment_map: images.add(reflections()),
            intensity: 920.0,
            ..default()
        },
    ));
}

/// Bevy blurs reflections for rough surfaces on the GPU, and does so again in
/// every frame. This studio never changes, so the work happens on an entity of
/// its own, which is gone as soon as the result is there.
#[derive(Component)]
struct ReflectionFilter;

/// How many frames the filter has run for. Shared with the render world.
#[derive(Resource, Clone, Default)]
struct FilterRuns(Arc<AtomicU32>);

fn count_filter_runs(
    pipelines: Option<Res<GeneratorPipelines>>,
    cache: Res<PipelineCache>,
    filters: Query<(), With<RenderEnvironmentMap>>,
    runs: Res<FilterRuns>,
) {
    let Some(p) = pipelines else { return };
    let ready = [p.downsample_first, p.downsample_second, p.copy, p.radiance, p.irradiance]
        .into_iter()
        .all(|id| cache.get_compute_pipeline(id).is_some());
    if ready && !filters.is_empty() {
        runs.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn use_reflections(
    mut commands: Commands,
    filter: Query<(Entity, Ref<EnvironmentMapLight>), With<ReflectionFilter>>,
    camera: Single<Entity, With<MainCamera>>,
    runs: Res<FilterRuns>,
) {
    for (entity, result) in &filter {
        if result.is_added() {
            commands.entity(*camera).insert(EnvironmentMapLight {
                diffuse_map: result.diffuse_map.clone(),
                specular_map: result.specular_map.clone(),
                ..*result
            });
        }
        if runs.0.load(Ordering::Relaxed) > 5 {
            commands.entity(entity).despawn();
        }
    }
}

/// The studio's softboxes as a cubemap, rendered by Blender.
fn reflections() -> Image {
    let mut image = Image::new(
        Extent3d { width: REFLECTION_FACE, height: REFLECTION_FACE, depth_or_array_layers: 6 },
        TextureDimension::D2,
        REFLECTIONS.to_vec(),
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

pub fn vec3(v: Vec3i) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

fn quat(rot: &Rot) -> Quat {
    let column = |c: usize| Vec3::from_array(std::array::from_fn(|r| rot.rows()[r][c] as f32));
    Quat::from_mat3(&Mat3::from_cols(column(0), column(1), column(2)))
}

/// Leaves the right side of the window to the panel.
fn fit_viewport(
    window: Single<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut camera: Single<&mut Camera, With<MainCamera>>,
) {
    let size = window.physical_size();
    let scale = window.scale_factor();
    // This viewport is already in the new display's physical pixels. Bevy
    // compares against the cached scale in PostUpdate and would otherwise
    // multiply our fresh dimensions a second time on a scale-change event.
    if camera.target_scaling_factor() != Some(scale)
        && let Some(info) = &mut camera.computed.target_info
    {
        info.scale_factor = scale;
    }
    let panel = (theme::PANEL_WIDTH * scale) as u32;
    let physical_size = UVec2::new(size.x.saturating_sub(panel).max(1), size.y.max(1));
    if camera.viewport.as_ref().map(|v| v.physical_size) != Some(physical_size) {
        camera.viewport = Some(Viewport { physical_size, ..default() });
    }
}

fn place_cube(
    puzzle: Res<Puzzle>,
    preview: Res<Preview>,
    view: Res<View>,
    mut root: Single<&mut Transform, (With<CubeRoot>, Without<CubieView>, Without<MainCamera>)>,
    mut camera: Single<&mut Transform, (With<MainCamera>, Without<CubieView>)>,
    mut cubies: Query<(&CubieView, &mut Transform), Without<MainCamera>>,
) {
    if view.is_changed() {
        root.rotation = view.rotation();
        camera.translation = Vec3::new(0.0, -view.lift, view.distance);
    }
    if !(puzzle.is_changed() || preview.is_changed()) {
        return;
    }
    for (CubieView(index), mut transform) in &mut cubies {
        let cubie = &puzzle.cube.cubies()[*index];
        if preview.stickers.is_some() {
            // Every piece at home. Only the colours tell the position.
            let cell = cubie.home();
            let turning = preview.turning.map_or(Quat::IDENTITY, |turning| turning.rotation(cell));
            let at = Transform::from_translation(turning * vec3(cell)).with_rotation(turning);
            transform.set_if_neq(at);
            continue;
        }
        let position = cubie.position();
        let turning = match puzzle.active() {
            Some(active) if active.contains(position) => active.rotation(),
            _ => Quat::IDENTITY,
        };
        let target = Transform {
            translation: turning * vec3(position),
            rotation: turning * quat(cubie.rotation()),
            ..default()
        };
        // Untouched pieces keep their buffers on the GPU.
        transform.set_if_neq(target);
    }
}

fn apply_highlight(
    highlight: Res<Highlight>,
    preview: Res<Preview>,
    materials: Res<TileMaterials>,
    mut tiles: Query<(&Tile, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !(highlight.is_changed() || preview.is_changed()) {
        return;
    }
    for (tile, mut material) in &mut tiles {
        if let Some(stickers) = &preview.stickers {
            let sticker = stickers[sticker_index(tile.color, tile.home)];
            material.set_if_neq(MeshMaterial3d(materials.sticker(sticker).clone()));
            continue;
        }
        let shown = highlight.0.as_ref().is_none_or(|set| set.contains(&tile.home));
        let set = if shown { &materials.normal } else { &materials.dimmed };
        material.set_if_neq(MeshMaterial3d(set[tile.color.index()].clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_reserves_logical_panel_width_across_resizes_and_scale_changes() {
        use bevy::render::{camera::camera_system, texture::ManualTextureViews};
        use bevy::window::{WindowCreated, WindowResized, WindowScaleFactorChanged};

        let mut app = App::new();
        app.add_message::<WindowCreated>()
            .add_message::<WindowResized>()
            .add_message::<WindowScaleFactorChanged>()
            .add_message::<AssetEvent<Image>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ManualTextureViews>()
            .add_systems(Update, fit_viewport)
            .add_systems(PostUpdate, camera_system);
        let camera =
            app.world_mut().spawn((Camera::default(), Projection::default(), MainCamera)).id();
        let primary = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        for (width, height, scale) in [
            (1280., 820., 1.),
            (960., 640., 1.),
            (960., 640., 2.),
            (1280., 820., 2.),
            (1280., 820., 1.),
            (1., 1., 1.),
        ] {
            let mut window = app.world_mut().get_mut::<Window>(primary).unwrap();
            let old = window.scale_factor();
            window.resolution.set_scale_factor_override(Some(scale));
            window.resolution.set(width, height);
            if old != scale {
                app.world_mut().write_message(WindowScaleFactorChanged {
                    window: primary,
                    scale_factor: f64::from(scale),
                });
            }
            app.update();
            let camera = app.world().get::<Camera>(camera).unwrap();
            let expected = Vec2::new((width - theme::PANEL_WIDTH).max(1.), height);
            assert_eq!(
                camera.viewport.as_ref().unwrap().physical_size,
                (expected * scale).as_uvec2()
            );
            assert_eq!(
                camera.logical_viewport_rect().unwrap(),
                Rect::from_corners(Vec2::ZERO, expected)
            );
        }
    }

    #[test]
    fn camera_keeps_the_studio_light_after_the_filter_retires() {
        let mut app = App::new();
        app.init_resource::<FilterRuns>().add_systems(Update, use_reflections);
        let camera = app.world_mut().spawn(MainCamera).id();
        let filter = app
            .world_mut()
            .spawn((ReflectionFilter, EnvironmentMapLight { intensity: 920.0, ..default() }))
            .id();
        for runs in [0, 5, 6] {
            app.world().resource::<FilterRuns>().0.store(runs, Ordering::Relaxed);
            app.update();
            assert_eq!(app.world().get::<EnvironmentMapLight>(camera).unwrap().intensity, 920.0);
            assert_eq!(app.world().get::<ReflectionFilter>(filter).is_some(), runs < 6);
        }
    }
}
