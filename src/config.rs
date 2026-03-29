use ratatui::style::Color;

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub layout: LayoutConfig,
    pub theme: Theme,
    #[allow(dead_code)]
    pub debug: DebugConfig,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DebugConfig {
    /// Command to launch the DAP-compatible debug adapter.
    /// Defaults to the `JJED_JAVA_DAP_CMD` environment variable.
    pub adapter_cmd: Option<String>,
    /// Optional arguments for the debug adapter command.
    /// Defaults to the `JJED_JAVA_DAP_ARGS` environment variable.
    pub adapter_args: Vec<String>,
}

impl Default for DebugConfig {
    fn default() -> Self {
        let adapter_cmd = std::env::var("JJED_JAVA_DAP_CMD").ok();
        let adapter_args = std::env::var("JJED_JAVA_DAP_ARGS")
            .ok()
            .map(|s| s.split_whitespace().map(|a| a.to_string()).collect())
            .unwrap_or_default();
        Self {
            adapter_cmd,
            adapter_args,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LayoutConfig {
    pub sidebar_width: u16,
    pub panel_height: u16,
    pub dropdown_width: u16,
    pub scroll_margin: usize,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            sidebar_width: 24,
            panel_height: 10,
            dropdown_width: 32,
            scroll_margin: 5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub chrome_bg: Color,
    pub surface_bg: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub selected_fg: Color,
    pub selected_bg: Color,
    pub active_fg: Color,
    pub active_bg: Color,
    pub warning: Color,
    pub error: Color,
    pub success: Color,
    pub editor_keyword: Color,
    pub editor_type: Color,
    pub editor_string: Color,
    pub editor_comment: Color,
    pub editor_number: Color,
    pub editor_annotation: Color,
    pub editor_modifier: Color,
    pub mode_normal: Color,
    pub mode_insert: Color,
    pub mode_visual: Color,
    pub mode_command: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            chrome_bg: Color::DarkGray,
            surface_bg: Color::Black,
            text: Color::White,
            muted: Color::DarkGray,
            accent: Color::Cyan,
            selected_fg: Color::Black,
            selected_bg: Color::Cyan,
            active_fg: Color::Black,
            active_bg: Color::White,
            warning: Color::Yellow,
            error: Color::Red,
            success: Color::Green,
            editor_keyword: Color::Magenta,
            editor_type: Color::Cyan,
            editor_string: Color::Green,
            editor_comment: Color::DarkGray,
            editor_number: Color::Yellow,
            editor_annotation: Color::Yellow,
            editor_modifier: Color::LightMagenta,
            mode_normal: Color::Green,
            mode_insert: Color::Cyan,
            mode_visual: Color::Magenta,
            mode_command: Color::Yellow,
        }
    }
}
