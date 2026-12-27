//! The pages on a phone and on a tablet: what can be read, pressed and moved there. The fingers come as the engine reports them.

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::window::{WindowResized, WindowScaleFactorChanged};
use ts_contracts::Means;

use super::*;
use crate::fingers::{Roll, Rolled, Slider};
use crate::items::{Item, Press};
use crate::options::Choice;
use crate::pages::map::{Paper, View};

/// Pixels and density of a small phone, of a usual one with a hole for its camera at one end, and of a tablet.
const SMALL: (u32, u32, f32) = (2220, 1080, 3.0);
const PHONE: (u32, u32, f32) = (3120, 1440, 3.5);
const TABLET: (u32, u32, f32) = (3200, 2136, 2.5);
/// 915 x 412 logical pixels
const LONG: (u32, u32, f32) = (2402, 1082, 2.625);

/// What a player without a keyboard cannot use, in all languages.
const KEYS: [&str; 24] = [
    "invio",
    "maiusc",
    "spazio",
    "tasto",
    "tasti",
    "tastiera",
    "puntatore", // Italian
    "enter",
    "shift",
    "space",
    "click",
    "key",
    "keys",
    "keyboard",
    "pointer", // English
    "intro",
    "mayús",
    "tecla",
    "teclas",
    "teclado",
    "puntero", // Spanish
    "esc",
    "tab",
    "clic",
];

struct Measured {
    name: String,
    /// In logical pixels of the screen
    rect: Rect,
    is_text: bool,
    is_in_list: bool,
}

impl Player {
    /// A game on this screen, which is touched.
    fn on(screen: (u32, u32, f32), saved: Option<Progress>) -> Self {
        let mut player = Self::new(saved);
        player.take(screen);
        player
    }

    /// From now on he holds this screen in his hands.
    fn take(&mut self, (width, height, density): (u32, u32, f32)) {
        let world = self.0.world_mut();
        let mut windows = world.query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>();
        let (window, mut its) = windows.single_mut(world).unwrap();
        its.resolution = WindowResolution::new(width, height).with_scale_factor_override(density);
        let size = its.resolution.size();
        world.write_message(WindowResized {
            window,
            width: size.x,
            height: size.y,
        });
        world.write_message(WindowScaleFactorChanged {
            window,
            scale_factor: density.into(),
        });
        world.insert_resource(Means::Touch);
        world.resource_mut::<Map>().travels = true;
        self.wait(0.1);
        assert_eq!(self.screen(), size);
    }

    fn set(&mut self, means: Means) {
        self.0.insert_resource(means);
        self.wait(0.1);
    }

    fn screen(&mut self) -> Vec2 {
        let world = self.0.world_mut();
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.single(world).unwrap().resolution.size()
    }

    fn feel(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let world = self.0.world_mut();
        let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
        let window = windows.single(world).unwrap();
        let touch = TouchInput {
            phase,
            position,
            window,
            force: None,
            id,
        };
        // The pages read the first one, and the pointers of the engine the second one.
        world.write_message(touch);
        world.write_message(WindowEvent::TouchInput(touch));
    }

    /// One finger goes down, moves on once per frame, and lifts.
    fn drag(&mut self, from: Vec2, way: Vec2, frames: u32) {
        self.feel(1, TouchPhase::Started, from);
        self.0.update();
        for frame in 1..=frames {
            self.feel(1, TouchPhase::Moved, from + way * frame as f32 / frames as f32);
            self.0.update();
        }
        self.feel(1, TouchPhase::Ended, from + way);
        self.0.update();
    }

    /// Where these words stand, in logical pixels of the screen.
    fn spot(&mut self, words: &str) -> Vec2 {
        let scale = self.get::<UiScale>().0;
        let place = self.find(words);
        place.unwrap_or_else(|| panic!("nowhere on the screen: {words}")) * scale
    }

    fn tap_at(&mut self, place: Vec2) {
        self.drag(place, Vec2::new(2.0, 1.0), 3);
        self.wait(0.6);
    }

    fn tap_on(&mut self, words: &str) {
        let place = self.spot(words);
        self.tap_at(place);
    }

