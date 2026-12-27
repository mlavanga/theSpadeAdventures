//! Writes to the nodes of the display, and only if something really changes: the engine works for every change.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::look::rim_of;

#[derive(SystemParam)]
pub struct Brush<'w, 's> {
    texts: Query<'w, 's, &'static mut Text>,
    letters: Query<'w, 's, (&'static mut TextColor, Option<&'static mut TextShadow>)>,
    images: Query<'w, 's, &'static mut ImageNode>,
    grounds: Query<'w, 's, &'static mut BackgroundColor>,
    edges: Query<'w, 's, &'static mut BorderColor>,
    transforms: Query<'w, 's, &'static mut UiTransform>,
    visibilities: Query<'w, 's, &'static mut Visibility, Without<super::Display>>,
}

impl Brush<'_, '_> {
    /// Call it only when the text may be another one: a new one costs a new layout.
    pub fn write(&mut self, node: Entity, text: impl Into<String>) {
        let text = text.into();
        if let Ok(mut old) = self.texts.get_mut(node)
            && old.0 != text
        {
            old.0 = text;
        }
    }

    /// The dark rim around them, if they have one, comes and goes with them.
    pub fn letters(&mut self, node: Entity, color: Color) {
        if let Ok((mut old, rim)) = self.letters.get_mut(node) {
            old.set_if_neq(TextColor(color));
            if let Some(mut rim) = rim {
                rim.set_if_neq(rim_of(color.alpha()));
            }
        }
    }

    pub fn image(&mut self, node: Entity, rect: Option<Rect>) {
        if let Ok(mut old) = self.images.get_mut(node)
            && old.rect != rect
        {
            old.rect = rect;
        }
    }

    pub fn tint(&mut self, node: Entity, color: Color) {
        if let Ok(mut old) = self.images.get_mut(node)
            && old.color != color
        {
            old.color = color;
        }
    }

    pub fn ground(&mut self, node: Entity, color: Color) {
        if let Ok(mut old) = self.grounds.get_mut(node) {
            old.set_if_neq(BackgroundColor(color));
        }
    }

    pub fn edge(&mut self, node: Entity, color: Color) {
        if let Ok(mut old) = self.edges.get_mut(node) {
            old.set_if_neq(BorderColor::all(color));
        }
    }

    pub fn show(&mut self, node: Entity, is_visible: bool) {
        if let Ok(mut old) = self.visibilities.get_mut(node) {
            old.set_if_neq(if is_visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }

    /// Fills a bar to this share: its filling slides behind the edge.
    pub fn fill(&mut self, node: Entity, share: f32) {
        // Tenths of a percent are finer than a pixel.
        let gap = (share.clamp(0.0, 1.0) * 1000.0).round() / 10.0 - 100.0;
        self.transform(node, |transform| transform.translation = Val2::percent(gap, 0.0));
    }

    /// To the right by this share of its own width.
    pub fn slide(&mut self, node: Entity, share: f32) {
        self.transform(node, |transform| {
            transform.translation = Val2::percent(100.0 * share, 0.0)
        });
    }

    pub fn shift(&mut self, node: Entity, x: f32, y: f32) {
        self.transform(node, |transform| transform.translation = Val2::px(x, y));
    }

    pub fn turn(&mut self, node: Entity, angle: f32) {
        self.transform(node, |transform| transform.rotation = Rot2::radians(angle));
    }

    pub fn grow(&mut self, node: Entity, scale: f32) {
        self.transform(node, |transform| transform.scale = Vec2::splat(scale));
    }

    fn transform(&mut self, node: Entity, change: impl FnOnce(&mut UiTransform)) {
        if let Ok(mut old) = self.transforms.get_mut(node) {
            let mut new = *old;
            change(&mut new);
            old.set_if_neq(new);
        }
    }
}
