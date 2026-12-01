use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::Button,
    clipboard::Clipboard,
    h_flex,
    setting::{SettingGroup, SettingItem, SettingPage},
    v_flex,
};
use gpui_kit::*;

const MCP_FLAG: &str = "--mcp-stdio";

const CLIENT_DOCS: [(&str, &str); 5] = [
    (
        "Claude Desktop",
        "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
    ),
    ("Claude Code", "https://code.claude.com/docs/en/mcp"),
    ("Codex", "https://developers.openai.com/codex/mcp"),
    ("Cursor", "https://cursor.com/docs/mcp"),
    (
        "VS Code",
        "https://code.visualstudio.com/docs/agent-customization/mcp-servers",
    ),
];

/// The running binary's own path, because a DMG or Windows install doesn't
/// put `ridgeline` on PATH; only the Homebrew cask does.
fn executable() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(str::to_owned))
        // Linux reports a binary replaced while running as "<path> (deleted)";
        // the new one sits at the original path.
        .map_or_else(
            || "ridgeline".into(),
            |p| {
                p.strip_suffix(" (deleted)")
                    .map_or_else(|| p.clone(), str::to_owned)
            },
        )
}

/// Gatekeeper runs an unnotarized app from Downloads at a random
/// App Translocation path, and a mounted DMG goes away on eject. Either path
/// would leave the MCP client pointing at a binary that's gone next launch.
fn is_temporary_location(exe: &str) -> bool {
    // A disk image mounts as /Volumes/<name>/Ridgeline.app; an app installed
    // on an external drive sits deeper and is fine.
    let on_disk_image = exe
        .strip_prefix("/Volumes/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, rest)| rest.starts_with("Ridgeline.app/"));
    exe.contains("/AppTranslocation/") || on_disk_image
}

#[derive(Clone, Copy)]
enum Shell {
    Posix,
    Windows,
}

impl Shell {
    fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }

    /// Single quotes are the only POSIX quoting that keeps `$`, backticks and
    /// `&` literal. Windows has no quoting that is literal in both PowerShell
    /// (`$`) and cmd (`%`), so double quotes cover spaces and nothing more.
    fn quote(self, arg: &str) -> String {
        match self {
            Self::Posix => format!("'{}'", arg.replace('\'', r"'\''")),
            Self::Windows => format!("\"{arg}\""),
        }
    }
}

fn cli_command(prefix: &str, exe: &str, shell: Shell) -> String {
    // PowerShell drops a bare `--` before it reaches the .ps1 shims npm
    // installs for claude and codex; a quoted one gets through.
    let separator = match shell {
        Shell::Posix => "--",
        Shell::Windows => "\"--\"",
    };
    format!(
        "{prefix} ridgeline {separator} {} {MCP_FLAG}",
        shell.quote(exe)
    )
}

/// Claude Desktop and Cursor nest servers under `mcpServers`, VS Code under
/// `servers` with an explicit transport type.
fn json_config(exe: &str, vscode: bool) -> String {
    let config: serde_json::Value = if vscode {
        serde_json::json!({
            "servers": { "ridgeline": { "type": "stdio", "command": exe, "args": [MCP_FLAG] } }
        })
    } else {
        serde_json::json!({
            "mcpServers": { "ridgeline": { "command": exe, "args": [MCP_FLAG] } }
        })
    };
    // skipcq: RS-E1015 - DeepSource reads the json! macro as producing `()`.
    serde_json::to_string_pretty(&config).unwrap_or_default()
}

fn snippet(id: &'static str, label: &'static str, value: String) -> SettingItem {
    SettingItem::render(move |_, _, cx| {
        let theme = cx.theme();
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .bg(theme.muted)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .whitespace_normal()
                            .child(value.clone()),
                    )
                    .child(Clipboard::new(id).value(value.clone()).xsmall()),
            )
    })
}

fn intro() -> SettingItem {
    SettingItem::render(|_, _, cx| {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(format!(
                "Ridgeline can run as an MCP server, so AI coding tools can list \
                 and read your pull requests. Clients start it with {MCP_FLAG}; \
                 it uses the providers and tokens configured here."
            ))
    })
}

