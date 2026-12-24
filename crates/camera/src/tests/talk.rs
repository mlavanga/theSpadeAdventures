use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_contracts::{ContractsPlugin, Does, Person, Places, Speech, Talk};

use super::super::talk::over_the_shoulder;
use super::*;

/// Where something is in the picture: from -1 to 1, to the right and up.
fn in_picture(view: &Transform, place: Vec3, aspect: f32) -> Vec2 {
    let half = (angle_of_view(&tuning().lens, aspect) * 0.5).tan();
    let seen = view.to_matrix().inverse().transform_point3(place);
    assert!(seen.z < -0.5, "behind the camera, or too close: {seen}");
    Vec2::new(seen.x / (-seen.z * half * aspect), seen.y / (-seen.z * half))
}

/// Half as wide as somebody is, in the same measure.
fn half_width(view: &Transform, place: Vec3, aspect: f32, metres: f32) -> f32 {
    let half = (angle_of_view(&tuning().lens, aspect) * 0.5).tan();
    metres / (view.translation.distance(place) * half * aspect)
}

/// The page covers the lower part of the picture from here on.
const PAGE: f32 = -0.25;

#[test]
fn both_who_talk_stand_side_by_side_above_the_page() {
    let solids = plain(vec![], vec![]);
    let talk = tuning().talk;
    for direction in 0..12 {
        let ahead = Quat::from_rotation_y(direction as f32 / 12.0 * TAU) * Vec3::NEG_Z;
        for away in [1.3, 1.45, 2.4] {
            for before in [Vec3::new(0.0, 3.0, 5.0), Vec3::new(-4.0, 2.0, -3.0)] {
                let person = ahead * away;
                let view = over_the_shoulder(&solids, Vec3::ZERO, person, before, &talk);
                for aspect in [4.0 / 3.0, 16.0 / 9.0, 2.2] {
                    let [hero, speaker] =
                        [Vec3::ZERO, person].map(|soles| in_picture(&view, soles + Vec3::Y * 1.6, aspect));
                    for face in [hero, speaker] {
                        assert!(face.x.abs() < 0.75, "at {aspect}: {face}");
                        assert!((0.1..0.75).contains(&face.y), "at {aspect}: {face}");
                    }
                    let widths = half_width(&view, Vec3::Y * 1.2, aspect, 0.3)
                        + half_width(&view, person + Vec3::Y * 1.2, aspect, 0.25);
                    assert!((hero.x - speaker.x).abs() > widths, "he hides who talks to him");
                    // More of the speaker than the head.
                    assert!(in_picture(&view, person + Vec3::Y * 0.75, aspect).y > PAGE);
                }
            }
        }
    }
}

/// The hero stands with his back between the trunks, or beside one.
#[test]
fn trunks_beside_the_hero_neither_hide_who_talks_nor_hold_the_camera() {
    let talk = tuning().talk;
    let person = Vec3::new(0.0, 0.0, -1.45);
    let forests = [
        vec![trunk(1.6, 1.4, 0.8)],
        vec![trunk(-1.6, 1.4, 0.8)],
        vec![trunk(1.2, -0.4, 0.3)],
        vec![trunk(1.9, 1.6, 0.9), trunk(-1.9, 1.6, 0.9)],
        vec![trunk(0.0, 1.3, 0.9)],
    ];
    for (number, trunks) in forests.into_iter().enumerate() {
        let solids = plain(trunks, vec![]);
        for before in [-4.0, 4.0] {
            let view = over_the_shoulder(&solids, Vec3::ZERO, person, Vec3::new(before, 2.0, 1.0), &talk);
            let eye = view.translation;
            assert!(is_free(&solids, eye), "{number}: {eye}");
            assert!(
                eye.with_y(0.0).length() > 0.7,
                "{number}: {eye} in the neck of the hero"
            );
            let face = person + Vec3::Y * 1.55;
            let hit = solids.cast(&mut Nearby::default(), eye, face - eye, 0.02);
            assert!(hit.is_none(), "{number}: a trunk hides who talks");
            for soles in [Vec3::ZERO, person] {
                let head = in_picture(&view, soles + Vec3::Y * 1.6, 16.0 / 9.0);
                assert!(head.x.abs() < 0.85 && (0.0..0.85).contains(&head.y), "{number}: {head}");
            }
        }
    }
}

#[test]
fn it_looks_at_whoever_talks_and_goes_back_behind_the_hero() {
    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, CameraPlugin))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .insert_resource(Realm {
            solids: plain(vec![], vec![]),
            places: Places::default(),
        });
    app.finish();
    app.cleanup();
    app.update();
    let set = |app: &mut App, phase: Option<Phase>| {
        match phase {
            Some(phase) => app.world_mut().resource_mut::<NextState<Phase>>().set(phase),
            None => app
                .world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::InGame),
        }
        app.update();
    };
    let eye = |app: &mut App| {
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&Transform, With<MainCamera>>();
        *cameras.single(world).expect("one camera")
    };
    set(&mut app, None);
    let hero = Hero {
        id: ron::from_str("ambra").expect("a hero"),
        held: 0,
    };
    app.world_mut()
        .spawn((hero, Body::new(Shape::HERO, Vec3::ZERO, 0.0), Way::default()));
    let mirta = Vec3::new(1.0, 0.0, -1.1);
    let id = ron::from_str("mirta").expect("a person");
    let person = Person { id, does: Does::Talks };
    app.world_mut().spawn((person, Transform::from_translation(mirta)));
    for _ in 0..60 {
        app.update();
    }
    let behind = eye(&mut app);
    let speech = Speech {
        who: id,
        text: "",
        answers: vec![""],
    };
    app.world_mut().resource_mut::<Talk>().0 = Some(speech);
    set(&mut app, Some(Phase::Talking));
    let view = eye(&mut app);
    let face = in_picture(&view, mirta + Vec3::Y * 1.55, 16.0 / 9.0);
    assert!(face.x.abs() < 0.2 && face.y > 0.1, "{face}");
    for _ in 0..30 {
        app.update();
        assert_eq!(eye(&mut app), view, "it stands still while they talk");
    }
    app.world_mut().resource_mut::<Talk>().0 = None;
    set(&mut app, Some(Phase::Running));
    let after = eye(&mut app);
    assert!(after.translation.distance(behind.translation) < 0.2, "{after:?}");
}
