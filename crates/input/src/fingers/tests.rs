//! A usual phone, 915 x 412, with the buttons where the display has them, and hands that play on it.

use super::*;

const PHONE: Vec2 = Vec2::new(915.0, 412.0);
/// Middle and radius of the buttons
const PADS: [(Control, Vec2, f32); 3] = [
    (Control::Azione, Vec2::new(845.0, 342.0), 42.0),
    (Control::PotereUno, Vec2::new(760.0, 362.0), 31.0),
    (Control::Schiva, Vec2::new(850.0, 250.0), 28.0),
];
/// Something to press in the upper left corner
const LIST: Vec2 = Vec2::new(60.0, 40.0);

const LEFT: u64 = 7;
const RIGHT: u64 = 8;
const THIRD: u64 = 3;

fn tuning() -> TouchTuning {
    super::super::mapper::Tuning::read().pointer.touch
}

struct Phone {
    hand: Hand,
    tuning: TouchTuning,
    /// Milliseconds
    now: f64,
    /// Everything that the fingers have brought about
    presses: Vec<Control>,
    taps: Vec<Vec2>,
    turn: Vec2,
    zoom: f32,
}

impl Phone {
    fn new() -> Self {
        Self {
            hand: Hand::default(),
            tuning: tuning(),
            now: 5000.0,
            presses: Vec::new(),
            taps: Vec::new(),
            turn: Vec2::ZERO,
            zoom: 0.0,
        }
    }

    fn feel(&mut self, touched: Touched) {
        self.presses.extend(touched.press);
        self.taps.extend(touched.tap);
        self.turn += touched.turn;
        self.zoom += touched.zoom;
    }

    fn down(&mut self, finger: u64, place: Vec2) {
        let pad = PADS
            .iter()
            .find(|(_, middle, radius)| place.distance(*middle) <= *radius);
        let under = match pad {
            Some((control, ..)) => Under::Pad(*control),
            None if place.distance(LIST) < 30.0 => Under::Interface,
            None => Under::World,
        };
        let touched = self.hand.down(finger, place, self.now, under, PHONE, &self.tuning);
        self.feel(touched);
    }

    fn moved(&mut self, finger: u64, place: Vec2) {
        let touched = self.hand.moved(finger, place, self.now, &self.tuning);
        self.feel(touched);
    }

    fn up(&mut self, finger: u64, place: Vec2) {
        let touched = self.hand.up(finger, place, self.now, &self.tuning);
        self.feel(touched);
    }

    fn wait(&mut self, milliseconds: f64) {
        self.now += milliseconds;
    }

    /// Every finger goes on its own way at the same time, in steps of about 5 pixels, 8 milliseconds each.
    fn drag(&mut self, ways: &[(u64, Vec2, Vec2)]) {
        let longest = ways.iter().map(|(_, from, to)| from.distance(*to)).fold(0.0, f32::max);
        let steps = (longest / 5.0).ceil().max(1.0) as u32;
        for step in 1..=steps {
            self.wait(8.0);
            for (finger, from, to) in ways {
                self.moved(*finger, from.lerp(*to, step as f32 / steps as f32));
            }
        }
    }

    fn tap(&mut self, finger: u64, place: Vec2) {
        self.down(finger, place);
        self.wait(90.0);
        self.up(finger, place);
    }

    fn go(&self) -> Vec2 {
        self.hand.go(&self.tuning)
    }

    fn pads(&self) -> Vec<Control> {
        self.hand.pads().collect()
    }
}

fn assert_near(is: Vec2, expected: Vec2) {
    assert!(is.abs_diff_eq(expected, 1e-3), "{is} instead of {expected}");
}

