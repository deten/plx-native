//! The television's own picture settings, as everything outside the port sees it: ONE key of the
//! settings service's `picture` category ([`KEY`]), read and written for the player's per-title
//! brightness nudge. The bus call itself is the port's (`webos::picture`); this is the vocabulary it
//! answers in, the payloads, the parse, and the one door callers go through.
//!
//! **One key, the active picture mode.** A write names [`KEY`] alone, never another picture key, and
//! a payload names no picture mode of its own except the one a restore was read under ([`Dimension`]):
//! the television keeps a picture key per input, picture mode and dynamic range, and a value the app
//! set while an HDR title played belongs to the HDR mode it was set in, whatever the panel shows by
//! the time the title is left. A reply whose dimension is not the one asked for is never written over.
//!
//! **Blocking.** One platform round trip per call, so [`read`] and [`write`] must run on a worker,
//! never on the frame thread; they assert that themselves (`plx_base::task::assert_may_block`).
//!
//! **Without a picture service** (a host test, or a platform that states none) [`offered`] is false
//! and every call answers [`Failure::NoService`] without touching anything. The desktop simulator
//! states [`fake::FakeTv`], an in-memory television, so the feature can be driven end to end there.

use serde::{Deserialize, Serialize};

/// **The picture key the nudge moves.** `brightness` (a string 0..100) by default; `backlight` (an
/// integer 0..100) is the other candidate, kept as a one-line switch until both have been tried on a
/// dark scene on the set.
pub const KEY: Key = Key::Brightness;

/// **Points of [`KEY`] per slider step**: the slider's -5..+5 moves the key by -10..+10, clamped to
/// the key's own 0..100.
pub const STEP: u8 = 2;

/// The highest value either key takes.
pub const TOP: u8 = 100;

/// A picture key the nudge may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Brightness,
    Backlight,
}

impl Key {
    /// The settings service's own spelling.
    pub fn name(self) -> &'static str {
        match self {
            Key::Brightness => "brightness",
            Key::Backlight => "backlight",
        }
    }

    /// The value as the service takes it: `brightness` is a string, `backlight` an integer.
    fn encode(self, value: u8) -> serde_json::Value {
        match self {
            Key::Brightness => serde_json::Value::String(value.to_string()),
            Key::Backlight => serde_json::Value::from(value),
        }
    }
}

/// **Which stored copy of a picture key a value belongs to**: the input, picture mode and dynamic
/// range the settings service reported with it. An empty field is one the reply did not name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dimension {
    pub input: String,
    pub picture_mode: String,
    pub dynamic_range: String,
}

impl Dimension {
    /// Every field is known, so a payload can name this dimension exactly.
    pub fn complete(&self) -> bool {
        !self.input.is_empty() && !self.picture_mode.is_empty() && !self.dynamic_range.is_empty()
    }

    /// The two name the same stored copy as far as both say: a field either side left empty is not
    /// held against it, and two dimensions that name nothing in common are not called the same.
    pub fn agrees(&self, other: &Dimension) -> bool {
        let pairs = [
            (&self.input, &other.input),
            (&self.picture_mode, &other.picture_mode),
            (&self.dynamic_range, &other.dynamic_range),
        ];
        let compared = pairs.iter().filter(|(a, b)| !a.is_empty() && !b.is_empty());
        let mut any = false;
        for (a, b) in compared {
            if a != b {
                return false;
            }
            any = true;
        }
        any
    }

    fn param(&self) -> Option<serde_json::Value> {
        self.complete().then(|| {
            serde_json::json!({
                "input": self.input,
                "pictureMode": self.picture_mode,
                "dynamicRange": self.dynamic_range,
            })
        })
    }
}

/// One read of the key: its value and the copy it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub value: u8,
    pub dimension: Dimension,
}

/// The settings service method a call names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Set,
}

impl Method {
    pub fn uri(self) -> &'static str {
        match self {
            Method::Get => "luna://com.webos.settingsservice/getSystemSettings",
            Method::Set => "luna://com.webos.settingsservice/setSystemSettings",
        }
    }
}

