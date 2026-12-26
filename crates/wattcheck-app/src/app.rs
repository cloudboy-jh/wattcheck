use crate::view::{self, AppState, WINDOW_SIZE};
use rune::{App, AppSpec, Tx};
use std::io;

pub fn run_ui(demo: bool) -> io::Result<()> {
    let spec = AppSpec {
        families: rune_theme_opencode::FAMILIES,
        fonts: rune_theme_opencode::FONTS,
        poll: Some(|state: &mut AppState, _dt: f64, _tx: &mut Tx| {
            state.poll_elapsed += std::time::Duration::from_millis(16);
            if state.poll_elapsed >= std::time::Duration::from_millis(1500) {
                state.poll_elapsed = std::time::Duration::ZERO;
                state.refresh_now();
            }
            false
        }),
        ..AppSpec::without_init("wattcheck", WINDOW_SIZE, view::view)
    };

    App::new_with(spec, move || {
        let mut state = AppState::new(demo);
        state.refresh_now();
        state
    })
    .standard_menus()
    .srgb_blend(true)
    .run();
    Ok(())
}