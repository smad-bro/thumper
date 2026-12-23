//! The chooser, permitted key kinds, local artwork and web origins share one allowlist.
#[derive(Clone, Copy, PartialEq)]
pub enum Group {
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
