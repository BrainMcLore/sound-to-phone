#![windows_subsystem = "windows"]
//! Sound to Phone: the phone opens a page served by this PC and plays what Windows plays.

mod app;
mod audio;
mod codec;
mod firewall;
mod i18n;
mod net;
mod server;
mod settings;
mod update;
mod widgets;
mod window;

use eframe::egui::{IconData, ViewportBuilder};

pub fn icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("bundled icon")
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == firewall::FLAG) {
        std::process::exit(firewall::apply());
    }
    update::wait_for_old(&args);
    if !window::is_first_instance() {
        window::show();
        return Ok(());
    }
    // For tests: do not listen on the network.
    let local = args.iter().any(|a| a == "--local");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size(app::SIZE)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_decorations(false)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(window::TITLE, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, local)))))
}
