use gpui::prelude::FluentBuilder;
use gpui::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::rc::Rc;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows::{
    Win32::Foundation::{E_POINTER, HWND, RECT},
    core::HSTRING,
};

type Page = Rc<RefCell<Option<ICoreWebView2Controller>>>;

fn mount(hwnd: HWND, page: Page) -> windows::core::Result<()> {
    let ready =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
            result?;
            let env = env.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
            let created = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |result, controller| {
                    result?;
                    let controller =
                        controller.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
                    unsafe {
                        controller.SetBounds(RECT {
                            left: 60,
                            top: 70,
                            right: 690,
                            bottom: 430,
                        })?;
                        controller.SetIsVisible(true)?;
                        controller
                            .CoreWebView2()?
                            .NavigateToString(&HSTRING::from(include_str!("page.html")))?;
                    }
                    println!("WebView2 controller ready");
                    *page.borrow_mut() = Some(controller);
                    Ok(())
                },
            ));
            unsafe { env.CreateCoreWebView2Controller(hwnd, &created) }
        }));
    unsafe { CreateCoreWebView2Environment(&ready) }
}

struct TestWindow {
    page: Page,
    overlay: bool,
    dark: bool,
}
impl Render for TestWindow {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let scale = window.scale_factor();
        let width = f32::from(size.width);
        let height = f32::from(size.height);
        if let Some(page) = self.page.borrow().as_ref() {
            let bounds = RECT {
                left: (60. * scale) as i32,
                top: (70. * scale) as i32,
                right: ((width - 60.) * scale) as i32,
                bottom: ((height - 60.) * scale) as i32,
            };
            unsafe {
                page.SetBounds(bounds).unwrap();
            }
        }
        let bg = if self.dark {
            rgb(0x152039)
        } else {
            rgb(0xd5e2ff)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(70.))
                    .w_full()
                    .bg(bg)
                    .pt(px(36.))
                    .pl(px(60.))
                    .text_color(rgb(0x5287e0))
                    .child("Flux   /   gpui + WebView2"),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .w_full()
                    .child(div().w(px(60.)).h_full().bg(bg))
                    .child(div().flex_1().h_full())
                    .child(div().w(px(60.)).h_full().bg(bg)),
            )
            .child(div().h(px(60.)).w_full().bg(bg))
            .when(self.overlay, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(190.))
                        .top(px(145.))
                        .w(px(300.))
                        .h(px(150.))
                        .rounded_xl()
                        .bg(rgb(0x423e89))
                        .text_color(rgb(0xffffff))
                        .p_4()
                        .child("gpui popup over the page"),
                )
            })
    }
}
fn main() {
    eprintln!("starting gpui");
    Application::new().run(|cx| {
        eprintln!("opening window");
        let bounds = Bounds::new(point(px(45.), px(45.)), size(px(760.), px(525.)));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            |window, cx| {
                let RawWindowHandle::Win32(h) =
                    HasWindowHandle::window_handle(window).unwrap().as_raw()
                else {
                    unreachable!()
                };
                let hwnd = HWND(h.hwnd.get() as _);
                cx.new(|cx: &mut Context<TestWindow>| {
                    eprintln!("created window");
                    let page = Page::default();
                    let shared = page.clone();
                    let id = hwnd.0 as usize;
                    cx.spawn_in(window, async move |view, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_secs(2))
                            .await;
                        mount(HWND(id as _), shared).unwrap();
                        for i in 0..90 {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(200))
                                .await;
                            view.update_in(cx, |this, window, cx| {
                                this.overlay = (24..44).contains(&i);
                                this.dark = i >= 44;
                                if (44..56).contains(&i) {
                                    window.resize(size(
                                        px(760. + (i - 44) as f32 * 10.),
                                        px(525. + (i - 44) as f32 * 5.),
                                    ));
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .detach();
                    TestWindow {
                        page,
                        overlay: false,
                        dark: false,
                    }
                })
            },
        )
        .unwrap();
    });
}
