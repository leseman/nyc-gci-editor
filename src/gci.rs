//! Parser and writer for GTA2 `.gci` car physics files (e.g. `nyc.gci`).
//!
//! The format is a tokenized text stream (the engine reads it with
//! `CarInfoTable::LoadModelPhysics_4546D0`):
//! - `{ ... }` blocks are comments (the car name is typically the first comment).
//! - Tokens are separated by whitespace / parentheses.
//! - Per car record there are 21 fields in a fixed order:
//!   model (byte), turbo (byte), value (byte), pad (byte), then 17 `f`-prefixed
//!   float values (mass, front_drive_bias, front_mass_bias, brake_friction,
//!   turn_in, turn_ratio, rear_end_stability, handbrake_slide_value, thrust,
//!   max_speed, anti_strength, skid_threshhold, gear1_multiplier,
//!   gear2_multiplier, gear3_multiplier, gear2_speed, gear3_speed).
//!
//! Values are written back in the same layout so the engine can read them.

use std::fmt;

/// A single car physics record from a `.gci` file.
#[derive(Debug, Clone, PartialEq)]
pub struct CarPhysics {
    /// Car name taken from the leading `{Name}` comment of the record.
    pub name: String,
    /// `mModel`: car model id.
    pub model: u8,
    /// `mTurbo`: extra thrust.
    pub turbo: u8,
    /// `mValue`: scoring value.
    pub value: u32,
    /// `pad`: unknown, kept as-is (usually 0).
    pub pad: u8,
    /// `mMass`.
    pub mass: f32,
    /// `mFrontDriveBias`.
    pub front_drive_bias: f32,
    /// `mFrontMassBias`.
    pub front_mass_bias: f32,
    /// `mBrakeFriction`.
    pub brake_friction: f32,
    /// `mTurnIn`.
    pub turn_in: f32,
    /// `mTurnRatio`.
    pub turn_ratio: f32,
    /// `mRearEndStability`.
    pub rear_end_stability: f32,
    /// `mHandbrakeSlideValue`.
    pub handbrake_slide_value: f32,
    /// `mThrust`.
    pub thrust: f32,
    /// `mMaxSpeed`.
    pub max_speed: f32,
    /// `mAntiStrngth`.
    pub anti_strength: f32,
    /// `mSkedThreshold`.
    pub skid_threshhold: f32,
    /// `mGear1Multiplier`.
    pub gear1_multiplier: f32,
    /// `mGear2Multiplier`.
    pub gear2_multiplier: f32,
    /// `mGear3Multiplier`.
    pub gear3_multiplier: f32,
    /// `mGear2Speed`.
    pub gear2_speed: f32,
    /// `mGear3Speed`.
    pub gear3_speed: f32,
}

impl Default for CarPhysics {
    fn default() -> Self {
        Self {
            name: String::new(),
            model: 0,
            turbo: 0,
            value: 0,
            pad: 0,
            mass: 1.0,
            front_drive_bias: 0.0,
            front_mass_bias: 0.5,
            brake_friction: 0.0,
            turn_in: 0.0,
            turn_ratio: 0.001,
            rear_end_stability: 0.0,
            handbrake_slide_value: 0.0,
            thrust: 0.0,
            max_speed: 0.0,
            anti_strength: 0.0,
            skid_threshhold: 0.0,
            gear1_multiplier: 0.0,
            gear2_multiplier: 0.0,
            gear3_multiplier: 0.0,
            gear2_speed: 0.0,
            gear3_speed: 0.0,
        }
    }
}

/// Metadata for a numeric field, used by the UI.
#[derive(Debug, Clone, Copy)]
pub struct FieldMeta {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub min: f32,
    pub max: f32,
    /// Whether this is a float field formatted as `fX.XXX`.
    pub _is_float: bool,
}

