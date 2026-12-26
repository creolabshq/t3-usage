use rune::{Color, Icon};

pub struct Brand {
    pub name: &'static str,
    pub logo: Icon,
    pub bar: u32,
    dark: u32,
    light: u32,
}

static CLAUDE: Brand = Brand {
    name: "Claude",
    logo: Icon::svg("claude", include_str!("../assets/logos/claude.svg")),
    bar: 0xb95a3a,
    dark: 0xe98665,
    light: 0xaa4c2d,
};

static CODEX: Brand = Brand {
    name: "Codex",
    logo: Icon::svg("codex", include_str!("../assets/logos/codex.svg")),
    bar: 0x6d64e6,
    dark: 0x9797fe,
    light: 0x6054d5,
};

static ANTIGRAVITY: Brand = Brand {
    name: "Antigravity",
    logo: Icon::svg(
        "antigravity",
        include_str!("../assets/logos/antigravity.svg"),
    ),
    bar: 0x2874d9,
    dark: 0x61a3fe,
    light: 0x1665c8,
};

impl Brand {
    pub fn of(driver: &str) -> Option<&'static Self> {
        match driver {
            "claudeAgent" => Some(&CLAUDE),
            "codex" => Some(&CODEX),
            "antigravity" => Some(&ANTIGRAVITY),
            _ => None,
        }
    }

    pub fn color(&self, dark: bool) -> Color {
        Color::srgb(if dark { self.dark } else { self.light })
    }
}