    /// The back key of Android arrives like this.
    fn go_back(&mut self) {
        self.press(&[Escape]);
    }

    /// Everything that can be read or pressed, whether it is scrolled out of sight or not.
    fn measure(&mut self) -> Vec<Measured> {
        let density = {
            let world = self.0.world_mut();
            let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
            windows.single(world).unwrap().scale_factor()
        };
        let scale = self.get::<UiScale>().0;
        let world = self.0.world_mut();
        let mut parents = world.query::<&ChildOf>();
        let mut lists = world.query_filtered::<(), With<Roll>>();
        let mut papers = world.query_filtered::<(), With<Paper>>();
        let mut nodes = world.query::<(
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            (Option<&Text>, Option<&TextFont>),
            (Option<&Item>, Option<&Press>, Option<&Slider>),
        )>();
        let mut found = Vec::new();
        for (entity, node, transform, visibility, (text, font), (item, press, slider)) in nodes.iter(world) {
            let is_pressed = item.is_some() || press.is_some() || slider.is_some();
            if !visibility.get() || !(text.is_some() || is_pressed) {
                continue;
            }
            let mut above = Vec::new();
            let mut now = entity;
            while let Ok(child) = parents.get(world, now) {
                now = child.parent();
                above.push(now);
            }
            // The names on the map have tests of their own and may lie outside of the frame.
            if above.iter().any(|entity| papers.get(world, *entity).is_ok()) {
                continue;
            }
            let size = node.size() / density;
            let rect = Rect::from_center_size(transform.translation / density, size);
            let name = text.map_or_else(|| format!("{item:?} {press:?} {slider:?}"), |text| text.0.clone());
            if is_pressed {
                assert!(size.min_element() > 43.9, "{name} is only {size} large");
            }
            if let Some(FontSize::Px(letters)) = font.filter(|_| text.is_some()).map(|font| font.font_size) {
                let line = 1.2 * letters * scale;
                assert!(line >= 12.0, "\"{name}\" is written in lines of {line}");
            }
            found.push(Measured {
                name,
                rect,
                is_text: text.is_some(),
                is_in_list: above.iter().any(|entity| lists.get(world, *entity).is_ok()),
            });
        }
        found
    }

    /// Everything on this page is large enough, can be reached, and stands beside everything else. No key is named.
    fn check_for_fingers(&mut self, page: &str) {
        self.check_that_all_is_written(page);
        let screen = self.screen();
        let scale = self.get::<UiScale>().0;
        let rolled = *self.get::<Rolled>();
        let measured = self.measure();
        assert!(
            measured.iter().filter(|thing| thing.is_text).count() > 1,
            "{page} shows nothing"
        );
        // Room for the camera, in the middle of a short side
        let edge = Vec2::new(32.0, 0.0);
        let world = self.0.world_mut();
        let mut lists = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Roll>>();
        let list = lists.iter(world).next().map(|(node, transform)| {
            let share = node.inverse_scale_factor() * scale;
            Rect::from_center_size(transform.translation * share, node.size() * share)
        });
        for (index, one) in measured.iter().enumerate() {
            let (name, rect) = (&one.name, one.rect);
            if rect.width() < screen.x - 1.0 {
                let [least, most] = [edge.x, screen.x - edge.x];
                assert!(
                    rect.min.x >= least && rect.max.x <= most,
                    "{page}: {name} at {rect:?} of {screen}"
                );
            }
            // Out of the list, or as far as the list can bring it into sight
            let [top, bottom] = match list.filter(|_| one.is_in_list) {
                Some(list) => {
                    let top = list.min.y - rolled.at * scale;
                    [top, top + list.height() + rolled.most * scale]
                }
                None => [0.0, screen.y],
            };
            assert!(
                rect.min.y >= top - 1.0 && rect.max.y <= bottom + 1.0,
                "{page}: {name} at {rect:?} is not between {top} and {bottom}"
            );
            if let Some(list) = list.filter(|_| !one.is_in_list) {
                let common = rect.intersect(list);
                assert!(
                    common.width() < 1.0 || common.height() < 1.0,
                    "{page}: {name} on the list"
                );
            }
            if one.is_text {
                let words = name.to_lowercase();
                let mut words = words.split(|letter: char| !letter.is_alphabetic());
                assert!(!words.any(|word| KEYS.contains(&word)), "{page}: {name}");
            }
            for other in measured[..index]
                .iter()
                .filter(|other| other.is_in_list == one.is_in_list)
            {
                let common = one.rect.intersect(other.rect);
                let holds = |outer: Rect, inner: Rect| {
                    let outer = outer.inflate(0.6);
                    outer.contains(inner.min) && outer.contains(inner.max)
                };
                // Words stand on what they belong to, and a small thing to press may lie on a large one.
                let is_on_it = !(one.is_text && other.is_text)
                    && (!one.is_text && holds(one.rect, other.rect) || !other.is_text && holds(other.rect, one.rect));
                assert!(
                    common.width() < 1.0 || common.height() < 1.0 || is_on_it,
                    "{page}: {name} at {:?} covers {} at {:?}",
                    one.rect,
                    other.name,
                    other.rect
                );
            }
        }
    }
}