#[test]
fn two_thumbs_and_a_third_finger_do_their_work_at_the_same_time() {
    let mut phone = Phone::new();
    let (thumb, action) = (Vec2::new(150.0, 300.0), PADS[0].1);
    phone.down(LEFT, thumb);
    phone.drag(&[(LEFT, thumb, thumb + Vec2::X * 52.0)]);
    assert_near(phone.go(), Vec2::X);
    phone.down(RIGHT, action);
    assert_eq!(
        (&phone.presses[..], &phone.pads()[..]),
        (&[Control::Azione][..], &[Control::Azione][..])
    );
    // The third one turns the view, then it taps on something.
    let aside = Vec2::new(600.0, 150.0);
    phone.down(THIRD, aside);
    phone.drag(&[
        (THIRD, aside, aside + Vec2::new(0.0, 112.0)),
        (LEFT, thumb + Vec2::X * 52.0, thumb + Vec2::X * 60.0),
    ]);
    phone.up(THIRD, aside + Vec2::new(0.0, 112.0));
    assert_near(phone.turn, Vec2::Y * 100.0);
    phone.tap(THIRD, aside);
    assert_eq!(phone.taps, [aside]);
    // And while two buttons are held.
    phone.down(THIRD, PADS[1].1);
    assert_eq!(phone.pads(), [Control::Azione, Control::PotereUno]);
    assert_eq!(phone.presses, [Control::Azione, Control::PotereUno]);
    assert_near(phone.go(), Vec2::X);
    phone.up(RIGHT, action);
    assert_eq!(phone.pads(), [Control::PotereUno]);
    phone.up(LEFT, thumb);
    assert_eq!((phone.go(), phone.hand.stick()), (Vec2::ZERO, None));
    phone.up(THIRD, PADS[1].1);
    assert!(phone.pads().is_empty());
    assert_eq!((phone.taps.len(), phone.presses.len(), phone.zoom), (1, 2, 0.0));
}

/// Whatever ten fingers do, the buttons that are held are those on which a finger has gone down and has not lifted yet.
#[test]
fn ten_fingers_come_and_go_in_any_order_and_none_stays() {
    let mut phone = Phone::new();
    let mut seed = 20_261_224_u32;
    let mut any = |count: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % count
    };
    // Where each finger went down, as long as it is on the screen
    let mut places: [Option<Vec2>; 10] = [None; 10];
    for _ in 0..20_000 {
        let finger = any(10) as usize;
        let place = Vec2::new(any(915) as f32, any(412) as f32);
        phone.wait(f64::from(any(40)));
        match (places[finger], any(3)) {
            (None, _) => {
                let place = PADS.get(any(6) as usize).map_or(place, |(_, middle, _)| *middle);
                phone.down(finger as u64, place);
                places[finger] = Some(place);
            }
            (Some(_), 0) => {
                phone.up(finger as u64, place);
                places[finger] = None;
            }
            (Some(_), _) => phone.moved(finger as u64, place),
        }
        let mut held = phone.pads();
        held.sort_by_key(|control| *control as u8);
        let is_held = |(_, middle, radius): &&(Control, Vec2, f32)| {
            places.iter().flatten().any(|place| place.distance(*middle) <= *radius)
        };
        let expected: Vec<_> = PADS.iter().filter(is_held).map(|(control, ..)| *control).collect();
        let mut expected = expected;
        expected.sort_by_key(|control| *control as u8);
        assert_eq!(held, expected);
        assert!(phone.go().length() <= 1.0 + 1e-6);
    }
    for finger in 0..10 {
        phone.up(finger, Vec2::ZERO);
    }
    assert!(phone.pads().is_empty() && phone.hand.stick().is_none() && phone.go() == Vec2::ZERO);
    assert!(phone.turn.is_finite() && phone.zoom.is_finite());
}

