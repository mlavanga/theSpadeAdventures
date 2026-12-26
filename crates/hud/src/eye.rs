//! Where a place of the forest is seen on the display.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use ts_contracts::MainCamera;

use crate::Display;

#[derive(SystemParam)]
pub struct Eye<'w, 's> {
    cameras: Query<'w, 's, (&'static Camera, &'static Transform), With<MainCamera>>,
    displays: Query<'w, 's, &'static ComputedNode, With<Display>>,
}

impl Eye<'_, '_> {
    /// Width and height of the display in pixels of the design. The forest may be drawn with fewer pixels.
    pub fn screen(&self) -> Option<Vec2> {
        let display = self.displays.iter().next()?;
        Some(size(display)).filter(|size| size.min_element() > 0.0)
    }

    /// The way from the camera to this place, and where the camera looks.
    pub fn way(&self, place: Vec3) -> Option<(Vec3, Vec3)> {
        let (_, eye) = self.cameras.iter().next()?;
        Some((place - eye.translation, eye.forward().into()))
    }

    /// In pixels of the design from the upper left corner. It may lie outside of the display. Nothing if it is behind the camera.
    pub fn see(&self, place: Vec3) -> Option<Vec2> {
        let (camera, eye) = self.cameras.iter().next()?;
        // The camera has just moved, and the engine follows at the end of the frame.
        let seen = camera.world_to_ndc(&GlobalTransform::from(*eye), place)?;
        let is_ahead = (0.0..=1.0).contains(&seen.z);
        let screen = self.screen()?;
        is_ahead.then(|| (Vec2::new(seen.x, -seen.y) + Vec2::ONE) / 2.0 * screen)
    }
}

/// Where a node was drawn last, in pixels of the design. Beside the camera of a phone that is another place than the one that it was given.
pub fn place((node, place): (&ComputedNode, &UiGlobalTransform)) -> Rect {
    Rect::from_center_size(place.translation * node.inverse_scale_factor, size(node))
}

/// Size of a node in pixels of the design.
pub fn size(node: &ComputedNode) -> Vec2 {
    node.size * node.inverse_scale_factor
}
