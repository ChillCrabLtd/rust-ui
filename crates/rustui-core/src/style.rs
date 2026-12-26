//! Colours, fonts and other visual vocabulary, with the values of iOS 27.

use crate::type_metrics::{self, Lines, Sizes};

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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    /// Light or dark.
    pub scheme: ColorScheme,
    /// Whether the user wants stronger colours.
    pub contrast: ColorSchemeContrast,
    /// Glass lets nothing through.
    pub reduce_transparency: bool,
    /// Glass does not stretch, and nothing grows out of something else.
    pub reduce_motion: bool,
    /// Gradients start on the side that text does.
    pub direction: LayoutDirection,
    /// In a sheet, whose backgrounds are lighter in the dark.
    pub elevated: bool,
    /// What [`Color::TINT`] stands for.
    pub tint: Color,
}
impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            scheme: ColorScheme::default(),
            contrast: ColorSchemeContrast::default(),
            reduce_transparency: false,
            reduce_motion: false,
            direction: LayoutDirection::default(),
            elevated: false,
            tint: Color::BLUE,
        }
    }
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
    /// It stands for the tint of where it is drawn, and only its opacity counts.
    is_tint: bool,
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
    /// Whether nothing shines through, whatever the appearance.
    pub(crate) fn is_opaque(&self) -> bool {
        !self.is_tint && [self.light, self.dark, self.strong_light, self.strong_dark].iter().all(|c| c[3] >= 1.0)
    }
    /// The same, or this tint if it stands for the tint.
    pub(crate) fn or_tint(self, tint: Color) -> Color {
        if self.is_tint { tint.opacity(self.light[3].into()) } else { self }
    }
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

    /// The colour that `.tint(..)` gives to what is around the view, or blue:
    /// `.foregroundStyle(.tint)`.
    pub const TINT: Color = Color { is_tint: true, ..Color::BLACK };
    pub const PRIMARY: Color = dynamic(0x000000, 0xFFFFFF);
    pub const SECONDARY: Color = faded(0x3C3C43, 0.6, 0xEBEBF5, 0.6).strong(faded(0x3C3C43, 0.8, 0xEBEBF5, 0.7));
    pub const TERTIARY: Color = faded(0x3C3C43, 0.3, 0xEBEBF5, 0.3).strong(faded(0x3C3C43, 0.7, 0xEBEBF5, 0.55));
    pub const QUATERNARY: Color = faded(0x3C3C43, 0.18, 0xEBEBF5, 0.16).strong(faded(0x3C3C43, 0.55, 0xEBEBF5, 0.4));
    pub const SEPARATOR: Color = faded(0x3C3C43, 0.12, 0x545458, 0.5);
    /// The same as [`Color::SYSTEM_BACKGROUND`].
    pub const BACKGROUND: Color = Self::SYSTEM_BACKGROUND;
    pub const SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x000000);
    pub const SECONDARY_SYSTEM_BACKGROUND: Color = dynamic(0xF2F2F7, 0x1C1C1E).strong(dynamic(0xEBEBF0, 0x242426));
    pub const TERTIARY_SYSTEM_BACKGROUND: Color = dynamic(0xFFFFFF, 0x2C2C2E).strong(dynamic(0xFFFFFF, 0x363638));
    pub const SYSTEM_GROUPED_BACKGROUND: Color = dynamic(0xF2F2F7, 0x000000).strong(dynamic(0xEBEBF0, 0x000000));
    pub const SECONDARY_SYSTEM_GROUPED_BACKGROUND: Color = dynamic(0xFFFFFF, 0x1C1C1E).strong(dynamic(0xFFFFFF, 0x242426));
    pub const TERTIARY_SYSTEM_GROUPED_BACKGROUND: Color = dynamic(0xF2F2F7, 0x2C2C2E).strong(dynamic(0xEBEBF0, 0x363638));
    pub const SYSTEM_FILL: Color = faded(0x787880, 0.2, 0x787880, 0.36).strong(faded(0x787880, 0.28, 0x787880, 0.44));
    pub const SECONDARY_SYSTEM_FILL: Color = faded(0x787880, 0.16, 0x787880, 0.32).strong(faded(0x787880, 0.24, 0x787880, 0.4));
    pub const TERTIARY_SYSTEM_FILL: Color = faded(0x767680, 0.12, 0x767680, 0.24).strong(faded(0x767680, 0.2, 0x767680, 0.32));
    pub const QUATERNARY_SYSTEM_FILL: Color = faded(0x747480, 0.08, 0x767680, 0.18).strong(faded(0x747480, 0.16, 0x767680, 0.26));

    /// What the backgrounds become in a dark sheet.
    const ELEVATED: [([Color; 2], [f32; 3]); 3] = [
        ([Self::SYSTEM_BACKGROUND, Self::SYSTEM_GROUPED_BACKGROUND], [28.0, 28.0, 30.0]),
        ([Self::SECONDARY_SYSTEM_BACKGROUND, Self::SECONDARY_SYSTEM_GROUPED_BACKGROUND], [44.0, 44.0, 46.0]),
        ([Self::TERTIARY_SYSTEM_BACKGROUND, Self::TERTIARY_SYSTEM_GROUPED_BACKGROUND], [58.0, 58.0, 60.0]),
    ];

    /// Components from 0 to 1, in sRGB.
    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        let c = [red, green, blue, 1.0];
        Color::both(c, c)
    }
    const fn both(light: [f32; 4], dark: [f32; 4]) -> Self {
        Color { light, dark, strong_light: light, strong_dark: dark, is_tint: false }
    }
    /// The colour to use instead when contrast is increased.
    pub const fn strong(self, strong: Color) -> Self {
        Color { strong_light: strong.strong_light, strong_dark: strong.strong_dark, ..self }
    }
    /// Components from 0 to 1, in sRGB. In `ui!`: `Color(red: 1, green: 0.5, blue: 0,
    /// opacity: 0.5)`.
    pub const fn rgba(red: f32, green: f32, blue: f32, opacity: f32) -> Self {
        let c = [red, green, blue, opacity];
        Color::both(c, c)
    }
    /// A colour such as `Color::hex(0xFF9500)`.
    pub const fn hex(rgb: u32) -> Self {
        dynamic(rgb, rgb)
    }
    /// One colour for light mode and one for dark mode.
    pub const fn light_dark(light: Color, dark: Color) -> Self {
        Color { light: light.light, dark: dark.dark, strong_light: light.strong_light, strong_dark: dark.strong_dark, is_tint: false }
    }
    /// The same colour, this much of it from 0 to 1.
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
        self.is_tint == other.is_tint
    }
    /// The concrete RGBA components in the given appearance.
    pub fn resolve(&self, appearance: impl Into<Appearance>) -> [f32; 4] {
        let a = appearance.into();
        if self.is_tint {
            // A tint is no tint of itself, see `ViewExt::tint`.
            return Color { is_tint: false, ..self.or_tint(a.tint) }.resolve(a);
        }
        if a.elevated && a.scheme == ColorScheme::Dark {
            let strong = a.contrast == ColorSchemeContrast::Increased;
            for (levels, [r, g, b]) in Self::ELEVATED {
                if levels.contains(self) {
                    let more = if strong { [8.0, 8.0, 8.0] } else { [0.0; 3] };
                    return [(r + more[0]) / 255.0, (g + more[1]) / 255.0, (b + more[2]) / 255.0, self.dark[3]];
                }
            }
        }
        match (a.scheme, a.contrast) {
            (ColorScheme::Light, ColorSchemeContrast::Standard) => self.light,
            (ColorScheme::Dark, ColorSchemeContrast::Standard) => self.dark,
            (ColorScheme::Light, ColorSchemeContrast::Increased) => self.strong_light,
            (ColorScheme::Dark, ColorSchemeContrast::Increased) => self.strong_dark,
        }
    }
}