/// Float fields in file order (the 17 `f` values).
pub const FLOAT_FIELDS: &[FieldMeta] = &[
    FieldMeta {
        key: "mass",
        label: "Mass",
        description: "Weight (light..heavy)",
        min: 1.0,
        max: 35.824,
        _is_float: true,
    },
    FieldMeta {
        key: "front_drive_bias",
        label: "Front drive bias",
        description: "Steering / drive bias (middle..front)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "front_mass_bias",
        label: "Front mass bias",
        description: "Front weight (light..heavy)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "brake_friction",
        label: "Brake friction",
        description: "Changing forwards/backwards (slow..fast)",
        min: 0.0,
        max: 4.0,
        _is_float: true,
    },
    FieldMeta {
        key: "turn_in",
        label: "Turn in",
        description: "Reaction speed (slow..fast)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "turn_ratio",
        label: "Turn ratio",
        description: "Corners (wide..sharp)",
        min: 0.001,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "rear_end_stability",
        label: "Rear end stability",
        description: "Stability (unstable..stable)",
        min: 0.0,
        max: 4.0,
        _is_float: true,
    },
    FieldMeta {
        key: "handbrake_slide_value",
        label: "Handbrake slide value",
        description: "Handbrake (weak..powerful)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "thrust",
        label: "Thrust",
        description: "Force (weak..powerful)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "max_speed",
        label: "Max speed",
        description: "Top speed (slow..fast)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "anti_strength",
        label: "Anti strength",
        description: "Vulnerability (invulnerable..vulnerable)",
        min: 0.0,
        max: 10.0,
        _is_float: true,
    },
    FieldMeta {
        key: "skid_threshhold",
        label: "Skid threshhold",
        description: "Skid marks (often..few)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "gear1_multiplier",
        label: "Gear 1 multiplier",
        description: "Top speed backwards (slow..fast)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "gear2_multiplier",
        label: "Gear 2 multiplier",
        description: "Extra speed 2nd gear (slow..fast)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "gear3_multiplier",
        label: "Gear 3 multiplier",
        description: "Speed 3rd gear (slow..fast)",
        min: 0.0,
        max: 1.0,
        _is_float: true,
    },
    FieldMeta {
        key: "gear2_speed",
        label: "Gear 2 speed",
        description: "Speed threshold 2nd gear (slow..fast)",
        min: 0.0,
        max: 0.6,
        _is_float: true,
    },
    FieldMeta {
        key: "gear3_speed",
        label: "Gear 3 speed",
        description: "Speed threshold 3rd gear (slow..fast)",
        min: 0.0,
        max: 0.6,
        _is_float: true,
    },
];

impl CarPhysics {
    /// Get a float field by key.
    pub fn get_float(&self, key: &str) -> Option<f32> {
        Some(match key {
            "mass" => self.mass,
            "front_drive_bias" => self.front_drive_bias,
            "front_mass_bias" => self.front_mass_bias,
            "brake_friction" => self.brake_friction,
            "turn_in" => self.turn_in,
            "turn_ratio" => self.turn_ratio,
            "rear_end_stability" => self.rear_end_stability,
            "handbrake_slide_value" => self.handbrake_slide_value,
            "thrust" => self.thrust,
            "max_speed" => self.max_speed,
            "anti_strength" => self.anti_strength,
            "skid_threshhold" => self.skid_threshhold,
            "gear1_multiplier" => self.gear1_multiplier,
            "gear2_multiplier" => self.gear2_multiplier,
            "gear3_multiplier" => self.gear3_multiplier,
            "gear2_speed" => self.gear2_speed,
            "gear3_speed" => self.gear3_speed,
            _ => return None,
        })
    }

    /// Set a float field by key.
    pub fn set_float(&mut self, key: &str, value: f32) -> bool {
        let slot = match key {
            "mass" => &mut self.mass,
            "front_drive_bias" => &mut self.front_drive_bias,
            "front_mass_bias" => &mut self.front_mass_bias,
            "brake_friction" => &mut self.brake_friction,
            "turn_in" => &mut self.turn_in,
            "turn_ratio" => &mut self.turn_ratio,
            "rear_end_stability" => &mut self.rear_end_stability,
            "handbrake_slide_value" => &mut self.handbrake_slide_value,
            "thrust" => &mut self.thrust,
            "max_speed" => &mut self.max_speed,
            "anti_strength" => &mut self.anti_strength,
            "skid_threshhold" => &mut self.skid_threshhold,
            "gear1_multiplier" => &mut self.gear1_multiplier,
            "gear2_multiplier" => &mut self.gear2_multiplier,
            "gear3_multiplier" => &mut self.gear3_multiplier,
            "gear2_speed" => &mut self.gear2_speed,
            "gear3_speed" => &mut self.gear3_speed,
            _ => return false,
        };
        *slot = value;
        true
    }
}

/// A parsed `.gci` file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GciFile {
    pub cars: Vec<CarPhysics>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ParseError {}

impl GciFile {
    /// Parse a `.gci` file from bytes.
    pub fn parse(data: &[u8]) -> Result<Self, ParseError> {
        let text = String::from_utf8_lossy(data);
        let tokens = tokenize(&text)?;
        parse_tokens(&tokens)
    }

    /// Serialize back to the canonical `.gci` text format.
    pub fn to_string_pretty(&self) -> String {
        let mut out = String::new();
        for car in &self.cars {
            out.push_str(&format_car(car));
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    }
}

#[derive(Debug, Clone)]
struct Token {
    text: String,
    /// If this token was immediately preceded by a `{...}` comment, store it.
    comment: Option<String>,
}

fn tokenize(text: &str) -> Result<Vec<Token>, ParseError> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut current = String::new();
    let mut in_comment = false;
    let mut comment_buf = String::new();
    let mut pending_comment: Option<String> = None;