#[test]
fn a_finger_that_slides_off_its_button_holds_it_until_it_lifts() {
    let mut phone = Phone::new();
    let action = PADS[0].1;
    phone.down(RIGHT, action);
    // Over two other buttons, over the zone of the stick, and into the list in the corner.
    for (from, to) in [
        (action, PADS[1].1),
        (PADS[1].1, PADS[2].1),
        (PADS[2].1, Vec2::new(100.0, 300.0)),
        (Vec2::new(100.0, 300.0), LIST),
    ] {
        phone.drag(&[(RIGHT, from, to)]);
        assert_eq!(phone.pads(), [Control::Azione]);
        assert_eq!((phone.go(), phone.hand.stick()), (Vec2::ZERO, None));
    }
    phone.up(RIGHT, LIST);
    assert!(phone.pads().is_empty());
    assert_eq!((&phone.presses[..], phone.taps.len()), (&[Control::Azione][..], 0));
}

/// One thumb strikes and aims.
#[test]
fn a_thumb_on_a_button_turns_the_view_once_it_has_gone_a_long_way() {
    let mut phone = Phone::new();
    let action = PADS[0].1;
    phone.down(RIGHT, action);
    phone.wait(2000.0);
    phone.drag(&[(RIGHT, action, action - Vec2::X * 11.0)]);
    assert_eq!(phone.turn, Vec2::ZERO, "a thumb that holds a button trembles");
    phone.drag(&[(RIGHT, action - Vec2::X * 11.0, action - Vec2::X * 112.0)]);
    assert_near(phone.turn, Vec2::X * -100.0);
    assert_eq!(phone.pads(), [Control::Azione]);
    // A second finger turns it as well, and nothing is a pinch.
    let aside = Vec2::new(500.0, 200.0);
    phone.down(THIRD, aside);
    phone.wait(400.0);
    phone.drag(&[(THIRD, aside, aside + Vec2::Y * 50.0)]);
    assert_near(phone.turn, Vec2::new(-100.0, 50.0));
    assert_eq!(phone.zoom, 0.0);
}

/// Left, right, above the zone of the stick; with a tremble, and as slowly as it may be.
#[test]
fn a_finger_that_lifts_at_once_was_a_click_where_it_went_down() {
    for place in [Vec2::new(200.0, 250.0), Vec2::new(700.0, 180.0), Vec2::new(300.0, 30.0)] {
        for (tremble, time) in [
            (Vec2::ZERO, 60.0),
            (Vec2::new(7.0, -5.0), 120.0),
            (Vec2::new(-11.0, 2.0), 290.0),
        ] {
            let mut phone = Phone::new();
            phone.down(RIGHT, place);
            phone.wait(0.5 * time);
            phone.moved(RIGHT, place + tremble);
            assert!(phone.taps.is_empty(), "not before it lifts");
            phone.wait(0.5 * time);
            phone.up(RIGHT, place + tremble);
            assert_eq!(phone.taps, [place], "{tremble} in {time} ms");
            assert_eq!(
                (phone.turn, phone.zoom),
                (Vec2::ZERO, 0.0),
                "the view stays while somebody aims"
            );
            assert_eq!(phone.hand.stick(), None);
        }
    }
}

#[test]
fn a_short_drag_a_long_press_and_a_way_there_and_back_are_no_clicks() {
    let place = Vec2::new(700.0, 180.0);
    // Within 0.1 s, but too far
    let mut phone = Phone::new();
    phone.down(RIGHT, place);
    phone.drag(&[(RIGHT, place, place + Vec2::X * 32.0)]);
    phone.up(RIGHT, place + Vec2::X * 32.0);
    assert!(phone.taps.is_empty());
    assert_near(phone.turn, Vec2::X * 20.0);
    // The browser reports nothing between down and up.
    let mut phone = Phone::new();
    phone.down(RIGHT, place);
    phone.wait(60.0);
    phone.up(RIGHT, place + Vec2::Y * 72.0);
    assert!(phone.taps.is_empty());
    assert_near(phone.turn, Vec2::Y * 60.0);
    // Back where it began
    let mut phone = Phone::new();
    phone.down(RIGHT, place);
    phone.drag(&[(RIGHT, place, place + Vec2::X * 30.0)]);
    phone.drag(&[(RIGHT, place + Vec2::X * 30.0, place)]);
    phone.up(RIGHT, place);
    assert!(phone.taps.is_empty());
    // Too long
    for place in [place, Vec2::new(150.0, 300.0)] {
        let mut phone = Phone::new();
        phone.down(RIGHT, place);
        phone.wait(320.0);
        phone.up(RIGHT, place);
        assert!(phone.taps.is_empty() && phone.turn == Vec2::ZERO);
    }
}

