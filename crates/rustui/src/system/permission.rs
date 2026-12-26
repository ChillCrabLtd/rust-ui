//! Asking the user, in one way for everything that needs it.

/// Whether the user lets the app do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionStatus {
    /// Nobody has asked yet.
    NotDetermined,
    /// The user said no. Only Settings can change that: see
    /// [`open_settings`].
    Denied,
    /// The device does not allow it, for example because a parent said so.
    Restricted,
    Authorized,
    /// Only for some of it, or without a sound.
    Limited,
    /// This platform or device does not have it.
    Unavailable,
}
impl PermissionStatus {
    pub const NOT_DETERMINED: Self = Self::NotDetermined;
    pub const DENIED: Self = Self::Denied;
    pub const RESTRICTED: Self = Self::Restricted;
    pub const AUTHORIZED: Self = Self::Authorized;
    pub const LIMITED: Self = Self::Limited;
    pub const UNAVAILABLE: Self = Self::Unavailable;
    /// Whether the app can go ahead, perhaps with a part of it.
    pub fn is_allowed(self) -> bool {
        matches!(self, Self::Authorized | Self::Limited)
    }
}

/// Something that the user has to allow, such as [`Notifications`](super::Notifications),
/// `rustui_camera::Camera` or `rustui_location::Location`:
///
/// ```ignore
/// Button("Scan") {
///     Task::new(async move {
///         if Camera.request().await.is_allowed() { scanning.set(true) } else { denied.set(true) }
///     });
/// }
/// ```
///
/// Ask when the user does something that needs it. iOS asks them once; after that
/// `request` returns what they said.
#[allow(async_fn_in_trait)]
pub trait Permission {
    /// What the user has said so far. This never asks them.
    async fn status(&self) -> PermissionStatus;
    /// Asks the user, unless they have answered already.
    async fn request(&self) -> PermissionStatus;
}

/// Opens the page of the system's settings that is about this app.
pub fn open_settings() {
    if cfg!(target_os = "ios") {
        crate::views::OpenUrlAction::default().call("app-settings:");
    } else {
        super::missing("Opening the settings of an app is");
    }
}
