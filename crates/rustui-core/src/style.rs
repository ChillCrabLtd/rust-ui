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

/// How much colours stand out from each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorSchemeContrast {
    #[default]
    Standard,
    /// The user has chosen to increase contrast.
    Increased,
}
impl ColorSchemeContrast {
    pub const STANDARD: Self = Self::Standard;
    pub const INCREASED: Self = Self::Increased;
}

/// Everything that decides how colours and materials look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Appearance {
    pub scheme: ColorScheme,
    pub contrast: ColorSchemeContrast,
    /// Glass lets nothing through.
    pub reduce_transparency: bool,
    /// Glass does not stretch, and nothing grows out of something else.
    pub reduce_motion: bool,
    /// Gradients start on the side that text does.
    pub direction: LayoutDirection,
}
impl From<ColorScheme> for Appearance {
    fn from(scheme: ColorScheme) -> Self {
        Appearance { scheme, ..Appearance::default() }
    }
}

/// A colour that may differ between light and dark appearance, and with
/// increased contrast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    light: [f32; 4],
    dark: [f32; 4],
    /// The same with increased contrast.
    strong_light: [f32; 4],
    strong_dark: [f32; 4],
}

const fn hex(rgb: u32) -> [f32; 4] {
    [(rgb >> 16 & 255) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, 1.0]
}
const fn dynamic(light: u32, dark: u32) -> Color {
    Color::both(hex(light), hex(dark))
}
const fn faded(light: u32, la: f32, dark: u32, da: f32) -> Color {
    let (mut l, mut d) = (hex(light), hex(dark));
    l[3] = la;
    d[3] = da;
    Color::both(l, d)
}

/// `Color(.brand)`: a colour by name, where a view is expected.
#[allow(non_snake_case)]
pub fn Color(color: Color) -> Color {
    color
}

impl Color {
    pub const RED: Color = dynamic(0xFF383C, 0xFF4245).strong(dynamic(0xE9152D, 0xFF6165));
    pub const ORANGE: Color = dynamic(0xFF8D28, 0xFF9230).strong(dynamic(0xC55300, 0xFFA056));
    pub const YELLOW: Color = dynamic(0xFFCC00, 0xFFD600).strong(dynamic(0xA16A00, 0xFEDF43));
    pub const GREEN: Color = dynamic(0x34C759, 0x30D158).strong(dynamic(0x008932, 0x4AD968));
    pub const MINT: Color = dynamic(0x00C8B3, 0x00DAC3).strong(dynamic(0x008575, 0x54DFCB));
    pub const TEAL: Color = dynamic(0x00C3D0, 0x00D2E0).strong(dynamic(0x008198, 0x3BDDEC));
    pub const CYAN: Color = dynamic(0x00C0E8, 0x3CD3FE).strong(dynamic(0x007EAE, 0x6DD9FF));
    pub const BLUE: Color = dynamic(0x0088FF, 0x0091FF).strong(dynamic(0x1E6EF4, 0x5CB8FF));
    pub const INDIGO: Color = dynamic(0x6155F5, 0x6D7CFF).strong(dynamic(0x564ADE, 0xA7AAFF));
    pub const PURPLE: Color = dynamic(0xCB30E0, 0xDB34F2).strong(dynamic(0xB02FC2, 0xEA8DFF));
    pub const PINK: Color = dynamic(0xFF2D55, 0xFF375F).strong(dynamic(0xE7124D, 0xFF8AC4));
    pub const BROWN: Color = dynamic(0xAC7F5E, 0xB78A66).strong(dynamic(0x956D51, 0xDBA679));
    pub const GRAY: Color = dynamic(0x8E8E93, 0x8E8E93).strong(dynamic(0x6C6C70, 0xAEAEB2));
    pub const BLACK: Color = dynamic(0x000000, 0x000000);
    pub const WHITE: Color = dynamic(0xFFFFFF, 0xFFFFFF);
    pub const CLEAR: Color = Color::both([0.0; 4], [0.0; 4]);