/// Whoever aims slowly is not held up: after 0.3 s it cannot be a tap any more.
#[test]
fn a_finger_that_has_rested_turns_the_view_from_its_first_movement_on() {
    let mut phone = Phone::new();
    let place = Vec2::new(700.0, 180.0);
    phone.down(RIGHT, place);
    phone.wait(100.0);
    phone.moved(RIGHT, place + Vec2::X * 3.0);
    phone.wait(250.0);
    phone.moved(RIGHT, place + Vec2::X * 4.0);
    assert_near(phone.turn, Vec2::X);
    phone.moved(RIGHT, place + Vec2::X * 2.0);
    assert_near(phone.turn, -Vec2::X);
}

/// It begins without a leap, however far the first step is: many a browser says nothing about the first millimetres.
#[test]
fn the_view_does_not_leap_when_a_drag_begins() {
    let mut phone = Phone::new();
    let place = Vec2::new(700.0, 180.0);
    phone.down(RIGHT, place);
    phone.wait(16.0);
    phone.moved(RIGHT, place + Vec2::X * 16.0);
    assert_near(phone.turn, Vec2::X * 4.0);
    phone.moved(RIGHT, place + Vec2::X * 24.0);
    assert_near(phone.turn, Vec2::X * 12.0);
}

#[test]
fn two_fingers_zoom_by_their_distance_and_turn_by_their_common_way() {
    let mut phone = Phone::new();
    let (one, two) = (Vec2::new(600.0, 200.0), Vec2::new(700.0, 200.0));
    phone.down(RIGHT, one);
    phone.down(THIRD, two);
    phone.wait(400.0);
    // Apart, to twice the distance: twice as large.
    phone.drag(&[(RIGHT, one, one - Vec2::X * 50.0), (THIRD, two, two + Vec2::X * 50.0)]);
    assert!((phone.zoom - 2.0_f32.ln()).abs() < 1e-4, "{}", phone.zoom.exp());
    assert_near(phone.turn, Vec2::ZERO);
    // Together to the side and down
    let way = Vec2::new(40.0, 30.0);
    phone.drag(&[
        (RIGHT, one - Vec2::X * 50.0, one - Vec2::X * 50.0 + way),
        (THIRD, two + Vec2::X * 50.0, two + Vec2::X * 50.0 + way),
    ]);
    assert!((phone.zoom - 2.0_f32.ln()).abs() < 1e-2);
    assert_near(phone.turn, way);
    // Closer again. The one that stays turns the view alone afterwards.
    phone.drag(&[
        (RIGHT, one - Vec2::X * 50.0 + way, one + way),
        (THIRD, two + Vec2::X * 50.0 + way, two + way),
    ]);
    assert!(phone.zoom.abs() < 1e-2);
    phone.up(THIRD, two + way);
    let turned = phone.turn;
    phone.drag(&[(RIGHT, one + way, one)]);
    assert_near(phone.turn - turned, -way);
    phone.up(RIGHT, one);
    assert!(phone.taps.is_empty());
}

