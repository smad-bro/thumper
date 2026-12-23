//! The chooser, permitted key kinds, local artwork and web origins share one allowlist.
#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    OAuth,
    Web,
    Desktop,
    Manual,
}
pub struct App {
    pub name: &'static str,
    pub hint: &'static str,
    pub group: Group,
    pub site: Option<&'static str>,
    pub logo: Option<(&'static str, &'static [u8])>,
}

impl App {
    pub fn label(&self) -> &'static str {
        match self.name {
            "ChatGPT" => "ChatGPT & Dots",
            "Claude Duet" => "Claude & Duet",
            _ => self.name,
        }
    }
}
macro_rules! logo {
    ($file:literal) => {
        Some((
            concat!("/logos/", $file),
            include_bytes!(concat!("logos/", $file)),
        ))
    };
}
pub const APPS: &[App] = &[
    App {
        name: "ChatGPT",
        hint: "Copy URL and open Plugins",
        group: Group::OAuth,
        site: Some("https://chatgpt.com"),
        logo: logo!("chatgpt.png"),
    },
    App {
        name: "Claude Duet",
        hint: "Copy URL and open Connectors",
        group: Group::OAuth,
        site: Some("https://claude.ai"),
        logo: logo!("claude.svg"),
    },
    App {
        name: "Codex",
        hint: "Copy URL and open Settings",
        group: Group::OAuth,
        site: None,
        logo: logo!("codex.png"),
    },
    App {
        name: "Gemini",
        hint: "Copy URL and open Apps",
        group: Group::OAuth,
        site: Some("https://gemini.google.com"),
        logo: logo!("gemini.png"),
    },
    App {
        name: "Hermes Agent",
        hint: "Install directly in Hermes",
        group: Group::OAuth,
        site: None,
        logo: logo!("hermes.png"),
    },
    App {
        name: "OpenBot",
        hint: "Install directly in OpenBot",
        group: Group::OAuth,
        site: Some("https://openbot.run"),
        logo: logo!("openbot.png"),
    },
    App {
        name: "Grok Bot",
        hint: "Copy URL and open a draft",
        group: Group::OAuth,
        site: Some("https://grok.com"),
        logo: logo!("grok.svg"),
    },
    App {
        name: "Muse",
        hint: "Copy setup and open Muse",
        group: Group::Web,
        site: Some("https://muse.ai"),
        logo: logo!("muse.svg"),
    },
    App {
        name: "Claude",
        hint: "Copy URL and open Connectors",
        group: Group::Web,
        site: Some("https://claude.ai"),
        logo: logo!("claude.svg"),
    },
    App {
        name: "Mistral Vibe",
        hint: "Copy URL and open Vibe",
        group: Group::Web,
        site: Some("https://chat.mistral.ai"),
        logo: logo!("mistral.svg"),
    },
    App {
        name: "VS Code",
        hint: "Install for GitHub Copilot",
        group: Group::Desktop,
        site: None,
        logo: logo!("vscode.svg"),
    },
    App {
        name: "Cursor",
        hint: "Open MCP installation",
        group: Group::Desktop,
        site: None,
        logo: logo!("cursor.svg"),
    },
    App {
        name: "LM Studio",
        hint: "Open MCP installation",
        group: Group::Desktop,
        site: None,
        logo: logo!("lmstudio.png"),
    },
    App {
        name: "MCP",
        hint: "Server URL and bearer key",
        group: Group::Manual,
        site: None,
        logo: logo!("mcp.png"),
    },
    App {
        name: "REST",
        hint: "HTTP endpoint and bearer key",
        group: Group::Manual,
        site: None,
        logo: None,
    },
];
pub fn find(kind: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.name == kind)
}
pub fn artwork(path: &str) -> Option<(&'static str, &'static [u8])> {
    let (_, bytes) = APPS
        .iter()
        .filter_map(|app| app.logo)
        .find(|(file, _)| *file == path)?;
    Some((
        if path.ends_with(".png") {
            "image/png"
        } else {
            "image/svg+xml"
        },
        bytes,
    ))
}