    let flush = |current: &mut String, tokens: &mut Vec<Token>, pending: &mut Option<String>| {
        if !current.is_empty() {
            tokens.push(Token {
                text: std::mem::take(current),
                comment: pending.take(),
            });
        }
    };

    for ch in text.chars() {
        if in_comment {
            if ch == '}' {
                in_comment = false;
                // Keep the last seen comment as pending (car name is usually the first).
                // But we may see multiple comments; prefer a non-empty one.
                let c = comment_buf.trim().to_string();
                if !c.is_empty() {
                    pending_comment = Some(c);
                }
                comment_buf.clear();
            } else {
                comment_buf.push(ch);
            }
            continue;
        }
        match ch {
            '{' => {
                flush(&mut current, &mut tokens, &mut pending_comment);
                in_comment = true;
                comment_buf.clear();
            }
            '(' | ')' | ' ' | '\t' | '\n' | '\r' => {
                flush(&mut current, &mut tokens, &mut pending_comment);
            }
            _ => current.push(ch),
        }
    }
    flush(&mut current, &mut tokens, &mut pending_comment);
    if in_comment {
        return Err(ParseError {
            message: "unexpected end of file inside comment".into(),
        });
    }
    Ok(tokens)
}

fn parse_tokens(tokens: &[Token]) -> Result<GciFile, ParseError> {
    let mut cars = Vec::new();
    let mut i = 0usize;
    const N: usize = 21;
    while i < tokens.len() {
        if i + N > tokens.len() {
            return Err(ParseError {
                message: format!(
                    "truncated record: expected {N} tokens for a car, got {} remaining",
                    tokens.len() - i
                ),
            });
        }
        let t = |k: usize| tokens[i + k].text.as_str();
        let name = tokens[i]
            .comment
            .clone()
            .or_else(|| {
                // Sometimes the name comment is attached to a nearby token; best effort.
                (0..N).find_map(|k| tokens[i + k].comment.clone())
            })
            .unwrap_or_else(|| format!("Car {}", cars.len()));

        let model = parse_u8(t(0), "model")?;
        let turbo = parse_u8(t(1), "turbo")?;
        let value = parse_u32(t(2), "value")?;
        let pad = parse_u8(t(3), "pad")?;

        let mut floats = [0.0f32; 17];
        let float_names = [
            "mass",
            "front_drive_bias",
            "front_mass_bias",
            "brake_friction",
            "turn_in",
            "turn_ratio",
            "rear_end_stability",
            "handbrake_slide_value",
            "thrust",
            "max_speed",
            "anti_strength",
            "skid_threshhold",
            "gear1_multiplier",
            "gear2_multiplier",
            "gear3_multiplier",
            "gear2_speed",
            "gear3_speed",
        ];
        for (idx, fname) in float_names.iter().enumerate() {
            floats[idx] = parse_f32(t(4 + idx), fname)?;
        }

        cars.push(CarPhysics {
            name,
            model,
            turbo,
            value,
            pad,
            mass: floats[0],
            front_drive_bias: floats[1],
            front_mass_bias: floats[2],
            brake_friction: floats[3],
            turn_in: floats[4],
            turn_ratio: floats[5],
            rear_end_stability: floats[6],
            handbrake_slide_value: floats[7],
            thrust: floats[8],
            max_speed: floats[9],
            anti_strength: floats[10],
            skid_threshhold: floats[11],
            gear1_multiplier: floats[12],
            gear2_multiplier: floats[13],
            gear3_multiplier: floats[14],
            gear2_speed: floats[15],
            gear3_speed: floats[16],
        });
        i += N;
    }
    Ok(GciFile { cars })
}

fn parse_u8(tok: &str, field: &str) -> Result<u8, ParseError> {
    tok.parse::<u8>().map_err(|_| ParseError {
        message: format!("invalid {field}: '{tok}'"),
    })
}

fn parse_u32(tok: &str, field: &str) -> Result<u32, ParseError> {
    tok.parse::<u32>().map_err(|_| ParseError {
        message: format!("invalid {field}: '{tok}'"),
    })
}

fn parse_f32(tok: &str, field: &str) -> Result<f32, ParseError> {
    // Accept `f1.234`, `-f1.234`, `1.234`, `-1.234`
    let s = tok.trim();
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1.0f32, r)
    } else {
        (1.0f32, s)
    };
    let rest = rest.strip_prefix('f').unwrap_or(rest);
    let rest = rest.strip_prefix('F').unwrap_or(rest);
    let v: f32 = rest.parse().map_err(|_| ParseError {
        message: format!("invalid {field}: '{tok}'"),
    })?;
    Ok(sign * v)
}

