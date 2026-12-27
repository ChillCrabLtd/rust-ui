//! Films, with the names of AVKit for SwiftUI.
//!
//! ```ignore
//! #[state_object(AVPlayer("https://example.com/film.mp4"))]
//! player: AVPlayer,
//!
//! VideoPlayer(player: self.player.clone()).aspectRatio(16.0 / 9.0, contentMode: .fit)
//! Button(if self.player.is_playing.get() { "Pause" } else { "Play" }) { self.player.toggle() }
//! ```
//!
//! Films come as files, such as MP4, or as streams (HLS). Android's own player only
//! knows streams whose parts are MPEG-2 transport streams (`.ts`).

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "android")]
use android as system;
#[cfg(target_os = "ios")]
use ios as system;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use rustui::prelude::*;
use rustui::state::StateObject;
use rustui::view::Place;

mod model {
    use super::system;
    /// Plays a film or a sound, on screen or not. Copies are the same player.
    #[rustui::observable]
    pub struct AVPlayer {
        /// Whether it is going, or about to once enough is loaded.
        pub is_playing: bool,
        #[observation_ignored]
        pub(crate) system: system::Player,
    }
}
/// Plays a film or a sound.
pub type AVPlayer = model::AVPlayer;
/// Loads from an address, or from a file if there is no `://` in it.
#[allow(non_snake_case)]
pub fn AVPlayer(url: impl AsRef<str>) -> AVPlayer {
    let player = model::AVPlayer(false, system::Player::new(url.as_ref()));
    player.system.watch(&player.is_playing);
    player
}
impl model::AVPlayer {
    pub fn play(&self) {
        self.system.play();
    }
    pub fn pause(&self) {
        self.system.pause();
    }
    pub fn toggle(&self) {
        if self.is_playing.get() { self.pause() } else { self.play() }
    }
    /// Goes on from this many seconds after the start.
    pub fn seek(&self, seconds: f64) {
        self.system.seek(seconds);
    }
    /// How many seconds have been played. Read it again when it is needed.
    pub fn current_time(&self) -> f64 {
        self.system.current_time()
    }
    /// How long it is, once that is known.
    pub fn duration(&self) -> Option<f64> {
        self.system.duration()
    }
    pub fn set_muted(&self, muted: bool) {
        self.system.set_muted(muted);
    }
}

/// What a [`struct@VideoPlayer`] can be made with.
pub trait IntoPlayer {
    /// The player.
    fn into_player(self) -> AVPlayer;
}
impl IntoPlayer for AVPlayer {
    /// The player.
    fn into_player(self) -> AVPlayer {
        self
    }
}
impl IntoPlayer for StateObject<AVPlayer> {
    /// The player.
    fn into_player(self) -> AVPlayer {
        (*self).clone()
    }
}

/// Shows a player with the system's controls.
#[derive(Clone)]
pub struct VideoPlayer {
    #[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
    player: AVPlayer,
}
/// In `ui!`: `VideoPlayer(player: self.player.clone())`, or with the address of a film.
#[allow(non_snake_case)]
pub fn VideoPlayer(player: impl IntoPlayer) -> VideoPlayer {
    VideoPlayer { player: player.into_player() }
}
#[doc(hidden)]
pub struct VideoPlayerLabels {
    pub player: Place<0>,
}
impl rustui::view::Labelled for VideoPlayer {
    type Labels = VideoPlayerLabels;
}
impl rustui::view::Dynamic for VideoPlayer {}
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[view]
impl UIViewControllerRepresentable for VideoPlayer {}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod system {
    //! Where there is no player yet.
    use rustui::state::Observed;

    pub struct Player;
    impl Player {
        pub fn new(_: &str) -> Self {
            Player
        }
        pub fn watch(&self, _: &Observed<bool>) {}
        pub fn play(&self) {
            eprintln!("rustui: films are not available on this platform yet");
        }
        pub fn pause(&self) {}
        pub fn seek(&self, _: f64) {}
        pub fn current_time(&self) -> f64 {
            0.0
        }
        pub fn duration(&self) -> Option<f64> {
            None
        }
        pub fn set_muted(&self, _: bool) {}
    }
}
