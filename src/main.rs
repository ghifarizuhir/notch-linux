use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Label};

const APP_ID: &str = "com.notch.linux";

fn main() {
    let app = Application::builder().application_id(APP_ID).build();

    app.connect_activate(|app| {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Notch")
            .decorated(false)
            .default_width(220)
            .default_height(36)
            .build();

        let label = Label::new(Some("Notch MVP"));
        window.set_child(Some(&label));
        window.present();
    });

    app.run();
}
