//! The material of everything that grows, stands and lies in the forest.

use super::light::{Light, embed};
use super::pictures::{CUT_OFF, Picture, Texture};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use ts_contracts::{Coarse, Surface};

/// One shader for all surfaces, so that the graphics card changes its programs rarely.
#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
#[bind_group_data(Kind)]
pub struct ForestMaterial {
    #[uniform(0)]
    light: Light,
    #[texture(1)]
    #[sampler(2)]
    base: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pattern: Handle<Image>,
    /// Shares the sampler of `base`. Leaves have none. Of water these are its ripples.
    #[texture(5)]
    slopes: Option<Handle<Image>>,
    /// The trunks and logs that water mirrors, see `mirror.rs`. It is read texel by texel, without a sampler.
    #[texture(6)]
    trunks: Option<Handle<Image>>,
    kind: Kind,
}

impl ForestMaterial {
    /// The water learns what stands and lies in it and beside it: a map, and where that lies.
    pub fn mirror(materials: &mut Assets<Self>, place: Vec4, map: &Handle<Image>) {
        for (_, material) in materials.iter_mut() {
            if material.kind == Kind::Water {
                material.light.mirror(place);
                material.trunks = Some(map.clone());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Solid,
    /// `Solid` on the meshes of the distance, without the marks that nobody sees there.
    Far,
    /// Cards with holes, moved by the wind.
    Foliage,
    /// Has light of its own.
    Glowing,
    /// Mud that stands and mirrors the forest.
    Pool,
    /// Floods and streams, through which one sees the ground.
    Water,
}

impl From<&ForestMaterial> for Kind {
    fn from(material: &ForestMaterial) -> Self {
        material.kind
    }
}

impl Material for ForestMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ts_materials/surface.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ts_materials/surface.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://ts_materials/surface_shadow.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://ts_materials/surface_shadow.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.kind == Kind::Foliage {
            AlphaMode::Mask(CUT_OFF)
        } else {
            AlphaMode::Opaque
        }
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let name = match key.bind_group_data {
            Kind::Solid => return Ok(()),
            Kind::Far => {
                // Only the colours differ: corners and shadows are drawn by the same programs as those of `Solid`.
                let is_shadow = descriptor.vertex.shader_defs.contains(&"PREPASS_PIPELINE".into());
                if let Some(fragment) = descriptor.fragment.as_mut().filter(|_| !is_shadow) {
                    fragment.shader_defs.push("FAR".into());
                }
                return Ok(());
            }
            Kind::Foliage => {
                descriptor.primitive.cull_mode = None;
                "FOLIAGE"
            }
            Kind::Glowing => "GLOW",
            Kind::Pool => "POOL",
            Kind::Water => "WATER",
        };
        descriptor.vertex.shader_defs.push(name.into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(name.into());
        }
        Ok(())
    }
}

/// What a surface is made of: its picture, which has a coat, and what its shader does.
fn cloth(surface: Surface) -> (Texture, Kind) {
    match surface {
        Surface::Bark | Surface::Vine => (Texture::Bark, Kind::Solid),
        Surface::Ground => (Texture::Ground, Kind::Solid),
        Surface::GrabVine => (Texture::Vine, Kind::Glowing),
        Surface::Leaves | Surface::Plants => (Texture::Plants, Kind::Foliage),
        Surface::Planks => (Texture::Planks, Kind::Solid),
        Surface::Stone => (Texture::Stone, Kind::Solid),
        Surface::Mud => (Texture::Mud, Kind::Pool),
        Surface::Water => (Texture::Ground, Kind::Water),
        Surface::Metal => (Texture::Metal, Kind::Solid),
    }
}

/// The materials of a surface.
struct Clothes {
    surface: Surface,
    near: Handle<ForestMaterial>,
    /// For the meshes of the distance (`Coarse`). The same one if nothing about it can be left out.
    far: Handle<ForestMaterial>,
}

