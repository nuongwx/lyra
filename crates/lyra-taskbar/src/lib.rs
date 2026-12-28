mod fit;
#[cfg(windows)]
mod win;

pub use fit::{fit, Align, Placement, Space, Wish};
#[cfg(windows)]
pub use win::{is_alive, is_light, show_menu, Error, Outline, Prober, Taskbar, Watcher};
