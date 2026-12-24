//! Angles and powers for everything that makes a model.
//!
//! The maths libraries of two computers differ in the last digit of their results. A body is baked on one of them, and on all others a test
//! compares the file with the code (`body`). So the code of the models asks `libm`, which is a part of the program and the same everywhere.
//! Movements are never baked: they may ask the computer.

use bevy::prelude::*;

pub fn sin(angle: f32) -> f32 {
    rounded(libm::sinf(angle))
}

pub fn cos(angle: f32) -> f32 {
    rounded(libm::cosf(angle))
}

pub fn atan2(y: f32, x: f32) -> f32 {
    rounded(libm::atan2f(y, x))
}

pub fn pow(base: f32, exponent: f32) -> f32 {
    rounded(libm::powf(base, exponent))
}

/// Instead of `Quat::from_rotation_x`, which asks the computer.
pub fn about_x(angle: f32) -> Quat {
    Quat::from_xyzw(sin(0.5 * angle), 0.0, 0.0, cos(0.5 * angle))
}

pub fn about_y(angle: f32) -> Quat {
    Quat::from_xyzw(0.0, sin(0.5 * angle), 0.0, cos(0.5 * angle))
}

pub fn about_z(angle: f32) -> Quat {
    Quat::from_xyzw(0.0, 0.0, sin(0.5 * angle), cos(0.5 * angle))
}

/// A result as this computer has it. Only in a test it can be that of another one: see `elsewhere`.
#[cfg(not(test))]
#[inline]
pub(crate) fn rounded(result: f32) -> f32 {
    result
}

#[cfg(test)]
pub(crate) use elsewhere::rounded;

/// Another computer. Its last digits can differ with the same library too, because some chips multiply and add in one step.
#[cfg(test)]
pub(crate) mod elsewhere {
    use std::cell::RefCell;

    use ts_core::Rng;

    thread_local! {
        static SLIPS: RefCell<Option<Rng>> = const { RefCell::new(None) };
    }

    /// Does something as if every result of this module were off by up to two units of the last digit.
    pub fn run<T>(seed: u64, work: impl FnOnce() -> T) -> T {
        SLIPS.set(Some(Rng::new(seed, "slips")));
        let done = work();
        SLIPS.set(None);
        done
    }

    pub fn rounded(result: f32) -> f32 {
        let slip = SLIPS.with_borrow_mut(|slips| slips.as_mut().map_or(0.0, |rng| rng.range(-1.0, 1.0)));
        result + slip * f32::EPSILON * result.abs().max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_are_those_of_the_engine() {
        for angle in [-3.0, -0.4, 0.0, 0.32, 1.05, std::f32::consts::FRAC_PI_2, 6.0] {
            for (own, engine) in [
                (about_x(angle), Quat::from_rotation_x(angle)),
                (about_y(angle), Quat::from_rotation_y(angle)),
                (about_z(angle), Quat::from_rotation_z(angle)),
            ] {
                assert!(own.abs_diff_eq(engine, 1e-6), "{angle}: {own}, {engine}");
            }
        }
    }

    /// In the file of a kind everything that makes its model stands above its movements.
    #[test]
    fn no_model_asks_the_maths_library_of_the_computer() {
        const FOREIGN: [&str; 20] = [
            ".sin()",
            ".cos()",
            ".sin_cos()",
            ".tan()",
            ".asin()",
            ".acos()",
            ".atan()",
            ".atan2(",
            ".exp()",
            ".ln()",
            ".powf(",
            ".slerp(",
            ".to_linear()",
            "::from_angle",
            "::from_axis_angle",
            "::from_euler",
            "::from_rotation_x",
            "::from_rotation_y",
            "::from_rotation_z",
            "::from_scaled_axis",
        ];
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let kinds = std::fs::read_dir(format!("{source}/kinds")).expect("a folder");
        let mut files: Vec<_> = kinds.map(|file| file.expect("a file").path()).collect();
        files.retain(|file| !file.ends_with("mod.rs"));
        assert!(files.len() >= crate::kinds::BODIES.len(), "{files:?}");
        files.extend(["shape.rs", "clay.rs"].map(|name| format!("{source}/{name}").into()));
        let mut found = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).expect("a text");
            let model = text.split("\nimpl Motion for ").next().unwrap_or_default();
            for (number, line) in model.lines().enumerate() {
                if FOREIGN.iter().any(|word| line.contains(word)) {
                    found.push(format!("{}:{}: {}", file.display(), number + 1, line.trim()));
                }
            }
        }
        assert!(found.is_empty(), "take these from `maths`:\n{}", found.join("\n"));
    }
}
