//! `utils`: pure work on data a script already has, quick enough to do
//! without queueing a task.
//!
//! What needs a permission is a toolset's operation, and what takes long is
//! a task; neither belongs here.

use automation_script::{Class, Function, Namespace};
use subtitle::{AssSubtitle, WebVttSubtitle};

/// The namespace `utils`.
pub fn utils() -> Namespace {
    Namespace::new(
        "utils",
        "Quick work on data the script has, without a task. The instances are plain data: edit \
         their fields with JavaScript, then `toString()`.",
    )
    .class(
        Class::new(
            "AssSubtitle",
            "An ASS subtitle file (`[V4+ Styles]`), UTF-8 or UTF-16.",
            AssSubtitle::parse,
            AssSubtitle::write,
        )
        .function(Function::new(
            "parseText",
            "An event's `text` taken apart: text, line breaks, hard spaces, override tags and \
             drawings. Comments in braces are left out.",
            "text",
            |text: String| Ok(AssSubtitle::parse_text(&text)),
        )),
    )
    .class(Class::new(
        "WebVttSubtitle",
        "A WebVTT subtitle file.",
        WebVttSubtitle::parse,
        WebVttSubtitle::write,
    ))
}