/// The materials of all surfaces.
#[derive(Resource)]
pub struct Wardrobe {
    clothes: Vec<Clothes>,
    /// The pictures, which are made later.
    pub pictures: Vec<Picture>,
    /// Whether anything but water is dressed yet. The engine draws in the order in which the shader programs were made. Water hides its bottom, all of
    /// it, and what is hidden costs nothing.
    pub has_near: bool,
    /// Whether the meshes of the distance are dressed yet. What is near has to be drawn before them, because it hides much of them.
    pub has_far: bool,
}

impl Wardrobe {
    fn new(images: &Assets<Image>, files: &AssetServer, materials: &mut Assets<ForestMaterial>) -> Self {
        let pictures: Vec<_> = Texture::ALL.map(|texture| Picture::new(texture, images, files)).into();
        let mut wardrobe = Self {
            clothes: Vec::new(),
            pictures,
            has_near: false,
            has_far: false,
        };
        // Surfaces of the same cloth are one after the other and share the materials.
        let mut last: Option<((Texture, Kind), [Handle<ForestMaterial>; 2])> = None;
        // Drawn in this order: trunks hide much of what comes later, and what is hidden costs nothing.
        for surface in [
            Surface::Water,
            Surface::Bark,
            Surface::Vine,
            Surface::Ground,
            Surface::GrabVine,
            Surface::Leaves,
            Surface::Plants,
            Surface::Planks,
            Surface::Stone,
            Surface::Mud,
            Surface::Metal,
        ] {
            let (texture, kind) = cloth(surface);
            let [near, far] = match last {
                Some((other, both)) if other == (texture, kind) => both,
                _ => {
                    let slopes = match kind {
                        Kind::Foliage => None,
                        Kind::Water => Some(&wardrobe.picture(Texture::Ripples).colors),
                        _ => Some(&wardrobe.picture(texture).slopes),
                    };
                    let mut sew = |kind| {
                        materials.add(ForestMaterial {
                            light: Light::new(texture.coat()),
                            base: wardrobe.picture(texture).colors.clone(),
                            pattern: wardrobe.picture(Texture::Patterns).colors.clone(),
                            slopes: slopes.cloned(),
                            trunks: None,
                            kind,
                        })
                    };
                    let near = sew(kind);
                    let far = if kind == Kind::Solid {
                        sew(Kind::Far)
                    } else {
                        near.clone()
                    };
                    [near, far]
                }
            };
            wardrobe.clothes.push(Clothes {
                surface,
                near: near.clone(),
                far: far.clone(),
            });
            last = Some(((texture, kind), [near, far]));
        }
        wardrobe
    }

    pub fn picture(&self, texture: Texture) -> &Picture {
        // `Texture::ALL` lists them in the order of the enumeration.
        &self.pictures[texture as usize]
    }

    /// Whether a mesh may be dressed yet: water first, then everything nearby, then the distance.
    fn is_open(&self, surface: Surface, is_far: bool) -> bool {
        if surface == Surface::Water {
            true
        } else if is_far {
            self.has_far
        } else {
            self.has_near
        }
    }

    fn material(&self, surface: Surface, is_far: bool) -> Handle<ForestMaterial> {
        let find = |surface| self.clothes.iter().find(|clothes| clothes.surface == surface);
        let found = find(surface).or_else(|| {
            error!("the list in Wardrobe::new does not name {surface:?}: it gets the material of bark");
            self.clothes.first()
        });
        let material = found.map(|clothes| if is_far { &clothes.far } else { &clothes.near });
        material.cloned().unwrap_or_default()
    }

    #[cfg(test)]
    fn surfaces(&self) -> impl Iterator<Item = Surface> {
        self.clothes.iter().map(|clothes| clothes.surface)
    }

    /// Everything that has to be shown once while loading: every surface, and once more on a mesh of the distance (true) if it has a material of its
    /// own there.
    pub fn specimens(&self) -> impl Iterator<Item = (Surface, bool)> {
        let near = self.clothes.iter().map(|clothes| (clothes.surface, false));
        let far = self.clothes.iter().filter(|clothes| clothes.far != clothes.near);
        near.chain(far.map(|clothes| (clothes.surface, true)))
    }
}

pub fn plugin(app: &mut App) {
    embed(app, "surface.wesl", include_str!("surface.wesl"));
    embed(app, "surface_shadow.wesl", include_str!("surface_shadow.wesl"));
    app.add_plugins(MaterialPlugin::<ForestMaterial>::default())
        .add_systems(PreStartup, prepare)
        .add_systems(PostUpdate, dress);
}

