//! The switches of the experiment. The browser passes them as URL parameters (`?look=lean&scale=0.67`), the native
//! binary as arguments (`--look=lean --scale=0.67`). Both go through [`Config::set`], so they cannot drift apart.

use bevy::prelude::{Resource, UVec2};
use serde::Serialize;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// The engine's standard material.
    Stock,
    /// Our own material: one light, simple ambient, baked occlusion, cut-out, height and distance fog.
    Lean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scaler {
    /// The main pass draws into a corner of the full-size target, our own pass stretches it.
    Override,
    /// The 3D camera draws into a smaller image, a second camera shows it below the interface.
    Image,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Aa {
    None,
    Fxaa,
}

/// Shadow map filter: the engine's default takes nine hardware samples, the cheap one takes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ShadowFilter {
    Gauss,
    Hw,
}

/// Creation order of the chunk meshes. The engine draws opaque meshes by asset id, not by distance, so this decides how
/// much hidden surface gets shaded. `Shuffled` is the neutral case of a streamed world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Shuffled,
    Near,
    Far,
}

#[derive(Clone, Debug, PartialEq, Resource, Serialize)]
pub struct Config {
    pub look: Look,
    /// Share of the window resolution used for the 3D image, per axis.
    pub scale: f32,
    pub scaler: Scaler,
    pub shadow: bool,
    /// `None` means the default of the look: `gauss` for stock, `hw` for lean.
    pub filter: Option<ShadowFilter>,
    pub aa: Aa,
    pub bloom: bool,
    pub ui: bool,
    pub seed: u64,
    pub order: Order,
    /// Keeps a copy of every mesh in the main world, the engine's default. Without the copy the engine gives each mesh a
    /// metadata buffer of its own, and on WebGL2 it rebuilds three bind groups per loaded mesh in every frame.
    pub keep: bool,
    /// Share of the chunk meshes that are created. Fewer meshes show what a draw call costs.
    pub share: f32,
    /// Seconds to record after the warm-up; 0 runs without recording.
    pub bench: f32,
    pub warmup: f32,
    /// Keeps the camera at this second of its path.
    pub freeze: Option<f32>,
    /// Also measures GPU time (timer queries). Costs a little, so timing runs state it.
    pub gpu: bool,
    /// Browser only: the page counts draw calls and triangles (`web/recorder.js`), which makes the times worthless.
    pub count: bool,
    /// Moves the render scale up and down every half second while recording, as a resolution governor would.
    pub sweep: bool,
    /// Native only: wait for the display.
    pub vsync: bool,
    /// Native only: window size in logical pixels; the default is the whole screen.
    #[serde(skip)]
    pub window: Option<UVec2>,
    /// Native only: file for the result.
    #[serde(skip)]
    pub out: Option<String>,
    /// Native only: save a screenshot here once the picture is stable.
    #[serde(skip)]
    pub shot: Option<String>,
    /// Native only: quit after the run.
    #[serde(skip)]
    pub exit: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            look: Look::Lean,
            scale: 0.67,
            scaler: Scaler::Override,
            shadow: true,
            filter: None,
            aa: Aa::None,
            bloom: false,
            ui: true,
            seed: 20_061_223,
            order: Order::Shuffled,
            keep: true,
            share: 1.0,
            bench: 0.0,
            warmup: 4.0,
            freeze: None,
            gpu: false,
            count: false,
            sweep: false,
            vsync: true,
            window: None,
            out: None,
            shot: None,
            exit: false,
        }
    }
}

impl Config {
    /// `?look=lean&scale=0.67` or the same without the question mark. No value contains a character that needs escaping.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code, reason = "browser only"))]
    pub fn from_query(query: &str) -> Result<Self, String> {
        let pairs = query.trim_start_matches('?').split('&').filter(|part| !part.is_empty());
        Self::from_pairs(pairs)
    }

