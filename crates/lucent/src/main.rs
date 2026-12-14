use lucent_core::{APP_NAME, APP_VERSION};
use lucent_platform::{
    current_platform,
    current_session,
    desktop_environment,
};
use lucent_ui::LucentUI;

fn main() {
    let ui = LucentUI::new();

    println!("{} v{}", APP_NAME, APP_VERSION);
    println!("------------------------------");
    println!("Platform: {:?}", current_platform());
    println!("Session: {:?}", current_session());
    println!("Desktop: {}", desktop_environment());
    println!("Window width: {}", ui.config.width);
    println!("Window visible: {}", ui.state.visible);
    println!("------------------------------");
    println!("Lucent initialized successfully.");
}