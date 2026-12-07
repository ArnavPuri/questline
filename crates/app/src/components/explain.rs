//! "Explain it differently": one more explanation after a wrong answer.

use dioxus::prelude::*;
use questline_core::{Explanation, Source};
use questline_llm::Planned;

use crate::components::{Glyph, Icon, InlineCode};

/// The explanation for the question on screen. Every request gets a token,
/// and an answer whose token is out of date is dropped, so a slow reply never
/// shows under the next question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExplainSlot {
    token: u64,
    asking: bool,
    result: Option<Planned<Explanation>>,
}

impl ExplainSlot {
    /// Starts a request and returns its token. The last answer stays visible
    /// until a new one arrives.
    pub fn begin(&mut self) -> u64 {
        self.token += 1;
        self.asking = true;
        self.token
    }

    pub fn finish(&mut self, token: u64, answer: Planned<Explanation>) {
        if token == self.token {
            self.asking = false;
            self.result = Some(answer);
        }
    }

    /// Forgets the answer and any request still running.
    pub fn clear(&mut self) {
        self.token += 1;
        self.asking = false;
        self.result = None;
    }

    pub fn is_asking(&self) -> bool {
        self.asking
    }

    pub fn result(&self) -> Option<&Planned<Explanation>> {
        self.result.as_ref()
    }
}

#[component]
pub fn ExplanationCard(
    answer: Planned<Explanation>,
    asking: bool,
    can_retry: bool,
    on_retry: EventHandler<()>,
) -> Element {
    let from_claude = answer.source == Source::Ai;
    rsx! {
        div { class: if from_claude { "explanation" } else { "explanation offline" },
            onmounted: move |e| async move {
                let _ = e.data().scroll_to(ScrollBehavior::Smooth).await;
            },
            div { class: "explanation-head",
                b {
                    if from_claude { Icon { glyph: Glyph::Sparkle } " Claude explains" } else { Icon { glyph: Glyph::Book } " From this lesson" }
                }
                if let Some(error) = answer.error.as_ref() {
                    span { class: "small", "{error}" }
                }
            }
            p { InlineCode { text: answer.value.text.clone() } }
            if let Some(code) = answer.value.code.as_ref() {
                pre { class: "code", code { "{code}" } }
            }
            if !from_claude {
                button { class: "link-btn", disabled: asking || !can_retry, onclick: move |_| on_retry.call(()),
                    if asking { "Asking Claude…" } else { "Retry with AI" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Planned<Explanation> {
        Planned {
            value: Explanation {
                text: text.into(),
                code: None,
            },
            source: Source::Ai,
            error: None,
        }
    }

    fn shown(slot: &ExplainSlot) -> Option<&str> {
        slot.result().map(|r| r.value.text.as_str())
    }

    #[test]
    fn answer_to_the_open_request_is_shown() {
        let mut slot = ExplainSlot::default();
        let token = slot.begin();
        assert!(slot.is_asking());
        slot.finish(token, answer("a"));
        assert_eq!((slot.is_asking(), shown(&slot)), (false, Some("a")));
    }

    #[test]
    fn late_answer_after_moving_on_is_dropped() {
        let mut slot = ExplainSlot::default();
        let token = slot.begin();
        slot.clear();
        assert!(!slot.is_asking());
        slot.finish(token, answer("late"));
        assert_eq!(shown(&slot), None);
    }

    #[test]
    fn late_answer_does_not_replace_a_newer_request() {
        let mut slot = ExplainSlot::default();
        let old = slot.begin();
        slot.clear();
        let new = slot.begin();
        slot.finish(old, answer("old"));
        assert_eq!((slot.is_asking(), shown(&slot)), (true, None));
        slot.finish(new, answer("new"));
        assert_eq!(shown(&slot), Some("new"));
    }

    #[test]
    fn retry_keeps_the_last_answer_until_the_new_one_arrives() {
        let mut slot = ExplainSlot::default();
        let first = slot.begin();
        slot.finish(first, answer("card"));
        let retry = slot.begin();
        assert_eq!((slot.is_asking(), shown(&slot)), (true, Some("card")));
        slot.finish(retry, answer("claude"));
        assert_eq!(shown(&slot), Some("claude"));
    }
}
