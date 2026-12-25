//! Colours, fonts and other visual vocabulary, with the values of iOS 27.

/// Light or dark appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}
impl ColorScheme {
    pub const LIGHT: Self = Self::Light;
    pub const DARK: Self = Self::Dark;
}

/// A colour that may differ between light and dark appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    light: [f32; 4],
    dark: [f32; 4],
}

const fn hex(rgb: u32) -> [f32; 4] {
    [(rgb >> 16 & 255) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, 1.0]
}
const fn dynamic(light: u32, dark: u32) -> Color {
    Color { light: hex(light), dark: hex(dark) }
}
const fn faded(light: u32, la: f32, dark: u32, da: f32) -> Color {
    let (mut l, mut d) = (hex(light), hex(dark));
    l[3] = la;
    d[3] = da;
    Color { light: l, dark: d }
}

/// `Color(.brand)`: a colour by name, where a view is expected.
#[allow(non_snake_case)]
pub fn Color(color: Color) -> Color {
    color
}

impl Color {
    pub const RED: Color = dynamic(0xFF383C, 0xFF4245);
    pub const ORANGE: Color = dynamic(0xFF8D28, 0xFF9230);
    pub const YELLOW: Color = dynamic(0xFFCC00, 0xFFD600);
    pub const GREEN: Color = dynamic(0x34C759, 0x30D158);
    pub const MINT: Color = dynamic(0x00C8B3, 0x00DAC3);
    pub const TEAL: Color = dynamic(0x00C3D0, 0x00D2E0);
    pub const CYAN: Color = dynamic(0x00C0E8, 0x3CD3FE);
    pub const BLUE: Color = dynamic(0x0088FF, 0x0091FF);
    pub const INDIGO: Color = dynamic(0x6155F5, 0x6D7CFF);
    pub const PURPLE: Color = dynamic(0xCB30E0, 0xDB34F2);
    pub const PINK: Color = dynamic(0xFF2D55, 0xFF375F);
    pub const BROWN: Color = dynamic(0xAC7F5E, 0xB78A66);
    pub const GRAY: Color = dynamic(0x8E8E93, 0x8E8E93);
    pub const BLACK: Color = dynamic(0x000000, 0x000000);
    pub const WHITE: Color = dynamic(0xFFFFFF, 0xFFFFFF);
    pub const CLEAR: Color = Color { light: [0.0; 4], dark: [0.0; 4] };

