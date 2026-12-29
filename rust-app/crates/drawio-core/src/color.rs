/// Lightweight RGBA color independent of any GUI crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    pub fn with_alpha_mul(self, factor: f32) -> Self {
        let a = (self.a as f32 * factor.clamp(0.0, 1.0)).round() as u8;
        Self { a, ..self }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_svg_color(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Relative luminance for simple contrast checks (0.0 dark .. 1.0 light).
    pub fn luminance(self) -> f32 {
        (0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32) / 255.0
    }

    /// Parses CSS hex or common named colors used by draw.io.
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") {
            return None;
        }
        if let Some(hex) = s.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
                    Some(Self::rgb(r * 17, g * 17, b * 17))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self::rgb(r, g, b))
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self::rgba(r, g, b, a))
                }
                _ => None,
            };
        }

        // rgb(r,g,b) / rgba(r,g,b,a)
        let lower = s.to_ascii_lowercase();
        if let Some(inner) = lower
            .strip_prefix("rgb(")
            .and_then(|t| t.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                return Some(Self::rgb(r, g, b));
            }
        }
        if let Some(inner) = lower
            .strip_prefix("rgba(")
            .and_then(|t| t.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                let a_f = parts[3].parse::<f32>().ok()?;
                let a = (a_f.clamp(0.0, 1.0) * 255.0).round() as u8;
                return Some(Self::rgba(r, g, b, a));
            }
        }

        match lower.as_str() {
            "white" => Some(Self::rgb(255, 255, 255)),
            "black" => Some(Self::rgb(0, 0, 0)),
            "red" => Some(Self::rgb(255, 0, 0)),
            "green" => Some(Self::rgb(0, 128, 0)),
            "lime" => Some(Self::rgb(0, 255, 0)),
            "blue" => Some(Self::rgb(0, 0, 255)),
            "yellow" => Some(Self::rgb(255, 255, 0)),
            "cyan" | "aqua" => Some(Self::rgb(0, 255, 255)),
            "magenta" | "fuchsia" => Some(Self::rgb(255, 0, 255)),
            "orange" => Some(Self::rgb(255, 165, 0)),
            "purple" => Some(Self::rgb(128, 0, 128)),
            "pink" => Some(Self::rgb(255, 192, 203)),
            "brown" => Some(Self::rgb(165, 42, 42)),
            "gray" | "grey" => Some(Self::rgb(128, 128, 128)),
            "lightgray" | "lightgrey" => Some(Self::rgb(211, 211, 211)),
            "darkgray" | "darkgrey" => Some(Self::rgb(169, 169, 169)),
            "silver" => Some(Self::rgb(192, 192, 192)),
            "navy" => Some(Self::rgb(0, 0, 128)),
            "teal" => Some(Self::rgb(0, 128, 128)),
            "olive" => Some(Self::rgb(128, 128, 0)),
            "maroon" => Some(Self::rgb(128, 0, 0)),
            "whitesmoke" => Some(Self::rgb(245, 245, 245)),
            _ => None,
        }
    }
}

/// Active theme mode for resolving `"default"` diagram colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

impl ColorScheme {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn default_fill(self) -> Rgba {
        match self {
            Self::Light => Rgba::rgb(255, 255, 255),
            Self::Dark => Rgba::rgb(30, 32, 34),
        }
    }

    pub fn default_stroke(self) -> Rgba {
        match self {
            Self::Light => Rgba::rgb(0, 0, 0),
            Self::Dark => Rgba::rgb(220, 220, 220),
        }
    }

    pub fn default_font(self) -> Rgba {
        match self {
            Self::Light => Rgba::rgb(0, 0, 0),
            Self::Dark => Rgba::rgb(230, 230, 230),
        }
    }

    pub fn default_paper_bg(self) -> Rgba {
        match self {
            Self::Light => Rgba::rgb(255, 255, 255),
            Self::Dark => Rgba::rgb(24, 24, 26),
        }
    }

    pub fn resolve_fill(self, value: Option<&str>) -> Option<Rgba> {
        match value.map(str::trim) {
            None | Some("default") | Some("") => Some(self.default_fill()),
            Some("none") | Some("transparent") => None,
            Some(s) => Rgba::parse(s),
        }
    }

    pub fn resolve_stroke(self, value: Option<&str>) -> Option<Rgba> {
        match value.map(str::trim) {
            None | Some("default") | Some("") => Some(self.default_stroke()),
            Some("none") | Some("transparent") => None,
            Some(s) => Rgba::parse(s),
        }
    }

    pub fn resolve_font(self, value: Option<&str>) -> Rgba {
        match value.map(str::trim) {
            None | Some("default") | Some("") => self.default_font(),
            Some("none") | Some("transparent") => Rgba::TRANSPARENT,
            Some(s) => Rgba::parse(s).unwrap_or_else(|| self.default_font()),
        }
    }

    pub fn resolve_optional(self, value: Option<&str>) -> Option<Rgba> {
        match value.map(str::trim) {
            None | Some("none") | Some("transparent") | Some("") => None,
            Some("default") => Some(self.default_paper_bg()),
            Some(s) => Rgba::parse(s),
        }
    }
}

/// Classic draw.io palette rows (fill, stroke) matching Format panel swatches.
pub const DRAWIO_SWATCH_PAIRS: &[(&str, &str)] = &[
    ("#F5F5F5", "#666666"), // Gray
    ("#DAE8FC", "#6C8EBF"), // Blue
    ("#D5E8D4", "#82B366"), // Green
    ("#FFE6CC", "#D79B00"), // Orange
    ("#FFF2CC", "#D6B656"), // Yellow
    ("#F8CECC", "#B85450"), // Red
    ("#E1D5E7", "#9673A6"), // Purple
    ("#B0E3E6", "#0E8088"), // Teal
    ("#FFFFFF", "#000000"), // White
    ("#1E2022", "#C0C0C0"), // Dark
    ("#0050EF", "#001DBC"), // Vivid Blue
    ("#008A00", "#005700"), // Vivid Green
    ("#FA6800", "#C73500"), // Vivid Orange
    ("#E3C800", "#B09500"), // Vivid Yellow
    ("#E51400", "#B20000"), // Vivid Red
    ("#6A00FF", "#3700CC"), // Vivid Purple
];

pub const QUICK_COLORS: &[&str] = &[
    "#FFFFFF", "#F5F5F5", "#DAE8FC", "#D5E8D4", "#FFE6CC", "#FFF2CC", "#F8CECC", "#E1D5E7",
    "#000000", "#666666", "#6C8EBF", "#82B366", "#D79B00", "#D6B656", "#B85450", "#9673A6",
    "#E51400", "#FA6800", "#E3C800", "#008A00", "#00ABA9", "#0050EF", "#6A00FF", "#D80073",
];