    /// `--look=lean --exit`, without the program name.
    #[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "native only"))]
    pub fn from_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut config = Self::default();
        for arg in args {
            let pair = arg
                .strip_prefix("--")
                .ok_or_else(|| format!("expected --name=value, got {arg}"))?;
            config.set_pair(pair)?;
        }
        Ok(config)
    }

    fn from_pairs<'a>(pairs: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut config = Self::default();
        for pair in pairs {
            config.set_pair(pair)?;
        }
        Ok(config)
    }

    /// `name=value`; a name alone switches on.
    fn set_pair(&mut self, pair: &str) -> Result<(), String> {
        let (name, value) = pair.split_once('=').unwrap_or((pair, "1"));
        self.set(name, value)
    }

    pub fn set(&mut self, name: &str, text: &str) -> Result<(), String> {
        let value = Value { name, text };
        match name {
            "look" => self.look = value.one_of(&[("stock", Look::Stock), ("lean", Look::Lean)])?,
            "scale" => self.scale = value.number(0.25..=1.0)?,
            "scaler" => self.scaler = value.one_of(&[("override", Scaler::Override), ("image", Scaler::Image)])?,
            "filter" => {
                self.filter = Some(value.one_of(&[("gauss", ShadowFilter::Gauss), ("hw", ShadowFilter::Hw)])?);
            }
            "aa" => self.aa = value.one_of(&[("none", Aa::None), ("fxaa", Aa::Fxaa)])?,
            "order" => {
                let orders = [
                    ("shuffled", Order::Shuffled),
                    ("near", Order::Near),
                    ("far", Order::Far),
                ];
                self.order = value.one_of(&orders)?;
            }
            "seed" => self.seed = text.parse().map_err(|_| value.wrong("a whole number"))?,
            "bench" => self.bench = value.number(0.0..=3600.0)?,
            "warmup" => self.warmup = value.number(0.0..=3600.0)?,
            "freeze" if text == "off" => self.freeze = None,
            "freeze" => self.freeze = Some(value.number(0.0..=3600.0)?),
            "keep" => self.keep = value.switch()?,
            "share" => self.share = value.number(0.0..=1.0)?,
            "shadow" => self.shadow = value.switch()?,
            "bloom" => self.bloom = value.switch()?,
            "ui" => self.ui = value.switch()?,
            "gpu" => self.gpu = value.switch()?,
            "count" => self.count = value.switch()?,
            "sweep" => self.sweep = value.switch()?,
            "vsync" => self.vsync = value.switch()?,
            "exit" => self.exit = value.switch()?,
            "window" => {
                let size = text
                    .split_once('x')
                    .and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)));
                self.window = Some(size.ok_or_else(|| value.wrong("WIDTHxHEIGHT"))?);
            }
            "out" => self.out = Some(text.to_owned()),
            "shot" => self.shot = Some(text.to_owned()),
            _ => return Err(format!("unknown switch {name}")),
        }
        Ok(())
    }

    /// The shadow filter in effect.
    pub fn shadow_filter(&self) -> ShadowFilter {
        self.filter.unwrap_or(match self.look {
            Look::Stock => ShadowFilter::Gauss,
            Look::Lean => ShadowFilter::Hw,
        })
    }
}

/// The text given for one switch.
struct Value<'a> {
    name: &'a str,
    text: &'a str,
}

impl Value<'_> {
    fn wrong(&self, expected: &str) -> String {
        format!("{}={}: expected {expected}", self.name, self.text)
    }

    fn switch(&self) -> Result<bool, String> {
        self.one_of(&[("1", true), ("0", false), ("on", true), ("off", false)])
    }

    fn number(&self, range: RangeInclusive<f32>) -> Result<f32, String> {
        let number = self.text.parse().ok().filter(|number| range.contains(number));
        number.ok_or_else(|| self.wrong(&format!("a number from {} to {}", range.start(), range.end())))
    }

    fn one_of<T: Copy>(&self, choices: &[(&str, T)]) -> Result<T, String> {
        choices
            .iter()
            .find(|(text, _)| *text == self.text)
            .map(|&(_, choice)| choice)
            .ok_or_else(|| {
                let texts: Vec<&str> = choices.iter().map(|(text, _)| *text).collect();
                self.wrong(&texts.join(" or "))
            })
    }
}

