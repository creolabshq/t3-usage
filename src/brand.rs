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

    pub fn bar_color(&self, dark: bool) -> Color {
        Color::srgb(if dark { self.pale } else { self.light })
    }
}
