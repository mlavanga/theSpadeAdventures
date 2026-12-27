//! The language of the game: the one that the player has chosen in the options, and until then the one of the device or of the page.

use bevy::prelude::*;
use ts_contracts::Options;
use ts_i18n::{Language, speak};

use crate::platform;

/// The language of the device.
#[derive(Resource, Clone, Copy)]
pub struct TonguePlugin(Language);

impl TonguePlugin {
    /// Before everything else, because something may already go wrong before the engine starts.
    pub fn begin() -> Self {
        let own = platform::language();
        speak(own);
        Self(own)
    }
}

impl Plugin for TonguePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(*self).add_systems(First, follow);
    }
}

/// At the beginning of a frame, so that no picture shows two languages.
fn follow(options: Res<Options>, own: Res<TonguePlugin>) {
    let wanted = options.0.language.unwrap_or(own.0);
    if options.is_changed() && wanted != ts_i18n::language() {
        speak(wanted);
        platform::speaks(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_speaks_as_the_device_until_the_player_chooses() {
        let mut app = App::new();
        app.init_resource::<Options>().add_plugins(TonguePlugin(Language::Es));
        let mut hear = |change: fn(&mut Options)| {
            change(&mut app.world_mut().resource_mut::<Options>());
            app.update();
            ts_i18n::language()
        };
        assert_eq!(hear(|_| {}), Language::Es);
        assert_eq!(hear(|options| options.0.language = Some(Language::En)), Language::En);
        assert_eq!(hear(|options| options.0.is_calm = true), Language::En);
        // The options of somebody else who has never chosen one.
        assert_eq!(hear(|options| options.0.language = None), Language::Es);
        assert_eq!(hear(|options| options.0.language = Some(Language::It)), Language::It);
    }
}
