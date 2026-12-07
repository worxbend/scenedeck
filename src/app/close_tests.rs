use adw::prelude::*;

/// History and session reports are transient for the shell. A stats pop-out
/// has no parent and stays a document.
#[test]
#[ignore = "requires isolated GTK; no OBS or keyring"]
fn native_transient_windows_are_not_documents() {
    crate::ui::native_test!(|| {
        let app = adw::Application::builder()
            .application_id("io.github.worxbend.scenedeck.DocumentWindowFixture")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        assert!(
            app.register(None::<&gio::Cancellable>).is_ok(),
            "fixture application did not register"
        );
        let shell = adw::ApplicationWindow::builder().application(&app).build();
        let stats = adw::Window::builder().application(&app).build();
        let history = adw::Window::builder()
            .application(&app)
            .transient_for(&shell)
            .build();
        assert!(super::document_window(shell.upcast_ref()));
        assert!(super::document_window(stats.upcast_ref()));
        assert!(!super::document_window(history.upcast_ref()));
        assert_eq!(super::document_windows(&app).len(), 2);
    });
}
