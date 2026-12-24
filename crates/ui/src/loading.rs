//! The first thing that the player sees: the name of the game, a bar and a tip. It covers everything behind it until the title appears.

use bevy::prelude::*;
use ts_contracts::{AppState, Loading};
use ts_i18n::{Key, key, text};

use crate::look::{GOLD, IVORY, MIST, NIGHT, Symbol, approach, strong, symbol, words};

/// The name under which this part reports to [`Loading`].
const PART: &str = "ui";
/// So many frames show the cover before this part is ready. It has everything that needs a shader: text, pictures, round corners, gradients.
const SHOWN: u32 = 12;
const TIP_SECONDS: f32 = 6.0;
/// Seconds until the forest is visible behind the title.
const LIFTS: f32 = 0.9;

const TIPS: [Key; 7] = [
    key!("consiglio-altari"),
    key!("consiglio-slancio"),
    key!("consiglio-armi"),
    key!("consiglio-energia"),
    key!("consiglio-schivata"),
    key!("consiglio-bussola"),
    key!("consiglio-difficolta"),
];

#[derive(Component)]
pub struct Cover;
#[derive(Component)]
pub struct Inside;
#[derive(Component)]
pub struct Bar;
#[derive(Component)]
pub struct Tip;

pub fn build(app: &mut App) {
    app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
    app.add_systems(Startup, cover);
}

fn cover(mut commands: Commands) {
    let glow = RadialGradient {
        stops: vec![
            ColorStop::new(Color::srgb(0.06, 0.13, 0.085), percent(0)),
            ColorStop::new(NIGHT, percent(75)),
        ],
        position: UiPosition::CENTER,
        shape: RadialGradientShape::ClosestSide,
        ..default()
    };
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let bar = (
        Node {
            width: px(420),
            height: px(5),
            margin: UiRect::vertical(px(26)),
            border_radius: BorderRadius::all(px(3)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(IVORY.with_alpha(0.12)),
        children![(
            Bar,
            Node {
                width: percent(0),
                height: percent(100),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(GOLD),
        )],
    );
    commands.spawn((
        Cover,
        full.clone(),
        BackgroundColor(NIGHT),
        GlobalZIndex(100),
        // The title listens as soon as it shines through (`items::Sight`).
        Pickable::IGNORE,
        children![(
            Inside,
            full,
            BackgroundGradient::from(glow),
            Pickable::IGNORE,
            children![
                symbol(Symbol::Emblem, 104.0, GOLD),
                (
                    strong(text(key!("titolo")), 50.0, IVORY),
                    Node {
                        margin: UiRect::top(px(14)),
                        ..default()
                    }
                ),
                bar,
                words(text(key!("caricamento")), 17.0, MIST),
                (
                    Tip,
                    words(text(TIPS[0]), 19.0, IVORY),
                    TextLayout::justify(Justify::Center),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(64),
                        max_width: px(820),
                        ..default()
                    },
                ),
            ],
        )],
    ));
}

pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    mut loading: ResMut<Loading>,
    mut frames: Local<u32>,
    mut seconds: Local<f32>,
    mut covers: Query<(Entity, &mut BackgroundColor), With<Cover>>,
    insides: Query<Entity, With<Inside>>,
    mut bars: Query<&mut Node, With<Bar>>,
    mut tips: Query<&mut Text, With<Tip>>,
) {
    let Ok((cover, mut color)) = covers.single_mut() else {
        return;
    };
    let delta = time.delta_secs();
    if *state.get() != AppState::Loading {
        for inside in &insides {
            commands.entity(inside).despawn();
        }
        let left = approach(color.0.alpha(), 0.0, delta, LIFTS);
        color.0.set_alpha(left);
        if left == 0.0 {
            commands.entity(cover).despawn();
        }
        return;
    }
    *frames += 1;
    if *frames == SHOWN {
        loading.report(PART, 1.0);
    }
    let share = loading.share() * 100.0;
    for mut bar in &mut bars {
        if bar.width != percent(share) {
            bar.width = percent(share);
        }
    }
    let before = (*seconds / TIP_SECONDS) as usize;
    *seconds += delta;
    let now = (*seconds / TIP_SECONDS) as usize;
    if now != before {
        for mut tip in &mut tips {
            tip.0 = text(TIPS[now % TIPS.len()]).into_owned();
        }
    }
}