/// From the first page to the last one with taps and the back key alone. Every page is measured.
fn every_page_on(screen: (u32, u32, f32), has_large_texts: bool) {
    let mut player = Player::on(screen, Some(saved()));
    player.write_larger(has_large_texts);
    player.check_for_fingers("title");
    player.tap_on("Tocca per iniziare");
    player.check_for_fingers("menu");
    for (page, parts) in [
        ("Opzioni", &["Immagine", "Suono", "Lingua", "Gioco"][..]),
        ("Superpoteri", &["Ambra", "Toro", "Iara", "Zeno"]),
        ("Comandi", &[]),
        ("Riconoscimenti", &[]),
    ] {
        player.tap_on(page);
        assert_ne!(player.page(), Some(flow::Page::Menu), "{page}");
        player.check_for_fingers(page);
        for part in parts {
            player.tap_on(part);
            player.check_for_fingers(&format!("{page}, {part}"));
        }
        assert!(player.find("Tasti").is_none(), "there are no keys to change");
        player.go_back();
        assert_eq!(player.page(), Some(flow::Page::Menu), "{page}");
    }
    player.tap_on("Nuova partita");
    player.check_for_fingers("question");
    player.tap_on("Sì, inizia da capo");
    assert_eq!(player.page(), Some(flow::Page::Heroes));
    for hero in ["Toro", "Iara", "Zeno", "Ambra"] {
        // It stands on the card and, once that is lit, above everything about him.
        player.tap_on(hero);
        assert_eq!(player.page(), Some(flow::Page::Heroes), "first he is looked at");
        player.check_for_fingers(hero);
    }
    player.tap_on("Scegli");
    assert_eq!(player.page(), Some(flow::Page::Trial));
    player.check_for_fingers("difficulty");
    player.tap_on("Facile");
    assert_eq!(player.phase(), Phase::Running);

    let mut realm = course().0;
    realm.places.landmarks = many_places();
    let altar = realm.places.altars[0];
    player.0.insert_resource(realm).insert_resource(GoalAt(Some(altar)));
    player.0.world_mut().resource_mut::<Game>().0.places_found = many_places()
        .iter()
        .skip(3)
        .map(|landmark| landmark.name.into())
        .collect();
    player.accept(&["rami", "campana", "ferri"]);
    player.interrupt();
    player.check_for_fingers("pause");
    for (words, page) in [("Eroe e incarichi", flow::Page::Sheet), ("Mappa", flow::Page::Map)] {
        player.tap_on(words);
        assert_eq!(player.page(), Some(page));
        player.check_for_fingers(words);
        player.go_back();
        assert_eq!(player.page(), Some(flow::Page::Pause));
    }
    player.tap_on("Riprendi");
    assert_eq!(player.phase(), Phase::Running);
    // The most that anybody can be asked: about every lord who still lives.
    let lords = &[
        "risposta-mapinguari",
        "risposta-colosso",
        "risposta-re",
        "risposta-ciao",
    ];
    for (text, answers) in [
        ("partita-recente-testo", GO_ON),
        ("partita-recente-testo", YES_NO),
        ("dialogo-mirta-signori-attesa", lords),
    ] {
        player.hear(text, answers);
        player.wait(0.6);
        player.check_for_fingers("conversation");
    }
    for (phase, name) in [(Phase::Fallen, "defeat"), (Phase::Won, "ending")] {
        player.turn(phase);
        player.check_for_fingers(name);
    }
    player.turn(Phase::Running);
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    player.wait(2.5);
    assert_eq!(player.page(), Some(flow::Page::Conflict));
    player.check_for_fingers("conflict");
}

