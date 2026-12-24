//! Tests of the review of part "light". Each one fails and shows one defect of the governor; none of them repairs anything.

use ts_quality::{Dial, Frame, Governor, Range, graphics};

const WINDOW: (u32, u32) = (1920, 1080);

fn governor() -> Governor {
    let graphics = graphics();
    let start = Dial {
        scale: 0.8,
        step: graphics.step_of(1.0),
    };
    Governor::new(graphics, Range::of(WINDOW, graphics), graphics.smooth, start)
}

/// Plays frames of this length until the dials move, for 20 seconds at most. Returns milliseconds and frames until then.
fn answer(governor: &mut Governor, interval: f32) -> Option<(f32, u32)> {
    let before = governor.dial();
    let mut frames = 0;
    while frames as f32 * interval < 20_000.0 {
        governor.frame(Frame { interval, busy: 8.0 });
        frames += 1;
        if governor.dial() != before {
            return Some((frames as f32 * interval, frames));
        }
    }
    None
}

/// The brief: "reacts to overload within half a second". The heavier the overload, the more it matters.
#[test]
fn every_overload_is_answered_within_half_a_second() {
    let mut late = vec![];
    for interval in [25.0, 40.0, 60.0, 100.0, 150.0, 200.0, 300.0] {
        // The slowest answer over many moments at which the overload can begin.
        let mut slowest = Some((0.0, 0));
        for calm in (300..420).step_by(7) {
            let mut governor = governor();
            // A short overload that is over, so that the governor has found its place, and then a quiet time.
            answer(&mut governor, 40.0);
            for _ in 0..calm {
                governor.frame(Frame {
                    interval: 16.667,
                    busy: 8.0,
                });
            }
            let answer = answer(&mut governor, interval);
            slowest = slowest.zip(answer).map(|(a, b)| if b.0 > a.0 { b } else { a });
        }
        // Three long frames are allowed, however long they are.
        if !slowest.is_some_and(|(time, frames)| time <= 500.0 || frames <= 3) {
            late.push((interval, slowest));
        }
    }
    assert!(
        late.is_empty(),
        "(ms per frame, slowest answer after ms and frames): {late:?}"
    );
}

/// `graphics.ron`: "The governor goes one row up or down at a time, so neighbours must look alike."
#[test]
fn the_view_shrinks_row_by_row() {
    let mut governor = governor();
    let mut last = governor.dial().step;
    let mut jumps = vec![];
    for _ in 0..600 {
        // The main thread is the bottleneck: fewer pixels do not help, the reach has to go down.
        governor.frame(Frame {
            interval: 33.333,
            busy: 30.0,
        });
        let step = governor.dial().step;
        if last.abs_diff(step) > 1 {
            jumps.push((graphics().steps[last].reach, graphics().steps[step].reach));
        }
        last = step;
    }
    assert!(jumps.is_empty(), "reach before and after a single frame: {jumps:?}");
}