/// What one bus round trip came to, as the port reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The service answered; its own JSON, graded by [`parse_get`] or [`grade_set`].
    Reply(String),
    /// The bus never carried the call (`timeout` is a call that was sent and never answered).
    Bus { stage: &'static str, code: Option<i32>, detail: String },
}

/// Why a read or a write did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The service answered and said no, with its own `errorText`.
    Refused { error_text: String },
    /// The bus failed: the stage, the hub's code and words.
    Bus { stage: &'static str, code: Option<i32>, detail: String },
    /// The service answered something this module cannot read as the key's value.
    Unreadable,
    /// The reply is about another copy of the key than the one asked for.
    OtherDimension,
    /// No picture service on this platform.
    NoService,
}

impl Failure {
    /// A refusal the television stated (as opposed to a bus that failed to carry the call): what
    /// turns the feature off for the run.
    pub fn refused(&self) -> bool {
        matches!(self, Failure::Refused { .. })
    }
}

/// The `getSystemSettings` payload for `key` alone, of the copy `dimension` names when one is given.
/// The copy a value belongs to comes back in the reply's own `dimension` object. PURE.
pub fn get_payload(key: Key, dimension: Option<&Dimension>) -> String {
    let mut body = serde_json::json!({ "category": "picture", "keys": [key.name()] });
    if let Some(d) = dimension.and_then(Dimension::param) {
        body["dimension"] = d;
    }
    body.to_string()
}

/// The `setSystemSettings` payload that writes `value` to `key` and nothing else, in the copy
/// `dimension` names when one is given. PURE.
pub fn set_payload(key: Key, value: u8, dimension: Option<&Dimension>) -> String {
    let mut settings = serde_json::Map::new();
    settings.insert(key.name().to_owned(), key.encode(value.min(TOP)));
    let mut body = serde_json::json!({ "category": "picture", "settings": settings });
    if let Some(d) = dimension.and_then(Dimension::param) {
        body["dimension"] = d;
    }
    body.to_string()
}

fn refusal(v: &serde_json::Value) -> Failure {
    let error_text = v
        .get("errorText")
        .and_then(serde_json::Value::as_str)
        .map_or_else(|| "no errorText in the reply".to_owned(), str::to_owned);
    Failure::Refused { error_text }
}

/// A `getSystemSettings` reply reduced to the key's value and the copy it names. PURE.
///
/// **The key's presence is the success, not `returnValue`.** The service answers `returnValue:
/// false` with an `errorKey` list when one of the asked keys does not apply to the set (`oledLight`
/// on an LCD) and still returns the keys that do, so a readable value is taken whatever
/// `returnValue` says; a reply without one is a refusal when `returnValue` is false, else unreadable.
pub fn parse_get(raw: &str, key: Key) -> Result<Reading, Failure> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|_| Failure::Unreadable)?;
    let settings = &v["settings"];
    let value = match &settings[key.name()] {
        serde_json::Value::String(s) => s.trim().parse::<u8>().ok(),
        serde_json::Value::Number(n) => n.as_u64().and_then(|n| u8::try_from(n).ok()),
        _ => None,
    }
    .filter(|v| *v <= TOP);
    let Some(value) = value else {
        return Err(match v.get("returnValue").and_then(serde_json::Value::as_bool) {
            Some(true) => Failure::Unreadable,
            _ => refusal(&v),
        });
    };
    let text = |at: &serde_json::Value| at.as_str().unwrap_or_default().to_owned();
    let d = &v["dimension"];
    let mut dimension = Dimension {
        input: text(&d["input"]),
        picture_mode: text(&d["pictureMode"]),
        dynamic_range: text(&d["dynamicRange"]),
    };
    if dimension.picture_mode.is_empty() {
        dimension.picture_mode = text(&settings["pictureMode"]);
    }
    Ok(Reading { value, dimension })
}

/// A `setSystemSettings` reply: `returnValue: true` is acceptance, anything else a refusal. PURE.
pub fn grade_set(raw: &str) -> Result<(), Failure> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|_| Failure::Unreadable)?;
    match v.get("returnValue").and_then(serde_json::Value::as_bool) {
        Some(true) => Ok(()),
        _ => Err(refusal(&v)),
    }
}

/// Does this platform have a picture service the app may ask at all? Not a call: what the platform
/// stated.
pub fn offered() -> bool {
    super::services().system.picture.is_some()
}

