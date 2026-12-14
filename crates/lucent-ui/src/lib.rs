use lucent_core::AppState;

pub struct WindowConfig {
    pub width: u32,
    pub collapsed_height: u32,
    pub expanded_height: u32,
    pub corner_radius: f32,
    pub opacity: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 720,
            collapsed_height: 72,
            expanded_height: 520,
            corner_radius: 22.0,
            opacity: 0.88,
        }
    }
}

#[derive(Default)]
pub struct LucentUI {
    pub state: AppState,
    pub config: WindowConfig,
}

impl LucentUI {
    pub fn new() -> Self {
        Self::default()
    }
}