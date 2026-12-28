use gpui::{Rgba, rgb, rgba};

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Rgba,
    pub sidebar: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub inset: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub faint: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub gold: Rgba,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            canvas: rgb(0x101516),
            sidebar: rgb(0x141b1c),
            surface: rgb(0x192123),
            raised: rgb(0x222e30),
            inset: rgb(0x12191b),
            border: rgb(0x2b3739),
            border_strong: rgb(0x3a494b),
            text: rgb(0xeaf2ef),
            muted: rgb(0x9cafae),
            faint: rgb(0x7e9695),
            accent: rgb(0x72dec3),
            accent_soft: rgba(0x49d8b51f),
            success: rgb(0x86d8a4),
            warning: rgb(0xe9bd72),
            danger: rgb(0xff908c),
            gold: rgb(0xe6bf82),
        }
    }

    pub fn light() -> Self {
        Self {
            canvas: rgb(0xf1f5f3),
            sidebar: rgb(0xeaf0ed),
            surface: rgb(0xffffff),
            raised: rgb(0xeaf3ef),
            inset: rgb(0xf5f8f6),
            border: rgb(0xdce6e1),
            border_strong: rgb(0xc6d6ce),
            text: rgb(0x192e29),
            muted: rgb(0x526b65),
            faint: rgb(0x687e78),
            accent: rgb(0x00755f),
            accent_soft: rgba(0x00896a17),
            success: rgb(0x147447),
            warning: rgb(0x916614),
            danger: rgb(0xb43f43),
            gold: rgb(0x93601f),
        }
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}