/// Nobody waits before he pinches. Neither finger was a click, also if one of them has hardly moved.
#[test]
fn a_quick_pinch_zooms_and_is_no_click() {
    for (way_of_one, factor) in [(60.0, 1.8..2.2), (3.0, 1.35..1.65)] {
        let mut phone = Phone::new();
        let (one, two) = (Vec2::new(600.0, 200.0), Vec2::new(700.0, 200.0));
        phone.down(RIGHT, one);
        phone.wait(12.0);
        phone.down(THIRD, two);
        let ends = (one - Vec2::X * way_of_one, two + Vec2::X * 60.0);
        phone.drag(&[(RIGHT, one, ends.0), (THIRD, two, ends.1)]);
        phone.up(RIGHT, ends.0);
        phone.up(THIRD, ends.1);
        assert!(phone.now < 5250.0, "it was quick");
        assert!(factor.contains(&phone.zoom.exp()), "{}", phone.zoom.exp());
        assert!(phone.taps.is_empty());
    }
}

#[test]
fn a_finger_can_tap_while_another_one_turns_the_view() {
    let mut phone = Phone::new();
    let (place, enemy) = (Vec2::new(700.0, 250.0), Vec2::new(560.0, 90.0));
    phone.down(RIGHT, place);
    phone.drag(&[(RIGHT, place, place + Vec2::X * 42.0)]);
    phone.down(THIRD, enemy);
    phone.drag(&[(RIGHT, place + Vec2::X * 42.0, place + Vec2::X * 92.0)]);
    phone.up(THIRD, enemy + Vec2::X * 2.0);
    assert_eq!(phone.taps, [enemy]);
    assert_near(phone.turn, Vec2::X * 80.0);
    assert_eq!(phone.zoom, 0.0, "the picture does not twitch");
}

#[test]
fn the_stick_comes_out_under_the_thumb_and_its_direction_counts_exactly() {
    let mut phone = Phone::new();
    let thumb = Vec2::new(160.0, 290.0);
    phone.down(LEFT, thumb);
    phone.wait(500.0);
    phone.moved(LEFT, thumb + Vec2::new(5.0, -5.0));
    assert_eq!(
        (phone.hand.stick(), phone.go()),
        (None, Vec2::ZERO),
        "it has hardly moved"
    );
    phone.moved(LEFT, thumb + Vec2::X * 8.0);
    assert_eq!(phone.hand.stick(), Some([thumb, thumb + Vec2::X * 8.0]));
    let reach = phone.tuning.stick_reach;
    for degrees in (0..360).step_by(15) {
        let way = Vec2::from_angle((degrees as f32).to_radians());
        // Up on the screen is ahead.
        let ahead = Vec2::new(way.x, -way.y);
        for (share, speed) in [(1.0, 1.0), (0.56, 0.5), (0.34, 0.25), (0.11, 0.0)] {
            phone.moved(LEFT, thumb + way * reach * share);
            assert!(
                phone.go().abs_diff_eq(ahead * speed, 1e-3),
                "{degrees}°, {share}: {}",
                phone.go()
            );
        }
    }
    phone.moved(LEFT, thumb);
    assert_eq!(phone.go(), Vec2::ZERO);
    assert_eq!(
        phone.hand.stick(),
        Some([thumb, thumb]),
        "it stays as long as the thumb does"
    );
    phone.up(LEFT, thumb);
    assert_eq!(phone.hand.stick(), None);
    assert!(phone.taps.is_empty() && phone.turn == Vec2::ZERO);
}

/// Whoever has run far to the right does not have to go all the way back to turn round.
#[test]
fn the_stick_follows_a_thumb_that_goes_farther() {
    let mut phone = Phone::new();
    let (thumb, reach) = (Vec2::new(100.0, 300.0), tuning().stick_reach);
    phone.down(LEFT, thumb);
    let far = thumb + Vec2::X * 230.0;
    phone.drag(&[(LEFT, thumb, far)]);
    assert_near(phone.go(), Vec2::X);
    assert_eq!(phone.hand.stick(), Some([far - Vec2::X * reach, far]));
    let back = far - Vec2::X * 2.0 * reach;
    phone.drag(&[(LEFT, far, back)]);
    assert_near(phone.go(), Vec2::NEG_X);
    // In one leap as well, also over the zone of the other hand and over a button.
    phone.moved(LEFT, PADS[0].1);
    assert_near(
        phone.go().normalize(),
        (PADS[0].1 - (far - Vec2::X * reach)).normalize() * Vec2::new(1.0, -1.0),
    );
    assert!((phone.go().length() - 1.0).abs() < 1e-5);
    assert_eq!((phone.presses.len(), phone.turn), (0, Vec2::ZERO));
}

