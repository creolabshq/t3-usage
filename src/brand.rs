use rune::{Color, Icon};

pub struct Brand {
    pub name: &'static str,
    pub logo: Icon,
    dark: u32,
    light: u32,
    pale: u32,
}

static CLAUDE: Brand = Brand {
    name: "Claude",
    logo: Icon::svg("claude", include_str!("../assets/logos/claude.svg")),
    dark: 0xe98665,
    light: 0xaa4c2d,
    pale: 0xffc39f,
};

static CODEX: Brand = Brand {
    name: "Codex",
    logo: Icon::svg("codex", include_str!("../assets/logos/codex.svg")),
    dark: 0x9797fe,
    light: 0x6054d5,
    pale: 0xc3bcff,
};

static ANTIGRAVITY: Brand = Brand {
    name: "Antigravity",
    logo: Icon::svg(
        "antigravity",
        include_str!("../assets/logos/antigravity.svg"),
    ),
    dark: 0x61a3fe,
    light: 0x1665c8,
    pale: 0xc3e4ff,
};

static GROK_BUILD: Brand = Brand {
    name: "Grok Build",
    logo: Icon::svg("grok-build", include_str!("../assets/logos/grok-build.svg")),
    dark: 0xf2f2f4,
    light: 0x1b1b1d,
    pale: 0xf2f2f4,
};

static GROK: Brand = Brand {
    name: "Grok",
    logo: Icon::svg("grok", include_str!("../assets/logos/grok.svg")),
    dark: 0xf2f2f4,
    light: 0x1b1b1d,
    pale: 0xf2f2f4,
};

static GITHUB_COPILOT: Brand = Brand {
    name: "GitHub Copilot",
    logo: Icon::svg(
        "github-copilot",
        include_str!("../assets/logos/github-copilot.svg"),
    ),
    dark: 0xd980d6,
    light: 0x993a97,
    pale: 0xf5c4f3,
};

static OPENCODE: Brand = Brand {
    name: "OpenCode",
    logo: Icon::svg("opencode", include_str!("../assets/logos/opencode.svg")),
    dark: 0x6bb0d1,
    light: 0x1c698a,
    pale: 0xbce2f5,
};

static PI: Brand = Brand {
    name: "Pi",
    logo: Icon::svg("pi", include_str!("../assets/logos/pi.svg")),
    dark: 0x5bc0a6,
    light: 0x17725c,
    pale: 0xb2e8d9,
};

static MUSE: Brand = Brand {
    name: "Muse Code",
    logo: Icon::svg("muse", include_str!("../assets/logos/muse.svg")),
    dark: 0x63a3ff,
    light: 0x0958d9,
    pale: 0xbad6ff,
};

static KIRO: Brand = Brand {
    name: "Kiro",
    logo: Icon::svg("kiro", include_str!("../assets/logos/kiro.svg")),
    dark: 0xba8bff,
    light: 0x6e28d9,
    pale: 0xdac0ff,
};

static FX: Brand = Brand {
    name: "fx",
    logo: Icon::svg("fx", include_str!("../assets/logos/fx.svg")),
    dark: 0xf2f2f4,
    light: 0x1b1b1d,
    pale: 0xf2f2f4,
};

static ACP_REGISTRY: Brand = Brand {
    name: "ACP Registry",
    logo: Icon::svg(
        "acp-registry",
        include_str!("../assets/logos/acp-registry.svg"),
    ),
    dark: 0xf2f2f4,
    light: 0x1b1b1d,
    pale: 0xf2f2f4,
};

impl Brand {
    pub fn of(driver: &str) -> Option<&'static Self> {
        match driver {
            "claudeAgent" => Some(&CLAUDE),
            "codex" => Some(&CODEX),
            "antigravity" => Some(&ANTIGRAVITY),
            "cursor" => Some(&GROK_BUILD),
            "grok" => Some(&GROK),
            "githubCopilot" => Some(&GITHUB_COPILOT),
            "opencode" => Some(&OPENCODE),
            "pi" => Some(&PI),
            "muse" => Some(&MUSE),
            "kiro" => Some(&KIRO),
            "fx" => Some(&FX),
            "acpRegistry" => Some(&ACP_REGISTRY),
            _ => None,
        }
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

    const DRIVERS: &[&str] = &[
        "claudeAgent",
        "codex",
        "antigravity",
        "cursor",
        "grok",
        "githubCopilot",
        "opencode",
        "pi",
        "muse",
        "kiro",
        "fx",
        "acpRegistry",
    ];

    #[test]
    fn every_t3_code_provider_has_a_brand_that_draws() {
        let readings: Vec<_> = DRIVERS
            .iter()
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
