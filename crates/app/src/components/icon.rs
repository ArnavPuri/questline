//! The app's own icons and badges, embedded as SVG.

use dioxus::prelude::*;

macro_rules! svgs {
    ($(#[$doc:meta])* $name:ident { $($variant:ident => $file:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            fn svg(self) -> &'static str {
                match self {
                    $(Self::$variant => include_str!(concat!("../../assets/icons/", $file, ".svg"))),+
                }
            }
        }
    };
}

svgs! {
    /// Small pictures next to text. The single-colour ones take the colour of
    /// the text around them.
    Glyph {
        Bolt => "bolt",
        Book => "book",
        Check => "check",
        Compass => "compass",
        Cross => "cross",
        External => "external",
        Flag => "flag",
        Flame => "flame",
        Freeze => "freeze",
        Gear => "gear",
        Lock => "lock",
        Plus => "plus",
        Skip => "skip",
        Sparkle => "sparkle",
        Star => "star",
        Target => "target",
    }
}

svgs! {
    /// Large medals for the moments that matter.
    Medal {
        Goal => "badge-goal",
        Level => "badge-level",
        Passed => "badge-passed",
        Retry => "badge-retry",
        Streak => "badge-streak",
        Unit => "badge-unit",
    }
}

/// An icon the size of the text around it. Always decorative: the text or the
/// button's title says what it means.
#[component]
pub fn Icon(glyph: Glyph) -> Element {
    rsx! {
        span { class: "icon", aria_hidden: "true", dangerous_inner_html: glyph.svg() }
    }
}

#[component]
pub fn Badge(medal: Medal) -> Element {
    rsx! {
        div { class: "medal", aria_hidden: "true", dangerous_inner_html: medal.svg() }
    }
}
