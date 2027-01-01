//! Toasts, notices, badges and loading states.
//!
//! Responsibility: tell the user how something went or that something is loading.

mod badge;
mod empty_state;
mod hint;
mod kind;
mod notice;
mod skeleton;
mod spinner;
mod ticker;
mod toast;

pub use badge::Badge;
pub use empty_state::EmptyState;
pub use hint::Hint;
pub use kind::FeedbackKind;
pub use notice::Notice;
pub use skeleton::{Initials, Skeleton};
pub use spinner::{Spinner, spinner};
pub use toast::ToastCard;