    pub const PRIMARY: Color = dynamic(0x000000, 0xFFFFFF);
    pub const SECONDARY: Color = faded(0x3C3C43, 0.6, 0xEBEBF5, 0.6).strong(faded(0x3C3C43, 0.8, 0xEBEBF5, 0.7));
    pub const TERTIARY: Color = faded(0x3C3C43, 0.3, 0xEBEBF5, 0.3).strong(faded(0x3C3C43, 0.7, 0xEBEBF5, 0.55));
    pub const SEPARATOR: Color = faded(0x3C3C43, 0.12, 0x545458, 0.5);
    pub const SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x000000);
    pub const SECONDARY_SYSTEM_BACKGROUND: Color = dynamic(0xF2F2F7, 0x1C1C1E).strong(dynamic(0xEBEBF0, 0x242426));
    pub const TERTIARY_SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x2C2C2E).strong(dynamic(0xFFFFFF, 0x363638));
    pub const GROUPED_BACKGROUND: Color = dynamic(0xF2F2F7, 0x000000).strong(dynamic(0xEBEBF0, 0x000000));
    pub const SECONDARY_GROUPED_BACKGROUND: Color = dynamic(0xFFFFFF, 0x1C1C1E).strong(dynamic(0xFFFFFF, 0x242426));
    pub const FILL: Color = faded(0x787880, 0.2, 0x787880, 0.36).strong(faded(0x787880, 0.28, 0x787880, 0.44));
    pub const SECONDARY_FILL: Color = faded(0x787880, 0.16, 0x787880, 0.32).strong(faded(0x787880, 0.24, 0x787880, 0.4));
    pub const TERTIARY_FILL: Color = faded(0x767680, 0.12, 0x767680, 0.24).strong(faded(0x767680, 0.2, 0x767680, 0.32));
    pub const QUATERNARY_FILL: Color = faded(0x747480, 0.08, 0x767680, 0.18).strong(faded(0x747480, 0.16, 0x767680, 0.26));

    /// Components from 0 to 1, in sRGB.
    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        let c = [red, green, blue, 1.0];
        Color::both(c, c)
    }
    const fn both(light: [f32; 4], dark: [f32; 4]) -> Self {
        Color { light, dark, strong_light: light, strong_dark: dark }
    }
    /// The colour to use instead when contrast is increased.
    pub const fn strong(self, strong: Color) -> Self {
        Color { strong_light: strong.strong_light, strong_dark: strong.strong_dark, ..self }
    }
    pub const fn rgba(red: f32, green: f32, blue: f32, opacity: f32) -> Self {
        let c = [red, green, blue, opacity];
        Color::both(c, c)
    }
    /// A colour such as `Color::hex(0xFF9500)`.
    pub const fn hex(rgb: u32) -> Self {
        dynamic(rgb, rgb)
    }
    pub const fn light_dark(light: Color, dark: Color) -> Self {
        Color { light: light.light, dark: dark.dark, strong_light: light.strong_light, strong_dark: dark.strong_dark }
    }
    pub const fn opacity(mut self, opacity: f64) -> Self {
        self.light[3] *= opacity as f32;
        self.dark[3] *= opacity as f32;
        self.strong_light[3] *= opacity as f32;
        self.strong_dark[3] *= opacity as f32;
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
    pub fn resolve(&self, appearance: impl Into<Appearance>) -> [f32; 4] {
        let a = appearance.into();
        match (a.scheme, a.contrast) {
            (ColorScheme::Light, ColorSchemeContrast::Standard) => self.light,
            (ColorScheme::Dark, ColorSchemeContrast::Standard) => self.dark,
            (ColorScheme::Light, ColorSchemeContrast::Increased) => self.strong_light,
            (ColorScheme::Dark, ColorSchemeContrast::Increased) => self.strong_dark,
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

/// How heavy text is, for `legibilityWeight` in the environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LegibilityWeight {
    #[default]
    Regular,
    /// The user has chosen bold text.
    Bold,
}
impl LegibilityWeight {
    pub const REGULAR: Self = Self::Regular;
    pub const BOLD: Self = Self::Bold;
}
impl FontWeight {
    /// The weight that stands for this one when the user wants bold text.
    fn bolder(self) -> Self {
        Self(if self.0 < 400 { self.0 + 100 } else { (self.0 + 200).min(900) })
    }
}

/// The user's text size, from the system's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum DynamicTypeSize {
    XSmall,
    Small,
    Medium,
    #[default]
    Large,
    XLarge,
    XxLarge,
    XxxLarge,
    Accessibility1,
    Accessibility2,
    Accessibility3,
    Accessibility4,
    Accessibility5,
}
impl DynamicTypeSize {
    pub const X_SMALL: Self = Self::XSmall;
    pub const SMALL: Self = Self::Small;
    pub const MEDIUM: Self = Self::Medium;
    pub const LARGE: Self = Self::Large;
    pub const X_LARGE: Self = Self::XLarge;
    pub const XX_LARGE: Self = Self::XxLarge;
    pub const XXX_LARGE: Self = Self::XxxLarge;
    pub const ACCESSIBILITY1: Self = Self::Accessibility1;
    pub const ACCESSIBILITY2: Self = Self::Accessibility2;
    pub const ACCESSIBILITY3: Self = Self::Accessibility3;
    pub const ACCESSIBILITY4: Self = Self::Accessibility4;
    pub const ACCESSIBILITY5: Self = Self::Accessibility5;
    /// From the smallest to the largest.
    pub const ALL: [Self; 12] = [
        Self::XSmall,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::XLarge,
        Self::XxLarge,
        Self::XxxLarge,
        Self::Accessibility1,
        Self::Accessibility2,
        Self::Accessibility3,
        Self::Accessibility4,
        Self::Accessibility5,
    ];
    /// Whether it is so large that views side by side may have to be stacked.
    pub fn is_accessibility_size(self) -> bool {
        self >= Self::Accessibility1
    }
}
/// What [`dynamic_type_size`] accepts: a size, or a range of them.
///
/// [`dynamic_type_size`]: crate::views::ViewExt::dynamic_type_size
pub trait IntoDynamicTypeSizes: Clone + 'static {
    /// The size in the range that is nearest to the user's.
    fn nearest(&self, size: DynamicTypeSize) -> DynamicTypeSize;
}
impl IntoDynamicTypeSizes for DynamicTypeSize {
    fn nearest(&self, _: DynamicTypeSize) -> DynamicTypeSize {
        *self
    }
}
impl IntoDynamicTypeSizes for std::ops::RangeInclusive<DynamicTypeSize> {
    fn nearest(&self, size: DynamicTypeSize) -> DynamicTypeSize {
        size.min(*self.end()).max(*self.start())
    }
}
impl IntoDynamicTypeSizes for std::ops::RangeToInclusive<DynamicTypeSize> {
    fn nearest(&self, size: DynamicTypeSize) -> DynamicTypeSize {
        size.min(self.end)
    }
}
impl IntoDynamicTypeSizes for std::ops::RangeFrom<DynamicTypeSize> {
    fn nearest(&self, size: DynamicTypeSize) -> DynamicTypeSize {
        size.max(self.start)
    }
}

