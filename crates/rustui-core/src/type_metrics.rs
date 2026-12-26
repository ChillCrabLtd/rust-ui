//! How tall lines of text are, and how much space there is around them, for every
//! text style and text size, measured in SwiftUI on iOS 27.3. SwiftUI rounds them
//! to the pixels of a screen with three to a point.

/// The lines of a font.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lines {
    pub size: f64,
    /// The height of one line. 0 for what the font itself says.
    pub height: f64,
    /// From one line to the next, which can be more.
    pub pitch: f64,
    /// From the top of a line to what letters stand on.
    pub base: f64,
    /// What a stack leaves above and below the text, next to other views.
    pub above: f64,
    pub below: f64,
}
impl Lines {
    pub const OF_THE_FONT: Self = Lines { size: 0.0, height: 0.0, pitch: 0.0, base: 0.0, above: 0.0, below: 0.0 };
    /// Those of the system's font in a size of the app's own, which are as far
    /// apart as they are high.
    pub fn of_system(size: f64) -> Self {
        let pitch = 1.193359375 * size;
        Lines {
            size,
            height: (pitch * 3.0 - 1e-6).ceil() / 3.0,
            pitch,
            base: (0.9521484375 * size * 3.0).round() / 3.0,
            above: 0.367 * size,
            below: 0.615 * size,
        }
    }
    /// The same drawn larger or smaller.
    pub fn resized(self, factor: f64) -> Self {
        let Lines { size, height, pitch, base, above, below } = self;
        Lines { size: size * factor, height: height * factor, pitch: pitch * factor, base: base * factor, above: above * factor, below: below * factor }
    }
    /// What a stack leaves between a text and one like this below it, for the
    /// lines of both to be as far apart as those of one text.
    pub fn above_text(self) -> f64 {
        if self.pitch > self.height || self.height == 0.0 { self.pitch - self.height + 1.0 / 3.0 } else { 0.0 }
    }
}
/// The text sizes of a style, from the smallest to the largest.
pub(crate) type Sizes = [Lines; 12];

/// From the size and the rest in pixels.
const fn lines(all: [(u8, u8, f64, u8, u8, u8); 12]) -> Sizes {
    let mut out = [Lines::OF_THE_FONT; 12];
    let mut i = 0;
    while i < 12 {
        let (size, height, pitch, base, above, below) = all[i];
        out[i] = Lines {
            size: size as f64,
            height: height as f64 / 3.0,
            pitch: pitch / 3.0,
            base: base as f64 / 3.0,
            above: above as f64 / 3.0,
            below: below as f64 / 3.0,
        };
        i += 1;
    }
    out
}