/// How bold text is, from 100 to 900.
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

/// The kind of letters a font has. The default one is part of the app and the
/// same everywhere; the others are those of the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontDesign {
    #[default]
    Default,
    /// New York on Apple's systems.
    Serif,
    Rounded,
    /// Letters that are all as wide as each other.
    Monospaced,
}
impl FontDesign {
    pub const DEFAULT: Self = Self::Default;
    pub const SERIF: Self = Self::Serif;
    pub const ROUNDED: Self = Self::Rounded;
    pub const MONOSPACED: Self = Self::Monospaced;
}

/// How wide letters are, in percent. The app's own font has one width, so the
/// others come from the system's font where that has them: on Apple's systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontWidth(pub u16);
impl FontWidth {
    pub const COMPRESSED: Self = Self(50);
    pub const CONDENSED: Self = Self(70);
    pub const STANDARD: Self = Self(100);
    pub const EXPANDED: Self = Self(130);
}
impl Default for FontWidth {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// How letters are changed before they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextCase {
    Uppercase,
    Lowercase,
}
impl TextCase {
    pub const UPPERCASE: Self = Self::Uppercase;
    pub const LOWERCASE: Self = Self::Lowercase;
    pub(crate) fn apply(self, text: &str, locale: &crate::resource::Locale) -> String {
        // The languages with a dotless i keep the two apart.
        let turkic = ["tr", "az"].contains(&locale.identifier().split('-').next().unwrap_or_default());
        match self {
            TextCase::Uppercase if turkic => text.replace('i', "İ").to_uppercase(),
            TextCase::Uppercase => text.to_uppercase(),
            TextCase::Lowercase if turkic => text.replace('I', "ı").replace('İ', "i").to_lowercase(),
            TextCase::Lowercase => text.to_lowercase(),
        }
    }
}