/// A text style, or a font of a fixed size.
///
/// The styles follow the user's text size, and [`Font::system`] does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    /// At the default text size.
    pub(crate) size: f64,
    pub(crate) line_height: f64,
    pub(crate) weight: FontWeight,
    pub(crate) italic: bool,
    pub(crate) monospaced_digit: bool,
    /// The sizes of a text style, from the smallest text size to the largest.
    sizes: Option<&'static [u8; 12]>,
}
/// The line height that Apple gives to text of a size, in points.
const fn leading(size: u8) -> f64 {
    let extra = match size {
        ..=11 => 2,
        12 => 4,
        13..=21 => 5,
        22..=29 => 6,
        30..=37 => 7,
        38..=46 => 8,
        47..=54 => 9,
        _ => 10,
    };
    (size + extra) as f64
}
impl Font {
    pub const LARGE_TITLE: Font = Font::style(&[31, 32, 33, 34, 36, 38, 40, 44, 48, 52, 56, 60], FontWeight::REGULAR);
    pub const TITLE: Font = Font::style(&[25, 26, 27, 28, 30, 32, 34, 38, 43, 48, 53, 58], FontWeight::REGULAR);
    pub const TITLE2: Font = Font::style(&[19, 20, 21, 22, 24, 26, 28, 34, 39, 44, 50, 56], FontWeight::REGULAR);
    pub const TITLE3: Font = Font::style(&[17, 18, 19, 20, 22, 24, 26, 31, 37, 43, 49, 55], FontWeight::REGULAR);
    pub const HEADLINE: Font = Font::style(&[14, 15, 16, 17, 19, 21, 23, 28, 33, 40, 47, 53], FontWeight::SEMIBOLD);
    pub const BODY: Font = Font::style(&[14, 15, 16, 17, 19, 21, 23, 28, 33, 40, 47, 53], FontWeight::REGULAR);
    pub const CALLOUT: Font = Font::style(&[13, 14, 15, 16, 18, 20, 22, 26, 32, 38, 44, 51], FontWeight::REGULAR);
    pub const SUBHEADLINE: Font = Font::style(&[12, 13, 14, 15, 17, 19, 21, 25, 30, 36, 42, 49], FontWeight::REGULAR);
    pub const FOOTNOTE: Font = Font::style(&[12, 12, 12, 13, 15, 17, 19, 23, 27, 33, 38, 44], FontWeight::REGULAR);
    pub const CAPTION: Font = Font::style(&[11, 11, 11, 12, 14, 16, 18, 22, 26, 32, 37, 43], FontWeight::REGULAR);
    pub const CAPTION2: Font = Font::style(&[11, 11, 11, 11, 13, 15, 17, 20, 24, 29, 34, 40], FontWeight::REGULAR);