#[test]
fn every_page_fits_a_small_phone() {
    every_page_on(SMALL, false);
}

#[test]
fn every_page_fits_a_phone() {
    every_page_on(PHONE, false);
}

#[test]
fn every_page_fits_a_tablet() {
    every_page_on(TABLET, false);
}

#[test]
fn every_page_fits_a_small_phone_with_large_texts() {
    every_page_on(SMALL, true);
}

#[test]
fn every_page_fits_a_phone_with_large_texts() {
    every_page_on(LONG, true);
}

#[test]
fn every_page_fits_a_tablet_with_large_texts() {
    every_page_on(TABLET, true);
}

/// On Windows a window that has been put away has the size 0 x 0, and nobody forbids one of ten pixels. The open map stopped the program.
#[test]
fn a_window_without_room_stops_nothing() {
    for size in [(0, 0), (1, 1), (100, 10), (10, 100)] {
        for means in [Means::Touch, Means::Keys] {
            let mut player = Player::on(TABLET, Some(saved()));
            player.set(means);
            player.press(&[Enter, Enter]);
            for (panel, page) in [(Panel::Map, flow::Page::Map), (Panel::Sheet, flow::Page::Sheet)] {
                player.ask_for(panel);
                for (width, height) in [size, (2560, 1600)] {
                    player.take((width, height, 2.0));
                    player.set(means);
                    player.wait(0.5);
                    assert_eq!(player.page(), Some(page), "{width} x {height}, {means:?}");
                }
                player.turn(Phase::Running);
            }
        }
    }
}

/// What the player finds instead of a menu with his game in it is longer than a summary.
#[test]
fn bad_news_fit_a_phone() {
    for has_large_texts in [false, true] {
        let mut player = Player::on(SMALL, None);
        player.write_larger(has_large_texts);
        player.tap_on("Tocca per iniziare");
        for (saved_game, trouble) in [
            (None, SaveTrouble::Lost),
            (None, SaveTrouble::TooNew),
            (Some(saved()), SaveTrouble::TooNew),
            (Some(saved()), SaveTrouble::Restored),
        ] {
            player.find_saved(saved_game, trouble);
            player.check_for_fingers(&format!("menu with {trouble:?}"));
            if trouble == SaveTrouble::TooNew {
                player.tap_on("Nuova partita");
                player.check_for_fingers(&format!("question with {trouble:?}"));
                player.tap_on("No, torna indietro");
            }
        }
    }
}

/// The first picture is laid out before anybody knows the screen.
#[test]
fn the_loading_page_has_the_form_of_a_phone() {
    for screen in [SMALL, PHONE, TABLET] {
        let mut player = Player::begin(None);
        player.take(screen);
        assert_eq!(player.state(), AppState::Loading);
        let [wait, tip] = ["caricamento", "consiglio-altari"]
            .map(|name| ts_i18n::text(ts_i18n::Key::find(name).unwrap()))
            .map(|words| player.spot(&words).y);
        assert!(tip - wait > 32.0, "{} pixels between the two lines", tip - wait);
        player.check_for_fingers("loading");
    }
}

