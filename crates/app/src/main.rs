//! Starts Midmari.

// Marks the program as an app with windows, so Windows opens no black console beside it. The other systems ignore this,
// and it needs nothing on the computer. A debug build keeps the console for its messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use midmari_adapters::platform;

fn main() -> Result<(), slint::PlatformError> {
    if !platform::is_only() {
        return Ok(());
    }
    let app = midmari::Controller::new(midmari::Outside::real())?;
    // The name of the file in the menu of apps, so a Linux desktop finds the icon.
    slint::set_xdg_app_id("midmari")?;
    app.run()
}
