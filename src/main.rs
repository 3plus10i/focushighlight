#![windows_subsystem = "windows"]
mod animation;
mod config;
mod panel;
mod raster;
mod trigger;
mod win;

fn main() {
    if let Err(e) = win::run() {
        win::error(&e.to_string());
    }
}