/// On a phone the choices stand two in a line, whatever its pixels do to the last digit of a width. One below the other the last ones would
/// end below the screen, and nobody could leave the game.
#[test]
fn every_choice_of_the_pause_is_there_on_every_phone() {
    let mut player = Player::on(PHONE, Some(saved()));
    player.tap_on("Tocca per iniziare");
    player.tap_on("Continua");
    player.interrupt();
    let mut wrong = Vec::new();
    for density in [2.0_f32, 2.625, 3.0, 3.5] {
        for width in (648..=960).step_by(28) {
            player.take(((width as f32 * density) as u32, (390.0 * density) as u32, density));
            let [first, second, last] = ["Riprendi", "Salva", "Torna al menu"].map(|words| player.spot(words).y);
            if (first - second).abs() > 1.0 || first < 0.0 || last > 390.0 {
                wrong.push((width, density, first, second, last));
            }
        }
    }
    assert!(wrong.is_empty(), "{} screens: {wrong:?}", wrong.len());
}

#[test]
fn a_finger_moves_a_page_and_presses_nothing() {
    let mut player = Player::on(PHONE, Some(saved()));
    player.tap_on("Tocca per iniziare");
    player.tap_on("Continua");
    player.accept(&["rami", "campana", "ferri"]);
    player.ask_for(Panel::Sheet);
    assert_eq!(player.page(), Some(flow::Page::Sheet));
    let place = player.spot("Cuori di rame");
    player.drag(place, Vec2::new(3.0, -70.0), 7);
    let moved = player.get::<Rolled>().at;
    assert!(moved > 50.0, "the list has moved by {moved} pixels");
    // It glides on, stays where it comes to rest, and never leaves its room.
    player.wait(1.5);
    let rests = *player.get::<Rolled>();
    assert!(
        rests.at > moved && rests.at <= rests.most,
        "from {moved} to {}",
        rests.at
    );
    player.wait(0.5);
    assert_eq!(player.get::<Rolled>().at, rests.at);
    assert!(player.spot("Cuori di rame").y < place.y - 50.0);
    assert!(player.follows().is_empty(), "a finger that moves presses nothing");
    assert_eq!(player.page(), Some(flow::Page::Sheet));
    let middle = 0.5 * player.screen();
    player.drag(middle, Vec2::Y * 300.0, 6);
    player.wait(1.5);
    assert_eq!(player.get::<Rolled>().at, 0.0);
    // A tap chooses what it touches, and the list stays where it is.
    player.drag(place, Vec2::Y * -60.0, 6);
    player.wait(1.5);
    let rests = player.get::<Rolled>().at;
    assert!(rests > 0.0);
    player.tap_on("Cuori di rame");
    assert_eq!(player.follows(), [Follow("ferri")]);
    assert_eq!(player.get::<Rolled>().at, rests);
}

/// Middle and size of a scale in logical pixels.
fn scale_of(player: &mut Player, choice: Choice) -> (Vec2, Vec2) {
    let scale = player.get::<UiScale>().0;
    let world = player.0.world_mut();
    let mut sliders = world.query::<(&Slider, &ComputedNode, &UiGlobalTransform)>();
    let mut sliders = sliders.iter(world);
    let (_, node, transform) = sliders.find(|(slider, ..)| slider.choice == choice).expect("a scale");
    let share = node.inverse_scale_factor() * scale;
    (transform.translation * share, node.size() * share)
}

#[test]
fn a_scale_follows_the_finger() {
    for screen in [PHONE, TABLET] {
        let mut player = Player::on(screen, Some(saved()));
        player.tap_on("Tocca per iniziare");
        player.tap_on("Opzioni");
        player.tap_on("Suono");
        let (middle, size) = scale_of(&mut player, Choice::Volume);
        let at = |share: f32| middle + Vec2::X * (share - 0.5) * size.x;
        let volume = |player: &Player| player.get::<Options>().0.volume;
        player.feel(1, TouchPhase::Started, at(0.2));
        player.0.update();
        let before = volume(&player);
        for share in [0.3, 0.6, 0.9, 1.4, 0.5, -0.3, 0.4] {
            player.feel(1, TouchPhase::Moved, at(share));
            player.0.update();
            let goal = share.clamp(0.0, 1.0);
            assert!((volume(&player) - goal).abs() < 0.06, "{} at {share}", volume(&player));
        }
        player.feel(1, TouchPhase::Ended, at(0.4));
        player.wait(0.2);
        assert_ne!(before, 0.4);
        assert!((volume(&player) - 0.4).abs() < 0.01);
        player.tap_at(at(0.7));
        assert!((volume(&player) - 0.7).abs() < 0.01, "a tap sets it as well");
        // Across it the finger means the list.
        player.drag(at(0.1), Vec2::Y * -60.0, 5);
        player.wait(0.5);
        assert!((volume(&player) - 0.7).abs() < 0.01);
    }
}