/// Where the dots go in text that has to be cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TruncationMode {
    Head,
    Middle,
    #[default]
    Tail,
}
impl TruncationMode {
    pub const HEAD: Self = Self::Head;
    pub const MIDDLE: Self = Self::Middle;
    pub const TAIL: Self = Self::Tail;
}

/// A text style, or a font of a fixed size.
///
/// The styles follow the user's text size, and so does [`Font::custom`], but
/// [`Font::system`] does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    /// At the default text size.
    pub(crate) size: f64,
    pub(crate) lines: Lines,
    pub(crate) weight: FontWeight,
    pub(crate) italic: bool,
    pub(crate) monospaced_digit: bool,
    pub(crate) design: FontDesign,
    pub(crate) width: FontWidth,
    /// The family or the full name of a font that is not one of the above.
    pub(crate) name: Option<&'static str>,
    /// Those of a text style, which follow the user's text size.
    sizes: Option<&'static Sizes>,
}
/// What things that grow with text of a size go by, as UIFontMetrics does.
fn leading(size: f64) -> f64 {
    let extra = match size as u8 {
        ..=11 => 2,
        12 => 4,
        13..=21 => 5,
        22..=29 => 6,
        30..=37 => 7,
        38..=46 => 8,
        47..=54 => 9,
        _ => 10,
    };
    size + f64::from(extra)
}
impl Font {
    pub const LARGE_TITLE: Font = Font::style(&type_metrics::LARGE_TITLE, FontWeight::REGULAR);
    pub const TITLE: Font = Font::style(&type_metrics::TITLE, FontWeight::REGULAR);
    pub const TITLE2: Font = Font::style(&type_metrics::TITLE2, FontWeight::REGULAR);
    pub const TITLE3: Font = Font::style(&type_metrics::TITLE3, FontWeight::REGULAR);
    pub const HEADLINE: Font = Font::style(&type_metrics::BODY, FontWeight::SEMIBOLD);
    pub const BODY: Font = Font::style(&type_metrics::BODY, FontWeight::REGULAR);
    pub const CALLOUT: Font = Font::style(&type_metrics::CALLOUT, FontWeight::REGULAR);
    pub const SUBHEADLINE: Font = Font::style(&type_metrics::SUBHEADLINE, FontWeight::REGULAR);
    pub const FOOTNOTE: Font = Font::style(&type_metrics::FOOTNOTE, FontWeight::REGULAR);
    pub const CAPTION: Font = Font::style(&type_metrics::CAPTION, FontWeight::REGULAR);
    pub const CAPTION2: Font = Font::style(&type_metrics::CAPTION2, FontWeight::REGULAR);