fn call(method: Method, payload: &str) -> Result<String, Failure> {
    let _block = plx_base::task::assert_may_block(const { &plx_base::task::BlockingLabel::new("LS2 picture setting") });
    let Some(hook) = super::services().system.picture else { return Err(Failure::NoService) };
    match hook(method, payload) {
        Answer::Reply(raw) => Ok(raw),
        Answer::Bus { stage, code, detail } => Err(Failure::Bus { stage, code, detail }),
    }
}

/// Read `key` (of the copy `dimension` names, else the active one). Blocks. A reply about another
/// copy than the one asked for is [`Failure::OtherDimension`].
pub fn read(key: Key, dimension: Option<&Dimension>) -> Result<Reading, Failure> {
    let reading = parse_get(&call(Method::Get, &get_payload(key, dimension))?, key)?;
    match dimension {
        Some(asked) if asked.complete() && reading.dimension.complete() && !asked.agrees(&reading.dimension) => {
            Err(Failure::OtherDimension)
        }
        _ => Ok(reading),
    }
}

/// Write `value` to `key` (in the copy `dimension` names, else the active one), and nothing else.
/// Blocks.
pub fn write(key: Key, value: u8, dimension: Option<&Dimension>) -> Result<(), Failure> {
    grade_set(&call(Method::Set, &set_payload(key, value, dimension))?)
}

/// **An in-memory television's settings service**, for the desktop simulator's picture hook and for
/// tests: it answers `getSystemSettings` and `setSystemSettings` for the `picture` category the way
/// the set is expected to (a string `brightness`, an integer `backlight`, a `dimension` in every
/// reply), keeps one copy of each key per dimension, and can be told to refuse writes.
pub mod fake {
    use super::{Dimension, Method};
    use std::collections::BTreeMap;

    pub struct FakeTv {
        /// The copy a payload without a dimension reads and writes.
        pub active: Dimension,
        values: BTreeMap<(String, String, String, String), u8>,
        /// Every write is refused with this `errorText`.
        pub refuse_writes: Option<String>,
        /// Every call, in order (method and payload).
        pub calls: Vec<(Method, String)>,
    }

    impl Default for FakeTv {
        fn default() -> Self {
            FakeTv::new()
        }
    }

    impl FakeTv {
        /// An SDR picture in a `normal` mode on the default input, brightness 50 and backlight 80.
        pub fn new() -> Self {
            FakeTv {
                active: Dimension {
                    input: "default".into(),
                    picture_mode: "normal".into(),
                    dynamic_range: "sdr".into(),
                },
                values: BTreeMap::new(),
                refuse_writes: None,
                calls: Vec::new(),
            }
        }

        fn slot(d: &Dimension, key: &str) -> (String, String, String, String) {
            (d.input.clone(), d.picture_mode.clone(), d.dynamic_range.clone(), key.to_owned())
        }

        /// The value `key` holds in `d` (the default for a copy never written).
        pub fn value_in(&self, d: &Dimension, key: &str) -> u8 {
            self.values.get(&Self::slot(d, key)).copied().unwrap_or(if key == "backlight" { 80 } else { 50 })
        }

        /// The value `key` holds in the active copy.
        pub fn value(&self, key: &str) -> u8 {
            self.value_in(&self.active.clone(), key)
        }

        /// Change a value as the owner would in the television's own menu.
        pub fn set_by_hand(&mut self, key: &str, value: u8) {
            let slot = Self::slot(&self.active, key);
            self.values.insert(slot, value);
        }

        fn dimension_of(&self, body: &serde_json::Value) -> Dimension {
            let d = &body["dimension"];
            match (d["input"].as_str(), d["pictureMode"].as_str(), d["dynamicRange"].as_str()) {
                (Some(i), Some(p), Some(r)) => Dimension { input: i.into(), picture_mode: p.into(), dynamic_range: r.into() },
                _ => self.active.clone(),
            }
        }

