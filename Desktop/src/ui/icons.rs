//! Monochrome vectors in a 16-point coordinate space.
use rune::Icon;

macro_rules! outline {
    ($name:ident, $body:literal) => {
        pub static $name: Icon = Icon {
            name: stringify!($name), view: 16.,
            body: concat!(r#"<g fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round">"#, $body, "</g>"),
        };
    };
}
macro_rules! solid {
    ($name:ident, $path:literal) => {
        pub static $name: Icon = Icon {
            name: stringify!($name),
            view: 16.,
            body: concat!(
                r#"<path fill="currentColor" fill-rule="evenodd" d=""#,
                $path,
                r#""/>"#
            ),
        };
    };
}

outline!(BACK, r#"<path d="M10.5 2 4.5 8l6 6"/>"#);
outline!(FORWARD, r#"<path d="M5.5 2L11.5 8 5.5 14"/>"#);
outline!(DOWN, r#"<path d="m3 6 5 5 5-5"/>"#);
outline!(
    HOME,
    r#"<path d="M1.5 6.5 8 1.4l6.5 5.1v8.1h-4.3V9.5H5.8v5.1H1.5Z"/>"#
);
solid!(HOME_FILLED, "M.9 6.3 8 .7l7.1 5.6V15h-5.3V9.7H6.2V15H.9Z");
outline!(
    SEARCH,
    r#"<circle cx="6.75" cy="6.75" r="5.5"/><path d="M10.7 10.7 15 15"/>"#
);
outline!(CLOSE, r#"<path d="m2 2 12 12M14 2 2 14"/>"#);
outline!(
    CLOCK,
    r#"<circle cx="8" cy="8" r="6.6"/><path d="M8 3.9v4.3h-3"/>"#
);
outline!(
    SHUFFLE,
    r#"<path d="M1 4h1c5 0 7 8 11 8h2M1 12h1c1.5 0 2.8-1.1 4-2.4M10 6.5C11.2 5 12 4 13.5 4H15m-2.1-2.2L15 4l-2.1 2.2M13 9.9l2 2.1-2 2.1"/>"#
);
outline!(
    REPEAT,
    r#"<path d="M11 1.3 13 3.2 11 5.1M13 3.2H5.2A4.2 4.2 0 0 0 1 7.4v1M5 14.7l-2-1.9 2-1.9m-2 1.9h7.8A4.2 4.2 0 0 0 15 8.6v-1"/>"#
);
solid!(PLAY, "M3 1 15 8 3 15Z");
solid!(PAUSE, "M3 1h3v14H3ZM10 1h3v14h-3Z");
solid!(NEXT, "M1 1l10 7-10 7ZM12 1h3v14h-3Z");
solid!(PREVIOUS, "M15 1 5 8l10 7ZM1 1h3v14H1Z");
solid!(
    QUEUE,
    "M3.5 1h9a2.5 2.5 0 0 1 0 5h-9a2.5 2.5 0 0 1 0-5Zm0 1.5a1 1 0 0 0 0 2h9a1 1 0 0 0 0-2ZM1 9h14v1.5H1ZM1 13.5h14V15H1Z"
);
outline!(
    SPEAKER,
    r#"<path d="M1 6h3l4-4v12l-4-4H1zM10.8 5a4.3 4.3 0 0 1 0 6M13 2.7a7.3 7.3 0 0 1 0 10.6"/>"#
);
outline!(
    DEVICES,
    r#"<rect x="7" y="1.5" width="7.7" height="13" rx="1"/><circle cx="10.9" cy="10" r="2.2"/><path d="M11 4h.1M4 2.8H1.4v8.3H4M1 14h3"/>"#
);
outline!(
    COMPUTER,
    r#"<rect x="1.3" y="2.4" width="13.4" height="9" rx="1"/><path d="M5 14h6M8 11.4V14"/>"#
);
outline!(
    PHONE,
    r#"<rect x="4" y="1" width="8" height="14" rx="1.5"/><path d="M7.8 12.2h.4"/>"#
);
outline!(FOLDER, r#"<path d="M1 3h5l1.6 2H15v8.2H1z"/>"#);
outline!(
    LIBRARY,
    r#"<path d="M2 1.6v12.8M5.5 1.6v12.8M9 2.4 14 14"/>"#
);
solid!(UP, "M2 11 8 4l6 7Z");
solid!(DESC, "M2 5 8 12l6-7Z");
outline!(CHECK, r#"<path d="M2 8.5 6 12l8-8"/>"#);