pub fn prepare(
    mut commands: Commands,
    images: Res<Assets<Image>>,
    files: Res<AssetServer>,
    mut materials: ResMut<Assets<ForestMaterial>>,
) {
    commands.insert_resource(Wardrobe::new(&images, &files, &mut materials));
}

/// The materials with this picture learn how bright it is.
pub fn balance(materials: &mut Assets<ForestMaterial>, picture: &Handle<Image>, mean: f32) {
    for (_, material) in materials.iter_mut() {
        if material.base == *picture {
            material.light.balance(mean);
        }
    }
}

fn dress(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    bare: Query<(Entity, &Surface, Has<Coarse>), Without<MeshMaterial3d<ForestMaterial>>>,
) {
    for (entity, surface, is_far) in &bare {
        if wardrobe.is_open(*surface, is_far) {
            commands
                .entity(entity)
                .insert(MeshMaterial3d(wardrobe.material(*surface, is_far)));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::collections::BTreeMap;

    use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
    use serde::Deserialize;

    use super::super::figure::FigureMaterial;
    use super::super::{paint, photos};
    use super::*;

    /// All shaders of this crate that draw something.
    const SHADERS: [&str; 4] = [
        include_str!("surface.wesl"),
        include_str!("surface_shadow.wesl"),
        include_str!("air.wesl"),
        include_str!("figure.wesl"),
    ];

    /// A world with one mesh of every surface near the camera and one in the distance.
    pub fn undressed() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .init_asset::<ForestMaterial>()
            .init_asset::<FigureMaterial>()
            .add_systems(PreStartup, prepare)
            .add_systems(PostUpdate, dress);
        app.update();
        let surfaces: Vec<Surface> = app.world().resource::<Wardrobe>().surfaces().collect();
        for surface in surfaces {
            app.world_mut().spawn(surface);
            app.world_mut().spawn((surface, Coarse));
        }
        app
    }

    /// What every mesh wears: its surface, whether it is one of the distance, and the kind of its material.
    pub fn worn(app: &mut App) -> Vec<(Surface, bool, Option<Kind>)> {
        let mut meshes = app
            .world_mut()
            .query::<(&Surface, Has<Coarse>, Option<&MeshMaterial3d<ForestMaterial>>)>();
        let materials = app.world().resource::<Assets<ForestMaterial>>();
        let kind = |material: &MeshMaterial3d<ForestMaterial>| Some(materials.get(&material.0)?.kind);
        meshes
            .iter(app.world())
            .map(|(surface, is_far, material)| (*surface, is_far, material.and_then(kind)))
            .collect()
    }

    /// The engine draws in the order in which its programs were made. Water has to be drawn first, because it hides the ground below it, and what is
    /// near before what is far.
    #[test]
    fn solid_things_wear_less_in_the_distance_but_only_after_those_nearby_are_dressed() {
        let mut app = undressed();
        app.update();
        for (surface, _, kind) in worn(&mut app) {
            assert_eq!(kind, (surface == Surface::Water).then_some(Kind::Water), "{surface:?}");
        }
        app.world_mut().resource_mut::<Wardrobe>().has_near = true;
        app.update();
        for (surface, is_far, kind) in worn(&mut app) {
            let is_open = !is_far || surface == Surface::Water;
            assert_eq!(kind, is_open.then(|| cloth(surface).1), "{surface:?}");
        }
        app.world_mut().resource_mut::<Wardrobe>().has_far = true;
        app.update();
        for (surface, is_far, kind) in worn(&mut app) {
            let near = cloth(surface).1;
            let expected = if is_far && near == Kind::Solid { Kind::Far } else { near };
            assert_eq!(kind, Some(expected), "{surface:?}");
        }
    }

    /// The numbers behind the name of a constant of `surface.wesl`.
    pub fn constant<const COUNT: usize>(name: &str) -> [f32; COUNT] {
        constant_of(include_str!("surface.wesl"), name)
    }

    /// The same of any other text in which constants are written like this.
    fn constant_of<const COUNT: usize>(text: &str, name: &str) -> [f32; COUNT] {
        let line = text.lines().find(|line| line.starts_with(&format!("const {name}:")));
        let value = line.unwrap().split_once(" = ").unwrap().1;
        let words = value.split(|letter: char| !(letter.is_ascii_digit() || letter == '.' || letter == '-'));
        // The number in `vec4` is none of them.
        let numbers = words
            .filter(|word| word.contains('.'))
            .map(|word| word.parse().unwrap());
        numbers.collect::<Vec<f32>>().try_into().unwrap()
    }

    /// Nearby things lose their finest marks on the way there, so nobody sees where the simpler meshes begin.
    #[test]
    fn the_shader_knows_where_the_meshes_of_the_distance_begin() {
        #[derive(Deserialize)]
        struct World {
            levels: [Level; 3],
        }
        #[derive(Deserialize)]
        struct Level {
            reach: f32,
        }
        let world: World = ron::from_str(include_str!("../../../assets/data/world.ron")).unwrap();
        assert_eq!(
            constant("COARSE"),
            [world.levels[0].reach],
            "the first level in world.ron has moved: write its reach into surface.wesl"
        );
    }

    /// The corners of the water say how deep it is and where it flows to. Who writes that is another crate.
    #[test]
    fn the_shader_reads_the_water_as_it_is_written() {
        let written = include_str!("../../flora/src/water.rs");
        for name in ["LEAST", "RANGE", "LEAN", "OPEN"] {
            assert_eq!(constant::<1>(name), constant_of(written, name), "{name}");
        }
    }

    /// The water has a picture of the ground below it, or its bottom would look different from the shore.
    #[test]
    fn water_shows_the_ground() {
        assert_eq!(cloth(Surface::Water).0, cloth(Surface::Ground).0);
    }

    /// Nearby, the pattern gets blurred on the way there until only its smallest version is left. The simpler shader has that as a number.
    #[test]
    fn the_plain_pattern_is_the_smallest_version_of_the_painted_one() {
        let pattern = paint::patterns(&photos::tests::photo("moss")).unwrap();
        let smallest = pattern.data.as_ref().unwrap().last_chunk::<4>().unwrap();
        let [_, patches, height, light] = smallest.map(|part| f32::from(part) / 255.0);
        let (is, expected) = (Vec4::from(constant("PLAIN")).yzw(), vec3(patches, height, light));
        assert!(
            is.abs_diff_eq(expected, 0.002),
            "{is} in the shader, {expected} in the picture"
        );
    }

    /// The relief of the larger picture gets blurred there as well. Its smallest version has to be flat, or everything would lean to one side.
    #[test]
    fn nothing_is_left_of_the_relief_in_its_smallest_version() {
        let photographs = ["ground", "bark", "planks", "stone", "mud", "metal"];
        let reliefs = photographs.map(|name| photos::surface(&photos::tests::photo(name), 2).unwrap().slopes);
        for (name, relief) in photographs.iter().zip(reliefs) {
            let smallest = *relief.unwrap().data.unwrap().last_chunk::<2>().unwrap();
            assert!(
                smallest.iter().all(|slope| slope.abs_diff(128) <= 1),
                "{name}: {smallest:?}"
            );
        }
    }

    /// What the simpler shader is for: beyond the soft shadows a pixel needs seven lookups, in the distance five.
    #[test]
    fn the_shader_of_the_distance_looks_up_less() {
        let of_solid = stages().1.rsplit_once("@fragment").unwrap().1;
        let lines: Vec<&str> = of_solid.lines().map(str::trim).collect();
        let is_for_all = |two: &&[&str]| two[1].contains("textureSample") && !two[0].starts_with('@');
        // Two of the photograph and one of its relief. The light through the leaves and the shadow are looked up in `sunlight`.
        assert_eq!(lines.windows(2).filter(is_for_all).count(), 3);
    }

    /// Water lies on a surface like a second coat. When it replaced what the surface mirrors itself, wet bark and wet metal were duller than dry
    /// ones. The examples `ground` and `review_wet` look at the pictures.
    #[test]
    fn water_only_adds_to_what_a_surface_mirrors() {
        let (_, pixels) = stages();
        let wet = pixels.split_once("if wet > 0.0 {").unwrap().1;
        let wet = wet.split_once("\n    }\n").unwrap().0;
        for light in ["spark", "mirrored"] {
            let changes: Vec<&str> = wet
                .lines()
                .map(str::trim)
                .filter(|line| line.starts_with(light))
                .collect();
            assert!(!changes.is_empty(), "wet things do not shine: {light}");
            let adds = format!("{light} += ");
            assert!(changes.iter().all(|line| line.starts_with(&adds)), "{changes:?}");
        }
    }

    /// WebGL2 has no samplers of their own: where a picture is read with two of them, the browser gets no program at all.
    #[test]
    fn every_picture_is_read_with_one_sampler() {
        for shader in SHADERS {
            let mut samplers = BTreeMap::new();
            for lookup in shader.split("textureSample").skip(1) {
                let mut names = lookup.split_once('(').unwrap().1.split(", ");
                let (picture, sampler) = (names.next().unwrap(), names.next().unwrap());
                assert_eq!(*samplers.entry(picture).or_insert(sampler), sampler, "{picture}");
            }
            assert!(!samplers.is_empty());
        }
    }

    /// WebGL2 promises 12 uniform buffers for one shader, and 9 of them are the engine's: the view, the lights, three for the clusters, the time, the
    /// probes, the haze and the mesh. The example `figures` asks a graphics chip that keeps to the promise.
    #[test]
    fn no_shader_needs_more_than_one_buffer_of_its_own() {
        for shader in SHADERS {
            let first = shader.lines().next().unwrap();
            let own = shader
                .lines()
                .filter(|line| line.contains("@group(constants::MATERIAL_BIND_GROUP)"));
            assert_eq!(own.filter(|line| line.contains("var<uniform>")).count(), 1, "{first}");
            // A buffer in the storage a browser with WebGL2 does not have at all.
            assert!(!shader.contains("var<storage"), "{first}");
        }
    }

    /// The buffers have no names: a field in another place would be read as something else. The one of heroes is looked at here, those of the air
    /// and the light where they are.
    #[test]
    fn the_shader_of_heroes_reads_its_numbers_in_the_order_in_which_they_are_written() {
        let fields = |text: &str| {
            let body = text
                .split_once("struct Numbers {")
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            let lines = body.lines().map(str::trim).filter(|line| !line.starts_with("//"));
            let names = lines.filter_map(|line| Some(line.split_once(": ")?.0.to_owned()));
            names.collect::<Vec<_>>()
        };
        for (written, read) in [
            (include_str!("figure.rs"), include_str!("figure.wesl")),
            (include_str!("air.rs"), include_str!("air.wesl")),
        ] {
            let written: Vec<_> = fields(written).iter().map(|name| name.replace("pub ", "")).collect();
            assert!(written.len() >= 3);
            assert_eq!(written, fields(read));
        }
    }

    /// `surface.wesl`: what runs for every vertex, and what runs for every pixel.
    fn stages() -> (&'static str, &'static str) {
        let vertices_and_pixels = include_str!("surface.wesl").split_once("@vertex").unwrap().1;
        vertices_and_pixels.split_once("\n}\n").unwrap()
    }

    /// A stem thinner than a pixel grows to a pixel and stays solid. When the light of the haze was mixed in to make it look thin, it was a row
    /// of bright dashes in front of every dark trunk.
    #[test]
    fn a_thin_stem_is_as_solid_as_a_thick_one() {
        let (vertices, pixels) = stages();
        assert!(vertices.contains("light.own.z"));
        assert!(!pixels.contains("own.z"));
    }

    /// The forest covers the picture several times over. All of this can be had from the vertices, or cheaper.
    #[test]
    fn a_pixel_does_no_work_that_a_vertex_can_do() {
        let (_, pixels) = stages();
        for dear in [
            "textureDimensions",
            "pow(",
            "exp(",
            "view.",
            "sway(",
            "footprint(",
            "glade(",
        ] {
            assert!(!pixels.contains(dear), "{dear}");
        }
    }
}