fn docs_links() -> SettingItem {
    SettingItem::render(|_, _, _| {
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(CLIENT_DOCS.iter().map(|(name, url)| {
                let url = *url;
                Button::new(SharedString::from(format!("mcp-docs-{name}")))
                    .outline()
                    .small()
                    .icon(Icon::new(IconName::ExternalLink).size_3())
                    .label(*name)
                    .on_click(move |_, _, _| {
                        let _ = open::that(url);
                    })
            }))
    })
}

fn move_first_warning() -> SettingItem {
    SettingItem::render(|_, _, cx| {
        div().text_sm().text_color(cx.theme().warning).child(
            "Ridgeline is running from a temporary location (the disk image, or \
             a quarantined copy in Downloads). Move Ridgeline.app to Applications \
             and open it from there, so the commands below point at a path that \
             stays put.",
        )
    })
}

pub(super) fn mcp_page() -> SettingPage {
    let exe = executable();
    let shell = Shell::current();
    let mut setup = Vec::new();
    if is_temporary_location(&exe) {
        setup.push(move_first_warning());
    }
    setup.extend([
        snippet(
            "mcp-claude",
            "Claude Code",
            cli_command("claude mcp add --scope user", &exe, shell),
        ),
        snippet(
            "mcp-codex",
            "Codex",
            cli_command("codex mcp add", &exe, shell),
        ),
        snippet(
            "mcp-json",
            "Claude Desktop and Cursor (mcpServers in the config file)",
            json_config(&exe, false),
        ),
        snippet(
            "mcp-vscode",
            "VS Code (mcp.json, workspace or user)",
            json_config(&exe, true),
        ),
    ]);

    SettingPage::new("MCP")
        .icon(Icon::new(IconName::Bot))
        .groups(vec![
            SettingGroup::new().items(vec![intro()]),
            SettingGroup::new().title("Setup").items(setup),
            SettingGroup::new()
                .title("Client docs")
                .items(vec![docs_links()]),
        ])
}

#[cfg(test)]
mod tests {
    use super::{Shell, cli_command, is_temporary_location, json_config};

    #[test]
    fn posix_commands_single_quote_the_path() {
        assert_eq!(
            cli_command(
                "claude mcp add --scope user",
                "/Users/o'brien/$HOME/ridgeline",
                Shell::Posix
            ),
            r"claude mcp add --scope user ridgeline -- '/Users/o'\''brien/$HOME/ridgeline' --mcp-stdio"
        );
    }

    #[test]
    fn windows_commands_double_quote_the_path() {
        assert_eq!(
            cli_command(
                "codex mcp add",
                r"C:\Users\O'Brien\AppData\Local\Programs\Ridgeline\ridgeline.exe",
                Shell::Windows
            ),
            r#"codex mcp add ridgeline "--" "C:\Users\O'Brien\AppData\Local\Programs\Ridgeline\ridgeline.exe" --mcp-stdio"#
        );
    }

    #[test]
    fn json_configs_use_each_clients_top_level_key() {
        let exe = r"C:\Ridgeline\ridgeline.exe";
        let desktop: serde_json::Value = serde_json::from_str(&json_config(exe, false)).unwrap();
        assert_eq!(desktop["mcpServers"]["ridgeline"]["command"], exe);
        assert_eq!(desktop["mcpServers"]["ridgeline"]["args"][0], "--mcp-stdio");

        let vscode: serde_json::Value = serde_json::from_str(&json_config(exe, true)).unwrap();
        assert_eq!(vscode["servers"]["ridgeline"]["type"], "stdio");
        assert_eq!(vscode["servers"]["ridgeline"]["command"], exe);
    }

    #[test]
    fn translocated_and_dmg_paths_are_temporary() {
        assert!(is_temporary_location(
            "/private/var/folders/x/T/AppTranslocation/ABC/d/Ridgeline.app/Contents/MacOS/ridgeline"
        ));
        assert!(is_temporary_location(
            "/Volumes/Ridgeline/Ridgeline.app/Contents/MacOS/ridgeline"
        ));
        assert!(!is_temporary_location(
            "/Applications/Ridgeline.app/Contents/MacOS/ridgeline"
        ));
        assert!(!is_temporary_location(
            "/Volumes/External/Applications/Ridgeline.app/Contents/MacOS/ridgeline"
        ));
    }
}