fn fmt_f(v: f32) -> String {
    // Match the common GTA2 style: f + value with 3 decimals, preserving sign.
    // Trim is not applied - keep 3 decimals like original files.
    if v < 0.0 {
        format!("-f{:.3}", v.abs())
    } else {
        format!("f{:.3}", v)
    }
}

fn format_car(car: &CarPhysics) -> String {
    // Match the layout from the sample: name comment, then each field on its own line
    // with an inline comment.
    let mut s = String::new();
    s.push_str(&format!("{{{}}}\n", car.name));
    s.push_str(&format!("{} {{model}}\n", car.model));
    s.push_str(&format!("{} {{turbo}}\n", car.turbo));
    s.push_str(&format!("{} {{value}}\n", car.value));
    s.push_str(&format!("{} {{pad}}\n", car.pad));
    s.push_str(&format!("{} {{mass}}\n", fmt_f(car.mass)));
    s.push_str(&format!(
        "{} {{front drive bias}}\n",
        fmt_f(car.front_drive_bias)
    ));
    s.push_str(&format!(
        "{} {{front mass bias}}\n",
        fmt_f(car.front_mass_bias)
    ));
    s.push_str(&format!(
        "{} {{brake friction}}\n",
        fmt_f(car.brake_friction)
    ));
    s.push_str(&format!("{} {{turn in}}\n", fmt_f(car.turn_in)));
    s.push_str(&format!("{} {{turn ratio}}\n", fmt_f(car.turn_ratio)));
    s.push_str(&format!(
        "{} {{rear end stability}}\n",
        fmt_f(car.rear_end_stability)
    ));
    s.push_str(&format!(
        "{} {{handbrake slide value}}\n",
        fmt_f(car.handbrake_slide_value)
    ));
    s.push_str(&format!("{} {{thrust}}\n", fmt_f(car.thrust)));
    s.push_str(&format!("{} {{max_speed}}\n", fmt_f(car.max_speed)));
    s.push_str(&format!("{} {{anti strength}}\n", fmt_f(car.anti_strength)));
    s.push_str(&format!(
        "{} {{skid threshhold}}\n",
        fmt_f(car.skid_threshhold)
    ));
    s.push_str(&format!(
        "{} {{gear1 multiplier}}\n",
        fmt_f(car.gear1_multiplier)
    ));
    s.push_str(&format!(
        "{} {{gear2 multiplier}}\n",
        fmt_f(car.gear2_multiplier)
    ));
    s.push_str(&format!(
        "{} {{gear3 multiplier}}\n",
        fmt_f(car.gear3_multiplier)
    ));
    s.push_str(&format!("{} {{gear2 speed}}\n", fmt_f(car.gear2_speed)));
    s.push_str(&format!("{} {{gear3 speed}} \n", fmt_f(car.gear3_speed)));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{Romero}
0 {model}
0 {turbo}
50 {value}
0 {pad}
f16.500 {mass}
f1.000 {front drive bias}
f0.500 {front mass bias}
f1.750 {brake friction}
f0.145 {turn in}
f0.450 {turn ratio}
f1.250 {rear end stability}
f0.180 {handbrake slide value}
f0.152 {thrust}
f0.245 {max_speed}
f1.000 {anti strength}
f0.065 {skid threshhold}
f0.550 {gear1 multiplier}
f0.680 {gear2 multiplier}
f1.000 {gear3 multiplier}
f0.107 {gear2 speed}
f0.165 {gear3 speed} 
"#;

    #[test]
    fn parse_single_car() {
        let gci = GciFile::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(gci.cars.len(), 1);
        let c = &gci.cars[0];
        assert_eq!(c.name, "Romero");
        assert_eq!(c.model, 0);
        assert_eq!(c.turbo, 0);
        assert_eq!(c.value, 50);
        assert_eq!(c.pad, 0);
        assert!((c.mass - 16.5).abs() < 0.0001);
        assert!((c.front_drive_bias - 1.0).abs() < 0.0001);
        assert!((c.turn_ratio - 0.45).abs() < 0.0001);
        assert!((c.gear3_speed - 0.165).abs() < 0.0001);
    }

    #[test]
    fn round_trip_preserves_values() {
        let gci = GciFile::parse(SAMPLE.as_bytes()).unwrap();
        let out = gci.to_string_pretty();
        let gci2 = GciFile::parse(out.as_bytes()).unwrap();
        assert_eq!(gci, gci2);
    }

    #[test]
    fn parse_two_cars() {
        let two = format!("{}\n{}", SAMPLE, SAMPLE.replace("Romero", "Bug"));
        let gci = GciFile::parse(two.as_bytes()).unwrap();
        assert_eq!(gci.cars.len(), 2);
        assert_eq!(gci.cars[0].name, "Romero");
        assert_eq!(gci.cars[1].name, "Bug");
    }
}