/// The place of a point of the world on the screen, in logical pixels, however the sheet is stretched.
fn seen(player: &mut Player, at: Vec3) -> Vec2 {
    let scale = player.get::<UiScale>().0;
    let world = player.0.world_mut();
    let chart = world.resource::<Map>().chart(world.resource::<Realm>());
    let mut papers = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Paper>>();
    let (node, transform) = papers.single(world).expect("the map is open");
    let place = transform.transform_point2((chart.share(at) - 0.5) * node.size());
    place * node.inverse_scale_factor() * scale
}

#[test]
fn the_map_moves_with_one_finger_and_grows_with_two() {
    for screen in [PHONE, TABLET] {
        let mut player = Player::on(screen, Some(saved()));
        player.tap_on("Tocca per iniziare");
        player.tap_on("Continua");
        let altar = player.get::<Realm>().places.altars[0];
        player.stand(altar + Vec3::new(4.0, 0.0, 6.0));
        player.ask_for(Panel::Map);
        assert_eq!(player.page(), Some(flow::Page::Map));
        let size = player.screen();
        let middle = Vec2::new(0.64 * size.x, 0.5 * size.y);
        let side = |player: &Player| player.get::<View>().side;
        // Two fingers, and the point between them stays between them.
        let before = side(&player);
        let [one, two] = [middle - Vec2::X * 50.0, middle + Vec2::X * 50.0];
        for (id, at) in [(1, one), (2, two)] {
            player.feel(id, TouchPhase::Started, at);
            player.0.update();
        }
        for step in 1..=10 {
            let more = Vec2::X * 5.0 * step as f32;
            player.feel(1, TouchPhase::Moved, one - more);
            player.feel(2, TouchPhase::Moved, two + more);
            player.0.update();
        }
        let grown = side(&player) / before;
        assert!((grown - 2.0).abs() < 0.02, "{grown} times as large");
        player.feel(1, TouchPhase::Ended, one - Vec2::X * 50.0);
        player.feel(2, TouchPhase::Ended, two + Vec2::X * 50.0);
        player.wait(0.3);
        let world = player.0.world_mut();
        let mut papers = world.query::<&Paper>();
        let drawn = papers.single(world).unwrap().side;
        assert_eq!(drawn, side(&player), "names and signs have found their room anew");
        // One finger takes the sheet along.
        let place = seen(&mut player, altar);
        let way = Vec2::new(-38.0, 24.0);
        player.drag(middle, way, 8);
        player.wait(0.2);
        let moved = seen(&mut player, altar) - place;
        // All but what tells a movement from a tap
        assert!((moved - way).length() < 11.0, "the map has moved by {moved}");
        assert!(player.travels().is_empty(), "nobody travels while he looks around");
        assert_eq!(player.page(), Some(flow::Page::Map));
        // There is no end of the paper to be seen, however far the finger goes.
        for _ in 0..6 {
            player.drag(middle, Vec2::new(140.0, 90.0), 4);
        }
        player.wait(0.1);
        let view = *player.get::<View>();
        assert!(view.middle.min_element() > 0.1, "{view:?}");
    }
}

