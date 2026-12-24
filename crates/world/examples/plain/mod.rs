//! Plain materials, a sun and fog, so that the examples can show the forest without the parts of the game that dress it.

mod textures;

use bevy::light::CascadeShadowConfigBuilder;
use bevy::math::Affine2;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use ts_contracts::{MainCamera, Surface};

const FOG: Color = Color::linear_rgb(0.30, 0.42, 0.38);

/// One material for each [`Surface`].
#[derive(Resource)]
struct Wardrobe([Handle<StandardMaterial>; 10]);

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(FOG))
        .insert_resource(GlobalAmbientLight {
            color: Color::linear_rgb(0.72, 0.95, 0.90),
            brightness: 750.0,
            ..default()
        })
        .add_systems(Startup, light)
        .add_systems(PostUpdate, dress);
}

fn light(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let plain = |image: Handle<Image>, roughness: f32| StandardMaterial {
        base_color_texture: Some(image),
        perceptual_roughness: roughness,
        reflectance: 0.25,
        ..default()
    };
    let bark = images.add(textures::bark());
    let leaves = StandardMaterial {
        alpha_mode: AlphaMode::Mask(textures::CUT_OFF),
        cull_mode: None,
        // Four plants side by side, which stand for the sixteen of `ts_flora::Leaf`.
        uv_transform: Affine2::from_scale(vec2(0.25, 1.0)),
        reflectance: 0.05,
        ..plain(images.add(textures::plants()), 0.9)
    };
    // In the order of `Surface`.
    let wardrobe = [
        plain(images.add(textures::litter()), 0.95),
        plain(bark.clone(), 0.9),
        plain(bark, 0.9),
        plain(images.add(textures::vine()), 0.7),
        leaves.clone(),
        leaves,
        plain(images.add(textures::planks()), 0.85),
        plain(images.add(textures::stone()), 0.9),
        plain(images.add(textures::mud()), 0.25),
        plain(images.add(textures::metal()), 0.6),
    ];
    commands.insert_resource(Wardrobe(wardrobe.map(|material| materials.add(material))));
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(1.0, 0.90, 0.72),
            illuminance: 14_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.06,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 36.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(vec3(0.44, -0.788, 0.43), Vec3::Y),
    ));
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: std::f32::consts::PI / 3.0,
            ..default()
        }),
        Msaa::Off,
        DistanceFog {
            color: FOG,
            falloff: FogFalloff::ExponentialSquared { density: 0.0125 },
            ..default()
        },
        Transform::from_xyz(0.0, 4.0, 95.0),
    ));
}

/// The part of `ts_materials`.
fn dress(
    mut commands: Commands,
    wardrobe: Option<Res<Wardrobe>>,
    bare: Query<(Entity, &Surface), Without<MeshMaterial3d<StandardMaterial>>>,
) {
    if let Some(wardrobe) = wardrobe {
        for (entity, surface) in &bare {
            commands
                .entity(entity)
                .insert(MeshMaterial3d(wardrobe.0[*surface as usize].clone()));
        }
    }
}