    const fn style(sizes: &'static Sizes, weight: FontWeight) -> Self {
        let lines = sizes[DynamicTypeSize::Large as usize];
        Font { sizes: Some(sizes), weight, ..Font::plain(lines.size, lines) }
    }
    const fn plain(size: f64, lines: Lines) -> Self {
        let (design, width) = (FontDesign::Default, FontWidth::STANDARD);
        Font { size, lines, weight: FontWeight::REGULAR, italic: false, monospaced_digit: false, design, width, name: None, sizes: None }
    }
    /// The usual font in a size of your own, which grows with the text size of the user:
    /// `.system(size: 17, weight: .bold)`.
    pub fn system(size: impl Into<f64>) -> Self {
        let size = size.into();
        Font::plain(size, Lines::of_system(size))
    }
    /// A font from the app's `resources/fonts`, or one the system has, by the
    /// name of its family or its own. It grows with the user's text size as
    /// body text does. In `ui!`: `.font(.custom("Pacifico", size: 24))`.
    ///
    /// Text is shown in the default font if there is none of that name.
    pub fn custom(name: impl AsRef<str>, size: impl Into<f64>) -> Self {
        Self::custom_relative_to(name, size, Font::BODY)
    }
    /// The same, growing like another text style. In `ui!`:
    /// `.font(.custom("Pacifico", size: 40, relativeTo: .largeTitle))`.
    pub fn custom_relative_to(name: impl AsRef<str>, size: impl Into<f64>, style: Font) -> Self {
        Font { sizes: style.sizes, ..Self::custom_fixed(name, size) }
    }
    /// The same at one size only. In `ui!`: `.font(.custom("Pacifico", fixedSize: 24))`.
    pub fn custom_fixed(name: impl AsRef<str>, size: impl Into<f64>) -> Self {
        Font { name: Some(known(name.as_ref())), ..Font::plain(size.into(), Lines::OF_THE_FONT) }
    }
    /// How much larger things next to text of this style are at a text size.
    pub(crate) fn growth(&self, size: DynamicTypeSize) -> f64 {
        self.sizes.map_or(1.0, |sizes| leading(sizes[size as usize].size) / leading(sizes[DynamicTypeSize::Large as usize].size))
    }
    /// The font to draw with for a text size and weight.
    pub(crate) fn scaled(mut self, size: DynamicTypeSize, weight: LegibilityWeight) -> Self {
        if let Some(sizes) = self.sizes.take() {
            let now = sizes[size as usize];
            if self.name.is_some() {
                // By as much as lines of the style grow, like UIFontMetrics.
                self.size *= leading(now.size) / leading(sizes[DynamicTypeSize::Large as usize].size);
            } else {
                (self.size, self.lines) = (now.size, now);
            }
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
    /// The same font in another weight.
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
    /// The same font in bold.
    pub const fn bold(self) -> Self {
        self.weight(FontWeight::BOLD)
    }
    /// The same font, slanted.
    pub const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    /// The same font with digits that are all as wide, for numbers that change.
    pub const fn monospaced_digit(mut self) -> Self {
        self.monospaced_digit = true;
        self
    }
    /// The same size and weight with other letters.
    pub const fn design(mut self, design: FontDesign) -> Self {
        self.design = design;
        self
    }
    /// The same size with letters that are all as wide.
    pub const fn monospaced(self) -> Self {
        self.design(FontDesign::Monospaced)
    }
    /// The same font with narrow or wide letters.
    pub const fn width(mut self, width: FontWidth) -> Self {
        self.width = width;
        self
    }
    /// The same font drawn larger or smaller.
    pub(crate) fn resized(mut self, factor: f64) -> Self {
        self.size *= factor;
        self.lines = self.lines.resized(factor);
        self
    }
}
/// Keeps the name of a font for good, as fonts are copied all the time. An app
/// has a few of them.
fn known(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    names.iter().copied().find(|n| *n == name).unwrap_or_else(|| {
        let name: &'static str = name.to_string().leak();
        names.push(name);
        name
    })
}

/// Which side lines of text start at.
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

/// Across or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
impl Axis {
    pub const HORIZONTAL: Self = Self::Horizontal;
    pub const VERTICAL: Self = Self::Vertical;
}
/// For what takes one axis or both.
impl IntoIterator for Axis {
    type Item = Axis;
    type IntoIter = std::iter::Once<Axis>;
    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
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
    /// The same as `Small` on iOS.
    Mini,
    Small,
    #[default]
    Regular,
    Large,
    /// The same as `Large` on iOS.
    ExtraLarge,
}
impl ControlSize {
    pub const MINI: Self = Self::Mini;
    pub const EXTRA_LARGE: Self = Self::ExtraLarge;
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
            (f.size, (f.lines.height * 3.0).round())
        };
        use DynamicTypeSize::*;
        // SwiftUI on iOS 27.3, in pixels of a third of a point.
        for (font, sizes) in [
            (Font::LARGE_TITLE, [(31., 117.), (34., 128.), (40., 151.), (44., 166.), (60., 226.)]),
            (Font::TITLE, [(25., 101.), (28., 113.), (34., 137.), (38., 153.), (58., 232.)]),
            (Font::TITLE2, [(19., 74.), (22., 85.), (28., 108.), (34., 131.), (56., 215.)]),
            (Font::BODY, [(14., 56.), (17., 67.), (23., 91.), (28., 110.), (53., 207.)]),
            (Font::SUBHEADLINE, [(12., 48.), (15., 60.), (21., 83.), (25., 99.), (49., 193.)]),
            (Font::CAPTION2, [(11., 46.), (11., 46.), (17., 72.), (20., 84.), (40., 166.)]),
        ] {
            assert_eq!([XSmall, Large, XxxLarge, Accessibility1, Accessibility5].map(|s| at(font, s)), sizes);
        }
        assert_eq!(at(Font::system(20), Accessibility5), (20., 72.));
        assert_eq!(at(Font::system(17), Large), (17., 61.));
        // UIFontMetrics on iOS 27.3, which rounds to pixels.
        for (size, style, expected) in
            [(Accessibility1, Font::BODY, 30.91), (Accessibility5, Font::BODY, 56.36), (Accessibility1, Font::TITLE, 27.06), (XSmall, Font::BODY, 17.27)]
        {
            let grown = at(Font::custom_relative_to("Any", 20, style), size).0;
            assert!((grown - expected).abs() < 0.01, "{grown}");
        }
        assert_eq!(at(Font::custom_fixed("Any", 20), Accessibility5).0, 20.);
    }

    #[test]
    fn bold_text_is_heavier_at_every_weight() {
        let bold = |w: FontWeight| Font::BODY.weight(w).scaled(DynamicTypeSize::Large, LegibilityWeight::Bold).weight;
        assert_eq!([FontWeight::LIGHT, FontWeight::REGULAR, FontWeight::BOLD, FontWeight::BLACK].map(bold), [400, 600, 900, 900].map(FontWeight));
    }
}