pub(crate) static LARGE_TITLE: Sizes = lines([
    (31, 117, 119.6, 88, 41, 64),
    (32, 121, 122.7, 91, 43, 66),
    (33, 124, 125.9, 94, 44, 68),
    (34, 128, 129.0, 97, 45, 69),
    (36, 136, 135.3, 102, 48, 74),
    (38, 143, 144.8, 108, 50, 78),
    (40, 151, 151.0, 114, 53, 82),
    (44, 166, 163.6, 125, 58, 90),
    (48, 181, 179.3, 136, 63, 98),
    (52, 196, 191.9, 147, 68, 106),
    (56, 211, 207.6, 159, 74, 114),
    (60, 226, 220.2, 170, 78, 122),
]);
pub(crate) static TITLE: Sizes = lines([
    (25, 101, 103.9, 76, 36, 59),
    (26, 105, 107.3, 79, 37, 61),
    (27, 109, 110.6, 82, 38, 63),
    (28, 113, 114.0, 85, 40, 66),
    (30, 121, 120.7, 91, 43, 70),
    (32, 128, 127.5, 97, 45, 74),
    (34, 137, 137.4, 103, 48, 79),
    (38, 153, 154.2, 115, 54, 88),
    (43, 172, 171.0, 130, 60, 100),
    (48, 192, 191.2, 145, 67, 111),
    (53, 212, 204.5, 160, 74, 122),
    (58, 232, 228.0, 175, 81, 134),
]);
pub(crate) static TITLE2: Sizes = lines([
    (19, 74, 77.1, 55, 26, 42),
    (20, 77, 80.4, 58, 27, 43),
    (21, 81, 83.6, 61, 29, 46),
    (22, 85, 90.0, 64, 30, 48),
    (24, 93, 96.4, 70, 33, 52),
    (26, 100, 102.9, 76, 35, 55),
    (28, 108, 109.3, 81, 38, 60),
    (34, 131, 131.8, 99, 46, 73),
    (39, 150, 151.1, 113, 52, 83),
    (44, 169, 167.2, 127, 59, 93),
    (50, 192, 189.7, 145, 67, 106),
    (56, 215, 212.2, 162, 75, 119),
]);
pub(crate) static TITLE3: Sizes = lines([
    (17, 67, 71.2, 50, 24, 38),
    (18, 70, 74.6, 53, 25, 39),
    (19, 74, 77.8, 56, 27, 42),
    (20, 78, 81.0, 59, 27, 44),
    (22, 86, 90.7, 65, 30, 48),
    (24, 94, 97.2, 70, 33, 53),
    (26, 101, 103.7, 76, 36, 57),
    (31, 121, 123.1, 91, 43, 68),
    (37, 144, 142.5, 108, 50, 80),
    (43, 167, 165.2, 126, 58, 93),
    (49, 190, 187.9, 143, 66, 105),
    (55, 213, 210.6, 161, 74, 119),
]);
pub(crate) static BODY: Sizes = lines([
    (14, 56, 62.2, 42, 20, 32),
    (15, 60, 65.4, 45, 21, 34),
    (16, 64, 68.7, 48, 23, 37),
    (17, 67, 72.0, 51, 24, 38),
    (19, 75, 78.6, 56, 27, 43),
    (21, 83, 85.1, 62, 30, 47),
    (23, 91, 94.9, 68, 33, 52),
    (28, 110, 111.3, 83, 38, 62),
    (33, 130, 130.9, 98, 45, 73),
    (40, 157, 157.1, 118, 55, 88),
    (47, 184, 183.3, 139, 64, 104),
    (53, 207, 202.9, 156, 72, 116),
]);
pub(crate) static CALLOUT: Sizes = lines([
    (13, 52, 59.2, 39, 19, 31),
    (14, 56, 62.4, 42, 20, 32),
    (15, 60, 65.7, 45, 21, 34),
    (16, 64, 69.0, 48, 23, 37),
    (18, 72, 75.5, 54, 26, 41),
    (20, 79, 82.2, 60, 28, 45),
    (22, 87, 92.0, 66, 31, 50),
    (26, 103, 105.1, 77, 36, 59),
    (32, 126, 128.2, 95, 44, 72),
    (38, 150, 151.1, 113, 52, 84),
    (44, 173, 170.8, 130, 61, 98),
    (51, 200, 197.2, 151, 69, 112),
]);
pub(crate) static SUBHEADLINE: Sizes = lines([
    (12, 48, 52.8, 36, 17, 28),
    (13, 52, 59.4, 39, 19, 31),
    (14, 56, 62.7, 42, 20, 33),
    (15, 60, 66.0, 45, 21, 34),
    (17, 68, 72.6, 51, 24, 39),
    (19, 76, 79.2, 57, 27, 44),
    (21, 83, 85.8, 63, 30, 48),
    (25, 99, 102.3, 75, 35, 56),
    (30, 119, 118.8, 89, 41, 67),
    (36, 142, 141.9, 107, 50, 81),
    (42, 166, 165.0, 125, 58, 94),
    (49, 193, 191.4, 146, 68, 110),
]);
pub(crate) static FOOTNOTE: Sizes = lines([
    (12, 49, 53.3, 37, 17, 28),
    (12, 49, 53.3, 37, 17, 28),
    (12, 49, 53.3, 37, 17, 28),
    (13, 53, 60.0, 40, 19, 32),
    (15, 61, 66.7, 46, 22, 36),
    (17, 69, 73.3, 52, 24, 40),
    (19, 77, 80.0, 57, 27, 44),
    (23, 93, 96.6, 70, 33, 54),
    (27, 108, 110.0, 81, 38, 62),
    (33, 132, 133.3, 99, 47, 76),
    (38, 152, 153.3, 114, 53, 88),
    (44, 175, 173.4, 132, 61, 100),
]);
pub(crate) static CAPTION: Sizes = lines([
    (11, 45, 43.9, 33, 16, 27),
    (11, 45, 43.9, 33, 16, 27),
    (11, 45, 43.9, 33, 16, 27),
    (12, 49, 54.0, 37, 17, 29),
    (14, 58, 64.1, 43, 20, 34),
    (16, 66, 70.8, 49, 23, 39),
    (18, 74, 77.6, 55, 26, 44),
    (22, 89, 91.2, 67, 31, 52),
    (26, 106, 108.0, 79, 37, 62),
    (32, 130, 131.6, 98, 45, 75),
    (37, 149, 148.5, 113, 52, 86),
    (43, 174, 172.1, 131, 61, 101),
]);
pub(crate) static CAPTION2: Sizes = lines([
    (11, 46, 45.0, 34, 17, 28),
    (11, 46, 45.0, 34, 17, 28),
    (11, 46, 45.0, 34, 17, 28),
    (11, 46, 45.0, 34, 17, 28),
    (13, 55, 62.3, 41, 20, 34),
    (15, 63, 69.3, 48, 23, 39),
    (17, 72, 76.1, 54, 26, 44),
    (20, 84, 86.5, 63, 30, 50),
    (24, 100, 100.4, 75, 35, 59),
    (29, 120, 121.2, 91, 42, 71),
    (34, 141, 141.9, 106, 50, 84),
    (40, 166, 166.1, 125, 58, 98),
]);
