use rune::{Color, Icon};

pub struct Brand {
    pub name: &'static str,
    pub keep_reported_name: bool,
    pub logo: Icon,
    dark: u32,
    light: u32,
    pale: u32,
}

const ALL: &[(&str, Brand)] = &[
    (
        "claudeAgent",
        Brand {
            name: "Claude",
            keep_reported_name: false,
            logo: Icon::svg("claude", include_str!("../assets/logos/claude.svg")),
            dark: 0xe98665,
            light: 0xaa4c2d,
            pale: 0xffc39f,
        },
    ),
    (
        "codex",
        Brand {
            name: "Codex",
            keep_reported_name: false,
            logo: Icon::svg("codex", include_str!("../assets/logos/codex.svg")),
            dark: 0x9797fe,
            light: 0x6054d5,
            pale: 0xc3bcff,
        },
    ),
    (
        "antigravity",
        Brand {
            name: "Antigravity",
            keep_reported_name: false,
            logo: Icon::svg(
                "antigravity",
                include_str!("../assets/logos/antigravity.svg"),
            ),
            dark: 0x61a3fe,
            light: 0x1665c8,
            pale: 0xc3e4ff,
        },
    ),
    (
        "cursor",
        Brand {
            name: "Grok Build",
            keep_reported_name: true,
            logo: Icon::svg("grok-build", include_str!("../assets/logos/grok-build.svg")),
            dark: 0xf2f2f4,
            light: 0x1b1b1d,
            pale: 0xf2f2f4,
        },
    ),
    (
        "grok",
        Brand {
            name: "Grok",
            keep_reported_name: true,
            logo: Icon::svg("grok", include_str!("../assets/logos/grok.svg")),
            dark: 0xf2f2f4,
            light: 0x1b1b1d,
            pale: 0xf2f2f4,
        },
    ),
    (
        "githubCopilot",
        Brand {
            name: "GitHub Copilot",
            keep_reported_name: false,
            logo: Icon::svg(
                "github-copilot",
                include_str!("../assets/logos/github-copilot.svg"),
            ),
            dark: 0xd980d6,
            light: 0x822a80,
            pale: 0xf5c4f3,
        },
    ),
    (
        "opencode",
        Brand {
            name: "OpenCode",
            keep_reported_name: false,
            logo: Icon::svg("opencode", include_str!("../assets/logos/opencode.svg")),
            dark: 0x6bb0d1,
            light: 0x135470,
            pale: 0xbce2f5,
        },
    ),
    (
        "pi",
        Brand {
            name: "Pi",
            keep_reported_name: false,
            logo: Icon::svg("pi", include_str!("../assets/logos/pi.svg")),
            dark: 0x5bc0a6,
            light: 0x105b49,
            pale: 0xb2e8d9,
        },
    ),
    (
        "muse",
        Brand {
            name: "Muse Code",
            keep_reported_name: false,
            logo: Icon::svg("muse", include_str!("../assets/logos/muse.svg")),
            dark: 0x63a3ff,
            light: 0x0749b8,
            pale: 0xbad6ff,
        },
    ),
    (
        "kiro",
        Brand {
            name: "Kiro",
            keep_reported_name: false,
            logo: Icon::svg("kiro", include_str!("../assets/logos/kiro.svg")),
            dark: 0xba8bff,
            light: 0x6e28d9,
            pale: 0xdac0ff,
        },
    ),
    (
        "fx",
        Brand {
            name: "fx",
            keep_reported_name: false,
            logo: Icon::svg("fx", include_str!("../assets/logos/fx.svg")),
            dark: 0xf2f2f4,
            light: 0x1b1b1d,
            pale: 0xf2f2f4,
        },
    ),
    (
        "acpRegistry",
        Brand {
            name: "ACP Registry",
            keep_reported_name: true,
            logo: Icon::svg(
                "acp-registry",
                include_str!("../assets/logos/acp-registry.svg"),
            ),
            dark: 0xf2f2f4,
            light: 0x1b1b1d,
            pale: 0xf2f2f4,
        },
    ),
];

impl Brand {
    pub fn of(driver: &str) -> Option<&'static Self> {
        ALL.iter()
            .find_map(|(known, brand)| (*known == driver).then_some(brand))
    }

    pub fn drivers() -> impl Iterator<Item = &'static str> {
        ALL.iter().map(|(driver, _)| *driver)
    }

    pub fn color(&self, dark: bool) -> Color {
        Color::srgb(if dark { self.dark } else { self.light })
    }

    pub fn bar_color(&self, dark: bool) -> Color {
        Color::srgb(if dark { self.pale } else { self.light })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{strip, usage::Severity};
    use rune::{SvgRasterOptions, svg_rgba_with_options};

    #[test]
    fn every_t3_code_provider_has_a_brand_that_draws() {
        let readings: Vec<_> = Brand::drivers()
            .map(|driver| {
                let brand = Brand::of(driver).unwrap_or_else(|| panic!("missing brand: {driver}"));
                assert!(brand.logo.body.starts_with("<svg "));
                let (w, h, pixels) =
                    svg_rgba_with_options(brand.logo.body.as_bytes(), &SvgRasterOptions::new(32))
                        .unwrap();
                assert!(w > 0 && h > 0 && pixels.iter().any(|&channel| channel > 0));
                strip::Reading {
                    title: brand.name,
                    brand: Some(brand),
                    left: 64,
                    severity: Severity::Fine,
                    dim: false,
                }
            })
            .collect();
        strip::icons(&readings, true).unwrap();
    }
}
