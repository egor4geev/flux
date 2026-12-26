use flux_web::{Command, Document, NativePage, PageNotice};
use gpui::*;

struct Probe {
    page: NativePage,
    ready: bool,
    popup: bool,
    night: bool,
}
impl Render for Probe {
    fn render(&mut self, win: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let size = win.viewport_size();
        let w = f32::from(size.width) - 120.;
        let h = f32::from(size.height) - 130.;
        self.page
            .position([60., 70., w, h], win.scale_factor(), 14., self.ready);
        let live = self.ready;
        div()
            .size_full()
            .bg(rgb(if self.night { 0x142038 } else { 0xd5e2ff }))
            .pt(px(70.))
            .pl(px(60.))
            .child(
                div()
                    .absolute()
                    .top(px(26.))
                    .left(px(60.))
                    .text_color(rgb(0x608aff))
                    .child("Flux   /   isolated board"),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, win, _| {
                        if live {
                            win.paint_native_surface(bounds, px(14.));
                        }
                    },
                )
                .w(px(w))
                .h(px(h)),
            )
            .children(self.popup.then(|| {
                div()
                    .absolute()
                    .top(px(122.))
                    .left(px(198.))
                    .w(px(270.))
                    .h(px(120.))
                    .rounded_xl()
                    .bg(rgb(0x4c32a4))
                    .text_color(white())
                    .p_6()
                    .child("Overlay drawn by Flux")
            }))
    }
}
fn main() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    std::thread::spawn(move || {
        if server.accept().is_ok() {
            eprintln!("NETWORK ATTEMPT");
            std::process::exit(42);
        }
    });
    let html = include_str!("page.html").replace("TEST", &format!("http://{addr}"));
    Application::new().run(move |cx| {
        cx.observe_keystrokes(|event, _, _| {
            if event.keystroke.key == "k" {
                println!("GPUI typed K");
            }
        }).detach();
        let bounds = Bounds::new(point(px(45.), px(45.)), size(px(760.), px(525.)));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |win, cx| {
                let doc = Document::new(html, serde_json::json!({"n":1})).unwrap();
                let (page, rx) = NativePage::open(win, &doc).unwrap();
                cx.new(|cx: &mut Context<Probe>| {
                    cx.spawn_in(win, async move |view, cx| {
                        for i in 0..170 {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(200))
                                .await;
                            view.update_in(cx, |v, win, cx| {
                                while let Ok(event) = rx.try_recv() {
                                    match event {
                                        PageNotice::Ready => {
                                            v.ready = true;
                                            println!("controller ready")
                                        }
                                        PageNotice::Snapshot(bytes) => {
                                            println!("snapshot {} bytes", bytes.len());
                                            std::fs::write("results/web.png", bytes).unwrap()
                                        }
                                        other => println!("{other:?}"),
                                    }
                                }
                                if v.ready && (i == 33 || i == 54 || i == 72 || i == 81) {
                                    v.page.snapshot();
                                }
                                if i == 42 {
                                    v.page
                                        .send(Command::Data {
                                            data: &serde_json::json!({"n":2}),
                                        })
                                        .unwrap();
                                }
                                v.popup = (44..61).contains(&i);
                                v.night = i >= 61;
                                if i == 62 {
                                    win.set_ui_scale(1.25, cx);
                                    println!("scale {} ui {}", win.scale_factor(),win.ui_scale());
                                }
                                if (63..75).contains(&i) {
                                    win.resize(size(
                                        px(760. + (i - 63) as f32 * 10.),
                                        px(525. + (i - 63) as f32 * 5.),
                                    ));
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .detach();
                    Probe {
                        page,
                        ready: false,
                        popup: false,
                        night: false,
                    }
                })
            },
        )
        .unwrap();
    });
}
