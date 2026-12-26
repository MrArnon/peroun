use std::sync::{Arc, Mutex};

use peroun_lib::editor::guard::{self, GuardState};
use peroun_lib::editor::lsp_types::QUIT_EVENT;
use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri::{Listener, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

#[test]
fn holds_only_with_unsaved_editors() {
    let state = GuardState::default();
    assert!(!state.should_hold());
    state.set_dirty(2);
    assert!(state.should_hold());
    state.confirm();
    assert!(!state.should_hold());
}

#[test]
fn a_page_load_resets_the_count() {
    let state = GuardState::default();
    state.set_dirty(2);
    state.reset();
    assert!(!state.should_hold());
}

#[test]
fn a_new_count_after_confirming_still_lets_go() {
    let state = GuardState::default();
    state.set_dirty(3);
    state.confirm();
    state.set_dirty(1);
    assert!(!state.should_hold());
}

// The mock runtime only reports window events to the run loop, so the hook is called from there,
// as the app's run loop calls it. Each loop turn sleeps a second; destroying the window ends it.
fn close_main_window(count: u32) -> (Vec<&'static str>, usize) {
    let app = mock_builder()
        .manage(GuardState::default())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    app.state::<GuardState>().set_dirty(count);

    let heard = Arc::new(Mutex::new(0usize));
    let counter = Arc::clone(&heard);
    app.listen_any(QUIT_EVENT, move |_| *counter.lock().unwrap() += 1);

    WebviewWindowBuilder::new(&app, "main", WebviewUrl::App("index.html".into()))
        .build()
        .expect("mock window");

    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    app.run_return(move |handle, event| match event {
        RunEvent::Ready => {
            let window = handle.get_webview_window("main").expect("main window");
            window.close().expect("close");
        }
        RunEvent::WindowEvent { label, event, .. } => {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                log.lock().unwrap().push("close-requested");
            }
            if let Some(window) = handle.get_webview_window(&label) {
                guard::on_window_event(&window.as_ref().window(), &event);
            }
        }
        RunEvent::ExitRequested { .. } => log.lock().unwrap().push("exit-requested"),
        RunEvent::MainEventsCleared => {
            log.lock().unwrap().push("cleared");
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.destroy();
            }
        }
        _ => {}
    });

    let events = seen.lock().unwrap().clone();
    let quits = *heard.lock().unwrap();
    (events, quits)
}

#[test]
fn closing_the_window_is_held_while_unsaved() {
    let (events, quits) = close_main_window(1);
    assert_eq!(
        events.first().copied(),
        Some("close-requested"),
        "{events:?}"
    );
    assert_eq!(
        events.get(1).copied(),
        Some("cleared"),
        "the close went through: {events:?}"
    );
    assert_eq!(quits, 1, "{events:?}");

    let (events, quits) = close_main_window(0);
    assert_eq!(
        events,
        vec!["close-requested", "exit-requested"],
        "the close was held with nothing unsaved"
    );
    assert_eq!(quits, 0);
}