#[test]
fn only_the_lower_left_part_of_the_screen_has_a_stick() {
    for (place, has_stick) in [
        (Vec2::new(405.0, 300.0), true),
        (Vec2::new(420.0, 300.0), false),
        (Vec2::new(200.0, 110.0), true),
        (Vec2::new(200.0, 95.0), false),
    ] {
        let mut phone = Phone::new();
        phone.down(LEFT, place);
        phone.wait(400.0);
        phone.drag(&[(LEFT, place, place + Vec2::X * 40.0)]);
        assert_eq!(phone.hand.stick().is_some(), has_stick, "{place}");
        assert_eq!(phone.go() != Vec2::ZERO, has_stick, "{place}");
        assert_near(phone.turn, if has_stick { Vec2::ZERO } else { Vec2::X * 40.0 });
    }
}

/// The thumb runs while another finger of the same hand taps. And if a browser forgets to say that a thumb has lifted, nobody runs for ever.
#[test]
fn the_stick_belongs_to_the_finger_that_came_last() {
    let mut phone = Phone::new();
    let (thumb, other) = (Vec2::new(150.0, 300.0), Vec2::new(300.0, 200.0));
    phone.down(LEFT, thumb);
    phone.drag(&[(LEFT, thumb, thumb - Vec2::Y * 52.0)]);
    phone.tap(THIRD, other);
    assert_eq!(phone.taps, [other]);
    assert_near(phone.go(), Vec2::Y);
    phone.down(THIRD, other);
    phone.drag(&[(THIRD, other, other + Vec2::X * 52.0)]);
    assert_eq!(phone.hand.stick(), Some([other, other + Vec2::X * 52.0]));
    phone.moved(LEFT, thumb);
    assert_near(phone.go(), Vec2::X);
    phone.up(THIRD, other);
    phone.moved(LEFT, thumb + Vec2::X * 30.0);
    assert_eq!(phone.go(), Vec2::ZERO, "the other one has nothing to do any more");
}

#[test]
fn what_the_interface_has_under_a_finger_belongs_to_it() {
    let mut phone = Phone::new();
    phone.tap(LEFT, LIST);
    phone.down(LEFT, LIST);
    phone.drag(&[(LEFT, LIST, Vec2::new(200.0, 300.0)), (RIGHT, LIST, LIST)]);
    phone.wait(400.0);
    phone.drag(&[(LEFT, Vec2::new(200.0, 300.0), PADS[0].1)]);
    assert_eq!((phone.taps.len(), phone.presses.len()), (0, 0));
    assert_eq!(
        (phone.turn, phone.go(), phone.hand.stick()),
        (Vec2::ZERO, Vec2::ZERO, None)
    );
}