    pub const PRIMARY: Color = dynamic(0x000000, 0xFFFFFF);
    pub const SECONDARY: Color = faded(0x3C3C43, 0.6, 0xEBEBF5, 0.6);
    pub const TERTIARY: Color = faded(0x3C3C43, 0.3, 0xEBEBF5, 0.3);
    pub const SEPARATOR: Color = faded(0x3C3C43, 0.12, 0x545458, 0.5);
    pub const SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x000000);
    pub const SECONDARY_SYSTEM_BACKGROUND: Color = dynamic(0xF2F2F7, 0x1C1C1E);
    pub const TERTIARY_SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x2C2C2E);
    pub const GROUPED_BACKGROUND: Color = dynamic(0xF2F2F7, 0x000000);
    pub const SECONDARY_GROUPED_BACKGROUND: Color = dynamic(0xFFFFFF, 0x1C1C1E);
    pub const FILL: Color = faded(0x787880, 0.2, 0x787880, 0.36);
    pub const SECONDARY_FILL: Color = faded(0x787880, 0.16, 0x787880, 0.32);
    pub const TERTIARY_FILL: Color = faded(0x767680, 0.12, 0x767680, 0.24);
    pub const QUATERNARY_FILL: Color = faded(0x747480, 0.08, 0x767680, 0.18);

    /// Components from 0 to 1, in sRGB.
    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        let c = [red, green, blue, 1.0];
        Color { light: c, dark: c }
    }
    /// A colour such as `Color::hex(0xFF9500)`.
    pub const fn hex(rgb: u32) -> Self {
        dynamic(rgb, rgb)
    }
    pub const fn light_dark(light: Color, dark: Color) -> Self {
        Color { light: light.light, dark: dark.dark }
    }
    pub const fn opacity(mut self, opacity: f64) -> Self {
        self.light[3] *= opacity as f32;
        self.dark[3] *= opacity as f32;
        self
    }
    /// Whether two colours are the same, for checks at compile time.
    #[doc(hidden)]
    pub const fn same(&self, other: &Color) -> bool {
        let mut i = 0;
        while i < 4 {
            if self.light[i] != other.light[i] || self.dark[i] != other.dark[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    /// The concrete RGBA components in the given appearance.
    pub fn resolve(&self, scheme: ColorScheme) -> [f32; 4] {
        match scheme {
            ColorScheme::Light => self.light,
            ColorScheme::Dark => self.dark,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontWeight(pub u16);
impl FontWeight {
    pub const ULTRA_LIGHT: Self = Self(100);
    pub const THIN: Self = Self(200);
    pub const LIGHT: Self = Self(300);
    pub const REGULAR: Self = Self(400);
    pub const MEDIUM: Self = Self(500);
    pub const SEMIBOLD: Self = Self(600);
    pub const BOLD: Self = Self(700);
    pub const HEAVY: Self = Self(800);
    pub const BLACK: Self = Self(900);
}

/// A text style. The constants use the metrics of iOS at its default text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub(crate) size: f64,
    pub(crate) line_height: f64,
    pub(crate) weight: FontWeight,
    pub(crate) italic: bool,
    pub(crate) monospaced_digit: bool,
}
impl Font {
    pub const LARGE_TITLE: Font = Font::style(34.0, 41.0, FontWeight::REGULAR);
    pub const TITLE: Font = Font::style(28.0, 34.0, FontWeight::REGULAR);
    pub const TITLE2: Font = Font::style(22.0, 28.0, FontWeight::REGULAR);
    pub const TITLE3: Font = Font::style(20.0, 25.0, FontWeight::REGULAR);
    pub const HEADLINE: Font = Font::style(17.0, 22.0, FontWeight::SEMIBOLD);
    pub const BODY: Font = Font::style(17.0, 22.0, FontWeight::REGULAR);
    pub const CALLOUT: Font = Font::style(16.0, 21.0, FontWeight::REGULAR);
    pub const SUBHEADLINE: Font = Font::style(15.0, 20.0, FontWeight::REGULAR);
    pub const FOOTNOTE: Font = Font::style(13.0, 18.0, FontWeight::REGULAR);
    pub const CAPTION: Font = Font::style(12.0, 16.0, FontWeight::REGULAR);
    pub const CAPTION2: Font = Font::style(11.0, 13.0, FontWeight::REGULAR);

    const fn style(size: f64, line_height: f64, weight: FontWeight) -> Self {
        Font { size, line_height, weight, italic: false, monospaced_digit: false }
    }
    pub fn system(size: impl Into<f64>) -> Self {
        let size = size.into();
        Font::style(size, (size * 1.2).round(), FontWeight::REGULAR)
    }
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
    pub const fn bold(self) -> Self {
        self.weight(FontWeight::BOLD)
    }
    pub const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub const fn monospaced_digit(mut self) -> Self {
        self.monospaced_digit = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextAlignment {
    #[default]
    Leading,
    Center,
    Trailing,
}
impl TextAlignment {
    /// How much of the space left goes before the text.
    pub(crate) fn share(self) -> f64 {
        match self {
            Self::Leading => 0.0,
            Self::Center => 0.5,
            Self::Trailing => 1.0,
        }
    }
    pub const LEADING: Self = Self::Leading;
    pub const CENTER: Self = Self::Center;
    pub const TRAILING: Self = Self::Trailing;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
impl Axis {
    pub const HORIZONTAL: Self = Self::Horizontal;
    pub const VERTICAL: Self = Self::Vertical;
}

/// How large buttons and similar controls are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    #[default]
    Regular,
    Large,
}
impl ControlSize {
    pub const SMALL: Self = Self::Small;
    pub const REGULAR: Self = Self::Regular;
    pub const LARGE: Self = Self::Large;
}
