//! For keys or for fingers. What both displays share, such as the compass, is there once and only changes its place and its size: `arrange` of
//! each module. What belongs to one of them alone carries [`Only`]. The player may change from one to the other at any moment.
//!
//! `arrange` runs when the form changes, and once before the first picture. So the numbers of both displays stand side by side there. Lengths
//! are pixels of the design, which grow with the screen. What hands need on every screen counts in logical pixels ([`Form::dp`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{Means, TOUCH_DESIGN};

use crate::eye::Eye;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub means: Means,
    /// For fingers: pixels of the design that are as long as one logical pixel of the screen.
    pub dp: f32,
    /// How much higher the buttons at the lower right stand than on a phone: hands hold a tablet further up.
    pub lift: f32,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            means: Means::Keys,
            dp: 1.0,
            lift: 0.0,
        }
    }
}

impl Form {
    pub fn is_touch(self) -> bool {
        self.means == Means::Touch
    }

    /// The first one with keys, the second one with fingers.
    pub fn pick<T>(self, keys: T, touch: T) -> T {
        if self.is_touch() { touch } else { keys }
    }

    /// A length of something for the hand. The display grows with a tablet, and thumbs do not: there it is as long as on a phone.
    pub fn by_hand(self, length: f32) -> f32 {
        length * self.dp.min(1.0)
    }

    /// From the edge of the screen to whatever is for fingers. The glass is round there.
    pub fn edge(self) -> f32 {
        EDGE * self.dp
    }
}

/// Logical pixels. One more than needed, because the engine rounds to whole pixels.
const EDGE: f32 = 17.0;
/// A display that is higher than this is that of a tablet, and there the buttons stand so many logical pixels higher.
const HIGH: f32 = 500.0;
const LIFT: f32 = 60.0;

/// Part of only one of the two displays.
#[derive(Component)]
pub struct Only(pub Means);

/// Follows what the player uses and the size of the screen.
pub fn fit(means: Res<Means>, scale: Res<UiScale>, eye: Eye, mut form: ResMut<Form>) {
    let now = match *means {
        // The scale does the rest.
        Means::Keys => Form::default(),
        Means::Touch => {
            let dp = 1.0 / scale.0.max(0.1);
            let is_tablet = eye.screen().unwrap_or(TOUCH_DESIGN).y > HIGH;
            Form {
                means: Means::Touch,
                dp,
                lift: if is_tablet { LIFT * dp } else { 0.0 },
            }
        }
    };
    form.set_if_neq(now);
}

pub fn choose(form: Res<Form>, mut parts: Query<(&Only, &mut Visibility)>) {
    for (only, mut visibility) in &mut parts {
        visibility.set_if_neq(if only.0 == form.means {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub fn is_touch(form: Res<Form>) -> bool {
    form.is_touch()
}

/// Changes places and sizes, and only if they are other ones: each costs a new layout.
#[derive(SystemParam)]
pub struct Shapes<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node>,
    letters: Query<'w, 's, &'static mut TextFont>,
}

impl Shapes<'_, '_> {
    pub fn node(&mut self, entity: Entity, node: Node) {
        if let Ok(mut old) = self.nodes.get_mut(entity) {
            old.set_if_neq(node);
        }
    }

    /// A square, as `look::symbol` makes it.
    pub fn symbol(&mut self, entity: Entity, size: f32) {
        self.node(
            entity,
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                ..default()
            },
        );
    }

    pub fn letters(&mut self, entity: Entity, size: f32) {
        if let Ok(mut old) = self.letters.get_mut(entity)
            && old.font_size != FontSize::Px(size)
        {
            old.font_size = FontSize::Px(size);
        }
    }
}
