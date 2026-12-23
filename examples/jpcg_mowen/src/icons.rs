use gpui::{Rgba, prelude::*, px, svg};

pub fn icon(path: &str, size: f32, color: Rgba) -> impl IntoElement {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="black" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg().size(px(size)).data(data.as_bytes()).text_color(color)
}

pub const TRENDING_UP: &str = "M3 17L8 12L11 15L21 4M14 4H21V11M3 21H21";

pub const SHIELD: &str = "M12 2L21 6V11Q21 18 12 22Q3 18 3 11V6Z M12 7L15 11L12 15L9 11Z";

pub const TIMELINE: &str = "M3 5H12V9H3Z M9 15H21V19H9Z M16 7H21M3 17H5M6 3V5M18 19V21";

pub const CHART: &str = "M4 20V13M10 20V9M16 20V14M22 20V5M2 9L10 4L16 9L22 2";

pub const DATABASE: &str =
    "M3 6C3 1 21 1 21 6S3 11 3 6V18C3 23 21 23 21 18V6M3 12C3 17 21 17 21 12";

pub const PENCIL: &str = "M4 15L17 2L22 7L9 20L3 21Z M14 5L19 10M13 21H21";

pub const SLIDERS: &str = "M3 7H7M13 7H21M3 17H11M17 17H21M7 7A3 3 0 1 0 13 7A3 3 0 1 0 7 7M11 17A3 3 0 1 0 17 17A3 3 0 1 0 11 17";

pub const LOGO: &str = "M2 14L12 2L22 10L12 22Z M6 15L16 5M8 18L18 8M11 20L21 10";

pub const MINIMIZE: &str = "M5 12H19";

pub const ZOOM: &str = "M5 5H19V19H5Z";

pub const FULLSCREEN: &str = "M4 10V4H10M14 4H20V10M20 14V20H14M10 20H4V14";

pub const CLOSE: &str = "M5 5L19 19M19 5L5 19";