    const fn style(sizes: &'static [u8; 12], weight: FontWeight) -> Self {
        let size = sizes[DynamicTypeSize::Large as usize];
        Font { size: size as f64, line_height: leading(size), weight, italic: false, monospaced_digit: false, sizes: Some(sizes) }
    }
    pub fn system(size: impl Into<f64>) -> Self {
        let size = size.into();
        Font { size, line_height: (size * 1.2).round(), weight: FontWeight::REGULAR, italic: false, monospaced_digit: false, sizes: None }
    }
    /// The font to draw with for a text size and weight.
    pub(crate) fn scaled(mut self, size: DynamicTypeSize, weight: LegibilityWeight) -> Self {
        if let Some(sizes) = self.sizes.take() {
            let size = sizes[size as usize];
            (self.size, self.line_height) = (f64::from(size), leading(size));
        }
        if weight == LegibilityWeight::Bold {
            self.weight = self.weight.bolder();
        }
        self
    }
    /// The same at the default text size, whatever the user's is.
    pub(crate) const fn fixed(mut self) -> Self {
        self.sizes = None;
        self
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
    /// The alignment on screen, for text that is laid out from the left.
    pub(crate) fn on_screen(self, direction: LayoutDirection) -> Self {
        match self {
            Self::Leading if direction.is_rtl() => Self::Trailing,
            Self::Trailing if direction.is_rtl() => Self::Leading,
            same => same,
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

/// Which way a language is read, and so which side views start from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}
impl LayoutDirection {
    pub const LEFT_TO_RIGHT: Self = Self::LeftToRight;
    pub const RIGHT_TO_LEFT: Self = Self::RightToLeft;
    pub(crate) fn is_rtl(self) -> bool {
        self == Self::RightToLeft
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_styles_have_the_line_heights_of_ios() {
        let at = |font: Font, size| {
            let f = font.scaled(size, LegibilityWeight::Regular);
            (f.size, f.line_height)
        };
        use DynamicTypeSize::*;
        // Apple's Human Interface Guidelines.
        for (font, sizes) in [
            (Font::LARGE_TITLE, [(31., 38.), (34., 41.), (40., 48.), (44., 52.), (60., 70.)]),
            (Font::TITLE, [(25., 31.), (28., 34.), (34., 41.), (38., 46.), (58., 68.)]),
            (Font::TITLE2, [(19., 24.), (22., 28.), (28., 34.), (34., 41.), (56., 66.)]),
            (Font::BODY, [(14., 19.), (17., 22.), (23., 29.), (28., 34.), (53., 62.)]),
            (Font::SUBHEADLINE, [(12., 16.), (15., 20.), (21., 26.), (25., 31.), (49., 58.)]),
            (Font::CAPTION2, [(11., 13.), (11., 13.), (17., 22.), (20., 25.), (40., 48.)]),
        ] {
            assert_eq!([XSmall, Large, XxxLarge, Accessibility1, Accessibility5].map(|s| at(font, s)), sizes);
        }
        assert_eq!(at(Font::system(20), Accessibility5), (20., 24.));
    }

    #[test]
    fn bold_text_is_heavier_at_every_weight() {
        let bold = |w: FontWeight| Font::BODY.weight(w).scaled(DynamicTypeSize::Large, LegibilityWeight::Bold).weight;
        assert_eq!([FontWeight::LIGHT, FontWeight::REGULAR, FontWeight::BOLD, FontWeight::BLACK].map(bold), [400, 600, 900, 900].map(FontWeight));
    }
}
