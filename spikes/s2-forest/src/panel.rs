//! The interface sample: an opaque panel with every Italian letter and sign, drawn by the engine's interface.

use bevy::prelude::*;

/// Shared with `interface-proof.mjs`, which looks every character up in the font.
const SAMPLE: &str = include_str!("sample.txt");
/// The built-in font has no accented letters.
const FONT: &[u8] = include_bytes!("../../../assets/fonts/Cantarell-Regular.otf");

#[derive(Component)]
pub struct Panel;

pub fn spawn(commands: &mut Commands, fonts: &mut Assets<Font>) {
    let font = fonts.add(Font::from_bytes(FONT.to_vec()));
    commands.spawn((
        Panel,
        Node {
            position_type: PositionType::Absolute,
            left: px(48),
            top: px(48),
            padding: px(20).all(),
            border: px(2).all(),
            border_radius: BorderRadius::all(px(0)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.07, 0.10, 0.08)),
        BorderColor::all(Color::srgb(0.78, 0.66, 0.35)),
        children![(
            Text::new(SAMPLE.trim_end()),
            TextFont {
                font: font.into(),
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.93, 0.85)),
        )],
    ));
}

/// Left, top, width and height in physical pixels.
pub fn rect(node: &ComputedNode, transform: &UiGlobalTransform) -> [u32; 4] {
    let corner = transform.translation - node.size / 2.0;
    [corner.x, corner.y, node.size.x, node.size.y].map(|value| value.round() as u32)
}