        /// The service's reply to one call.
        pub fn answer(&mut self, method: Method, payload: &str) -> String {
            self.calls.push((method, payload.to_owned()));
            let Ok(body) = serde_json::from_str::<serde_json::Value>(payload) else {
                return r#"{"returnValue":false,"errorText":"invalid payload"}"#.to_owned();
            };
            if body["category"] != "picture" {
                return r#"{"returnValue":false,"errorText":"unsupported category"}"#.to_owned();
            }
            let d = self.dimension_of(&body);
            let dimension = serde_json::json!({ "input": d.input, "pictureMode": d.picture_mode, "dynamicRange": d.dynamic_range });
            match method {
                Method::Get => {
                    let mut settings = serde_json::Map::new();
                    for key in body["keys"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str) {
                        let value = match key {
                            "brightness" => serde_json::Value::String(self.value_in(&d, key).to_string()),
                            "backlight" => serde_json::Value::from(self.value_in(&d, key)),
                            "pictureMode" => serde_json::Value::String(d.picture_mode.clone()),
                            _ => continue,
                        };
                        settings.insert(key.to_owned(), value);
                    }
                    serde_json::json!({ "category": "picture", "method": "getSystemSettings", "settings": settings,
                        "dimension": dimension, "returnValue": true })
                    .to_string()
                }
                Method::Set => {
                    if let Some(text) = &self.refuse_writes {
                        return serde_json::json!({ "returnValue": false, "errorCode": -1, "errorText": text }).to_string();
                    }
                    let Some(settings) = body["settings"].as_object() else {
                        return r#"{"returnValue":false,"errorText":"no settings"}"#.to_owned();
                    };
                    for (key, value) in settings {
                        let parsed = match value {
                            serde_json::Value::String(s) => s.parse::<u8>().ok(),
                            serde_json::Value::Number(n) => n.as_u64().and_then(|n| u8::try_from(n).ok()),
                            _ => None,
                        };
                        match parsed {
                            Some(v) if v <= super::TOP => {
                                self.values.insert(Self::slot(&d, key), v);
                            }
                            _ => return r#"{"returnValue":false,"errorText":"invalid value"}"#.to_owned(),
                        }
                    }
                    serde_json::json!({ "method": "setSystemSettings", "returnValue": true }).to_string()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sdr() -> Dimension {
        Dimension { input: "default".into(), picture_mode: "normal".into(), dynamic_range: "sdr".into() }
    }

    #[test]
    fn a_write_names_the_one_key_and_nothing_else() {
        let v: serde_json::Value = serde_json::from_str(&set_payload(Key::Brightness, 52, None)).unwrap();
        assert_eq!(v, serde_json::json!({"category":"picture","settings":{"brightness":"52"}}));
        let v: serde_json::Value = serde_json::from_str(&set_payload(Key::Backlight, 140, None)).unwrap();
        assert_eq!(v, serde_json::json!({"category":"picture","settings":{"backlight":100}}), "an integer, clamped to 100");
    }

    #[test]
    fn a_restore_names_the_copy_it_read_only_when_the_copy_is_complete() {
        let v: serde_json::Value = serde_json::from_str(&set_payload(Key::Brightness, 50, Some(&sdr()))).unwrap();
        assert_eq!(v["dimension"], serde_json::json!({"input":"default","pictureMode":"normal","dynamicRange":"sdr"}));
        let partial = Dimension { picture_mode: "normal".into(), ..Dimension::default() };
        let v: serde_json::Value = serde_json::from_str(&set_payload(Key::Brightness, 50, Some(&partial))).unwrap();
        assert!(v.get("dimension").is_none(), "a copy the reply did not fully name is not guessed at: {v}");
        let v: serde_json::Value = serde_json::from_str(&get_payload(Key::Brightness, None)).unwrap();
        assert_eq!(v, serde_json::json!({"category":"picture","keys":["brightness"]}));
    }

    #[test]
    fn a_reading_carries_the_value_and_its_copy() {
        let raw = r#"{"category":"picture","settings":{"brightness":"53"},
            "dimension":{"input":"hdmi2","pictureMode":"expert1","dynamicRange":"hdr"},"returnValue":true}"#;
        let r = parse_get(raw, Key::Brightness).unwrap();
        assert_eq!(r.value, 53);
        assert_eq!(r.dimension, Dimension { input: "hdmi2".into(), picture_mode: "expert1".into(), dynamic_range: "hdr".into() });
        let bare = r#"{"settings":{"backlight":70,"pictureMode":"cinema"},"returnValue":true}"#;
        let r = parse_get(bare, Key::Backlight).unwrap();
        assert_eq!((r.value, r.dimension.picture_mode.as_str(), r.dimension.complete()), (70, "cinema", false));
        // A key that does not apply to the set turns returnValue false and lists itself in errorKey,
        // while the keys that do apply still come back: their presence is the answer.
        let partial = r#"{"category":"picture","settings":{"brightness":"50"},"errorKey":["oledLight"],
            "dimension":{"input":"hdmi1_pc","pictureMode":"normal","dynamicRange":"sdr"},"returnValue":false}"#;
        let r = parse_get(partial, Key::Brightness).unwrap();
        assert_eq!((r.value, r.dimension.input.as_str(), r.dimension.dynamic_range.as_str()), (50, "hdmi1_pc", "sdr"));
    }

    #[test]
    fn a_reply_that_is_no_value_is_never_read_as_one() {
        for raw in [
            r#"{"returnValue":false,"errorText":"denied"}"#,
            r#"{"settings":{"backlight":50},"returnValue":true}"#,
            r#"{"settings":{},"errorKey":["brightness"],"returnValue":false}"#,
            r#"{"settings":{"brightness":"101"},"returnValue":true}"#,
            r#"{"settings":{"brightness":"x"},"returnValue":true}"#,
            r#"{"settings":{},"returnValue":true}"#,
            "not json",
        ] {
            assert!(parse_get(raw, Key::Brightness).is_err(), "{raw}");
        }
        assert_eq!(
            parse_get(r#"{"returnValue":false,"errorText":"Permission denied"}"#, Key::Brightness),
            Err(Failure::Refused { error_text: "Permission denied".into() })
        );
        assert_eq!(grade_set(r#"{"returnValue":true}"#), Ok(()));
        assert!(grade_set(r#"{"returnValue":false,"errorText":"no"}"#).unwrap_err().refused());
        assert!(!grade_set("garbage").unwrap_err().refused(), "garbage is unreadable, not a refusal the set stated");
    }

    #[test]
    fn dimensions_agree_only_on_what_both_name() {
        let hdr = Dimension { dynamic_range: "hdr".into(), ..sdr() };
        assert!(sdr().agrees(&sdr()));
        assert!(!sdr().agrees(&hdr));
        let mode_only = Dimension { picture_mode: "normal".into(), ..Dimension::default() };
        assert!(sdr().agrees(&mode_only));
        assert!(!Dimension::default().agrees(&sdr()), "naming nothing in common is not agreement");
    }

    #[test]
    fn the_fake_keeps_a_copy_per_dimension_and_refuses_when_told() {
        let mut tv = fake::FakeTv::new();
        let hdr = Dimension { dynamic_range: "hdr".into(), ..sdr() };
        assert_eq!(parse_get(&tv.answer(Method::Get, &get_payload(Key::Brightness, None)), Key::Brightness).unwrap(),
            Reading { value: 50, dimension: sdr() });
        tv.active = hdr.clone();
        assert!(grade_set(&tv.answer(Method::Set, &set_payload(Key::Brightness, 60, None))).is_ok());
        assert_eq!((tv.value_in(&hdr, "brightness"), tv.value_in(&sdr(), "brightness")), (60, 50));
        tv.active = sdr();
        assert!(grade_set(&tv.answer(Method::Set, &set_payload(Key::Brightness, 44, Some(&hdr)))).is_ok());
        assert_eq!((tv.value_in(&hdr, "brightness"), tv.value("brightness")), (44, 50), "a named copy is the one written");
        tv.refuse_writes = Some("Permission denied".into());
        assert!(grade_set(&tv.answer(Method::Set, &set_payload(Key::Brightness, 70, None))).unwrap_err().refused());
        assert_eq!(tv.value("brightness"), 50);
    }

    #[test]
    fn without_a_picture_service_nothing_is_touched() {
        assert!(!offered());
        assert_eq!(read(KEY, None), Err(Failure::NoService));
        assert_eq!(write(KEY, 50, None), Err(Failure::NoService));
    }
}