/// Size of the 3D image for a window and a scale, rounded to even numbers (many effects halve it).
pub fn internal_size(window: UVec2, scale: f32) -> UVec2 {
    if scale >= 1.0 {
        return window;
    }
    let even = |size: u32| ((size as f32 * scale / 2.0).round() as u32 * 2).clamp(2, size.max(2));
    UVec2::new(even(window.x), even(window.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: UVec2 = UVec2::new(1920, 1080);

    #[test]
    fn url_parameters_and_arguments_mean_the_same() {
        let query = "?look=stock&scale=0.8&scaler=image&shadow=0&aa=fxaa&bloom=1&ui=off&seed=7&bench=15&warmup=2\
                     &gpu=1&order=near&filter=hw&freeze=3.5&sweep=1";
        let args: Vec<String> = query[1..].split('&').map(|pair| format!("--{pair}")).collect();
        let from_url = Config::from_pairs(query[1..].split('&')).unwrap();
        let from_args = Config::from_args(args.iter().map(String::as_str)).unwrap();
        assert_eq!(from_url, from_args);
        assert_eq!(from_url.look, Look::Stock);
        assert_eq!(from_url.scaler, Scaler::Image);
        assert_eq!(from_url.aa, Aa::Fxaa);
        assert_eq!((from_url.scale, from_url.bench, from_url.warmup), (0.8, 15.0, 2.0));
        assert_eq!(
            (from_url.shadow, from_url.bloom, from_url.ui, from_url.gpu),
            (false, true, false, true)
        );
        assert_eq!((from_url.seed, from_url.freeze, from_url.sweep), (7, Some(3.5), true));
    }

    #[test]
    fn a_bare_name_switches_on_and_native_switches_work() {
        let config = Config::from_args(["--exit", "--vsync=0", "--window=1455x818", "--out=/tmp/a=b.json"]).unwrap();
        assert!(config.exit && !config.vsync);
        assert_eq!(config.window, Some(UVec2::new(1455, 818)));
        assert_eq!(config.out.as_deref(), Some("/tmp/a=b.json"));
    }

    #[test]
    fn wrong_input_is_refused_with_the_name_of_the_switch() {
        for wrong in [
            "look=pretty",
            "scale=2",
            "scale=nan",
            "bench=-1",
            "shadow=maybe",
            "colour=red",
            "window=9",
        ] {
            let error = Config::from_pairs([wrong]).unwrap_err();
            assert!(error.contains(wrong.split('=').next().unwrap()), "{wrong}: {error}");
        }
        assert!(Config::from_args(["look=lean"]).is_err());
    }

    #[test]
    fn scales_of_the_brief_give_its_resolutions() {
        assert_eq!(internal_size(FULL_HD, 1.0), FULL_HD);
        assert_eq!(internal_size(FULL_HD, 0.67), UVec2::new(1286, 724));
        assert_eq!(internal_size(FULL_HD, 0.8), UVec2::new(1536, 864));
        assert_eq!(internal_size(FULL_HD, 0.833), UVec2::new(1600, 900));
    }

    #[test]
    fn each_look_has_its_own_shadow_filter_unless_told_otherwise() {
        let mut config = Config::default();
        assert_eq!(config.shadow_filter(), ShadowFilter::Hw);
        config.set("look", "stock").unwrap();
        assert_eq!(config.shadow_filter(), ShadowFilter::Gauss);
        config.set("filter", "hw").unwrap();
        assert_eq!(config.shadow_filter(), ShadowFilter::Hw);
    }
}