/// The system takes a finger away, for a gesture of its own or because it was the ball of the hand. Or it says nothing at all.
#[test]
fn a_finger_that_gets_lost_leaves_nothing_behind() {
    let mut phone = Phone::new();
    let (thumb, action, aside) = (Vec2::new(150.0, 300.0), PADS[0].1, Vec2::new(600.0, 150.0));
    let hold = |phone: &mut Phone| {
        phone.down(LEFT, thumb);
        phone.moved(LEFT, thumb + Vec2::X * 52.0);
        phone.down(RIGHT, action);
        phone.down(THIRD, aside);
    };
    hold(&mut phone);
    phone.hand.lose(THIRD);
    phone.wait(50.0);
    phone.up(THIRD, aside);
    assert!(phone.taps.is_empty(), "a finger that was taken away has not lifted");
    assert_eq!(
        (phone.go(), &phone.pads()[..]),
        (Vec2::X, &[Control::Azione][..]),
        "the others go on"
    );
    phone.hand.lose(RIGHT);
    phone.hand.lose(LEFT);
    assert_eq!(
        (phone.go(), phone.pads().len(), phone.hand.stick()),
        (Vec2::ZERO, 0, None)
    );
    hold(&mut phone);
    phone.hand.clear();
    for (finger, place) in [(LEFT, thumb), (RIGHT, action), (THIRD, aside)] {
        phone.moved(finger, place + Vec2::splat(60.0));
        phone.up(finger, place);
    }
    assert_eq!(
        (phone.go(), phone.pads().len(), phone.taps.len(), phone.turn),
        (Vec2::ZERO, 0, 0, Vec2::ZERO)
    );
    // The same name again, although nobody has said that the finger had lifted
    hold(&mut phone);
    phone.down(LEFT, thumb);
    assert_eq!(phone.hand.stick(), None);
    phone.up(LEFT, thumb);
    assert_eq!(phone.taps, [thumb]);
}

/// The one that taps on "Pausa" and those that were on the screen then do nothing when the game goes on.
#[test]
fn fingers_from_before_a_pause_do_nothing_until_they_lift() {
    let mut phone = Phone::new();
    let (thumb, action, aside) = (Vec2::new(150.0, 300.0), PADS[0].1, Vec2::new(600.0, 150.0));
    phone.down(LEFT, thumb);
    phone.moved(LEFT, thumb + Vec2::X * 52.0);
    phone.down(RIGHT, action);
    phone.down(THIRD, aside);
    phone.hand.rest();
    assert_eq!(
        (phone.go(), phone.pads().len(), phone.hand.stick()),
        (Vec2::ZERO, 0, None)
    );
    phone.drag(&[(LEFT, thumb, aside), (RIGHT, action, thumb), (THIRD, aside, action)]);
    assert_eq!(
        (phone.go(), phone.pads().len(), phone.turn),
        (Vec2::ZERO, 0, Vec2::ZERO)
    );
    phone.up(THIRD, aside);
    assert!(phone.taps.is_empty());
    phone.up(LEFT, aside);
    phone.down(LEFT, thumb);
    phone.moved(LEFT, thumb - Vec2::X * 52.0);
    assert_near(phone.go(), Vec2::NEG_X);
}

#[test]
fn a_mouse_is_a_ghost_only_where_a_finger_has_just_been() {
    let mut traces = Traces::default();
    let tuning = tuning();
    let (one, other) = (Vec2::new(100.0, 300.0), Vec2::new(800.0, 300.0));
    assert!(!traces.is_near(one, 1000.0, &tuning), "nobody has touched anything");
    traces.leave(LEFT, one, 1000.0);
    traces.leave(RIGHT, other, 1500.0);
    for (place, now, is_ghost) in [
        (one, 1000.0, true),
        (one + Vec2::splat(20.0), 1990.0, true),
        (other, 1990.0, true),
        (one, 2100.0, false),
        (other, 2100.0, true),
        (other + Vec2::splat(40.0), 1600.0, false),
        (Vec2::new(450.0, 300.0), 1600.0, false),
    ] {
        assert_eq!(traces.is_near(place, now, &tuning), is_ghost, "{place} at {now}");
    }
    // More fingers than it remembers: the oldest trace goes.
    for finger in 0..9 {
        traces.leave(finger, Vec2::new(100.0 * finger as f32, 20.0), 3000.0 + finger as f64);
    }
    assert!(traces.is_near(Vec2::new(800.0, 20.0), 3100.0, &tuning));
    assert!(!traces.is_near(other, 2400.0, &tuning));
}