#[test]
fn a_tap_on_the_map_leads_to_the_place() {
    let mut player = Player::on(PHONE, Some(saved()));
    player.tap_on("Tocca per iniziare");
    player.tap_on("Continua");
    let altar = player.get::<Realm>().places.altars[0];
    let ground = altar + Vec3::new(-14.0, 0.0, 9.0);
    player.stand(altar + Vec3::new(9.0, 0.0, 4.0));
    for (goal, aside, far) in [
        // A fingertip is larger than a sign.
        (altar, Vec2::new(-9.0, 7.0), 2.0),
        (ground, Vec2::ZERO, 3.0),
    ] {
        player.ask_for(Panel::Map);
        let place = seen(&mut player, goal) + aside;
        player.tap_at(place);
        let travels = player.travels();
        let [Travel(to)] = travels[..] else {
            panic!("{travels:?}")
        };
        let away = (to - goal).with_y(0.0).length();
        assert!(away < far, "{away} m away from the place");
        assert_eq!(player.phase(), Phase::Running);
    }
}

/// Between two pictures of a slow phone a finger can be down and up again. The engine itself makes no click of that.
#[test]
fn a_quick_tap_counts_once_and_leaves_no_light() {
    let mut player = Player::on(PHONE, Some(saved()));
    player.tap_on("Tocca per iniziare");
    let place = player.spot("Comandi");
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        player.feel(3, phase, place);
    }
    player.wait(0.6);
    assert_eq!(player.page(), Some(flow::Page::Controls));
    player.tap_at(Vec2::new(66.0, 40.0));
    assert_eq!(player.page(), Some(flow::Page::Menu), "the arrow at the top leads back");
    assert_eq!(player.lit(), [""; 0], "nothing is lit because a finger was there");
    // Only while it is there
    player.feel(3, TouchPhase::Started, place);
    player.wait(0.3);
    assert_eq!(player.lit(), ["Comandi"]);
    player.feel(3, TouchPhase::Canceled, place);
    player.wait(0.5);
    assert_eq!(player.lit(), [""; 0]);
    assert_eq!(player.page(), Some(flow::Page::Menu));
    // Whoever slips off means something else.
    player.drag(place, Vec2::new(70.0, 0.0), 5);
    player.wait(0.5);
    assert_eq!(player.page(), Some(flow::Page::Menu));
}

#[test]
fn a_swipe_brings_the_next_hero_and_a_tap_chooses_him() {
    let mut player = Player::on(PHONE, None);
    player.tap_on("Tocca per iniziare");
    player.tap_on("Nuova partita");
    let middle = 0.5 * player.screen();
    let hero = |player: &Player| player.get::<flow::Candidate>().0;
    assert_eq!(hero(&player), HeroId::ALL[0]);
    player.drag(middle, Vec2::new(-120.0, 6.0), 6);
    player.wait(0.3);
    assert_eq!(hero(&player), HeroId::ALL[1]);
    player.drag(middle, Vec2::new(120.0, 6.0), 6);
    player.wait(0.3);
    assert_eq!(hero(&player), HeroId::ALL[0]);
    let card = player.spot("il Guardiano");
    player.tap_at(card);
    assert_eq!((hero(&player), player.page()), (HeroId::Toro, Some(flow::Page::Heroes)));
    player.tap_at(card);
    assert_eq!(player.page(), Some(flow::Page::Trial));
}

/// Whoever puts a keyboard beside his tablet finds the pages that he knows, and the other way round.
#[test]
fn the_pages_change_with_what_the_player_uses() {
    let mut player = Player::on(TABLET, Some(saved()));
    assert!(player.find("Tocca per iniziare").is_some());
    player.0.insert_resource(Means::Keys);
    player.wait(0.1);
    assert!(player.find("Premi INVIO per iniziare").is_some());
    player.press(&[Enter]);
    assert_eq!(player.lit(), ["Continua"]);
    assert!(player.find("Invio").is_some());
    player.0.insert_resource(Means::Touch);
    player.wait(0.3);
    assert_eq!(player.lit(), [""; 0]);
    assert!(player.find("Invio").is_none());
}

#[test]
fn a_tip_names_no_key_on_a_phone() {
    for tip in crate::loading::TIPS {
        let words = ts_i18n::text(tip[1]).to_lowercase();
        let mut words = words.split(|letter: char| !letter.is_alphabetic());
        assert!(!words.any(|word| KEYS.contains(&word)), "{}", ts_i18n::text(tip[1]));
    }
}
