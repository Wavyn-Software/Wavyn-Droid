//! The window of the app: the page (http://localhost:5210) in a WebView2 of its own instead of the browser. It lives on
//! the thread of the tray (the event loop). Closing it only closes the window: the app goes on in the tray. The links
//! that ask for another window (target="_blank", window.open) and the other protocols (mailto:...) open in the browser
//! of the system; the rest stay in the window. There is only one window
//! of the app at a time: in an update it hands over to the one of the updater, in the same place, and this one to the
//! window of the installed app (updater.rs). On top, a bar as the one of a browser (toolbar.html, a webview of its own):
//! home, back, forward and the path of the page, without the origin.

use std::cell::{Cell, OnceCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tao::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::WindowEvent;
use tao::event_loop::EventLoopWindowTarget;
use tao::platform::windows::{IconExtWindows, WindowExtWindows};
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use wry::{
    NewWindowResponse, PageLoadEvent, RGBA, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

use crate::adblock;
use crate::downloads::{self, OnDownloaded};
use crate::i18n::tr;
use crate::restart::WindowState;
use crate::server::library::apkmirror;
use crate::winsys;

/// The icon of the exe (build.rs, winresource): resource 1.
const ICON_RESOURCE: u16 = 1;
const DEFAULT_SIZE: PhysicalSize<u32> = PhysicalSize::new(1440, 900);
const MIN_SIZE: PhysicalSize<u32> = PhysicalSize::new(800, 560);
/// The bar on top of the window (logical pixels).
const TOOLBAR_HEIGHT: f64 = 40.0;
/// The background of the pages ($bg of @wavyn/core) and of the bar (toolbar.html), until they are drawn: WebView2 starts
/// in white, and the window is already on screen.
const PAGE_COLOR: RGBA = (0x08, 0x0d, 0x16, 0xff);
const TOOLBAR_COLOR: RGBA = (0x0e, 0x16, 0x23, 0xff);
const TOOLBAR_PAGE: &str = include_str!("toolbar.html");
/// In every page of the window: tells the bar where it is (also the changes of route of the app, without a load).
const NAVIGATION_SCRIPT: &str = r#"(() => {
    if (window.top !== window || window.__windowBar) return;
    window.__windowBar = true;
    const send = () => window.ipc && window.ipc.postMessage("nav:" + location.href);
    for (const name of ["pushState", "replaceState"]) {
        const original = history[name];
        history[name] = function (...args) {
            const result = original.apply(this, args);
            send();
            return result;
        };
    }
    addEventListener("popstate", send);
    addEventListener("hashchange", send);
    addEventListener("DOMContentLoaded", send);
})();"#;

/// The tooltip of a button of the bar, drawn on the page just below the bar (the bar is only as high as itself).
/// Arguments: the center of the button, the text, and the class and style of the tooltips of the app.
const TOOLTIP_SCRIPT: &str = r#"((x, text, className, style) => {
    const id = "__window-bar-tooltip";
    document.getElementById(id)?.remove();
    const tip = document.createElement("div");
    tip.id = id;
    tip.className = className;
    tip.setAttribute("style", style);
    tip.textContent = text;
    Object.assign(tip.style, { position: "fixed", top: "8px", left: "0px", zIndex: "2147483647", pointerEvents: "none" });
    if (!style.includes("font-family")) tip.style.fontFamily = getComputedStyle(document.body || document.documentElement).fontFamily;
    document.documentElement.appendChild(tip);
    const width = tip.offsetWidth;
    const left = Math.max(8, Math.min(x - width / 2, innerWidth - width - 8));
    tip.style.left = left + "px";
    tip.style.setProperty("--app-tooltip-arrow", x - left - width / 2 + "px");
})"#;
const HIDE_TOOLTIP_SCRIPT: &str = r#"document.getElementById("__window-bar-tooltip")?.remove()"#;

/// The button to download from APKMirror.
const APKMIRROR_SCRIPT: &str = include_str!("apkmirror.js");

/// A message over the page, for some seconds. The app also reads its library again (src/hooks/useLibrary.ts).
const NOTICE_SCRIPT: &str = r##"((text, error) => {
    const id = "__window-notice";
    document.getElementById(id)?.remove();
    const notice = document.createElement("div");
    notice.id = id;
    notice.setAttribute("role", error ? "alert" : "status");
    notice.textContent = text;
    Object.assign(notice.style, {
        position: "fixed", left: "50%", bottom: "24px", transform: "translateX(-50%)", zIndex: "2147483647",
        maxWidth: "min(560px, calc(100vw - 32px))", padding: "12px 18px", borderRadius: "10px",
        background: "#17171c", color: "#fff", border: `1px solid ${error ? "#ef4444" : "#22c55e"}`,
        font: "600 13px/1.4 'Segoe UI', sans-serif", boxShadow: "0 8px 30px rgba(0, 0, 0, 0.45)"
    });
    document.documentElement.appendChild(notice);
    setTimeout(() => notice.remove(), error ? 12000 : 6000);
    dispatchEvent(new Event("wavyn:library"));
})"##;

/// What the bar shows of the address (only the path in the origins of the app, without these parameters), and how its
/// tooltips look (the class and the style of the ones of the app).
pub struct Toolbar {
    pub own_origins: Vec<String>,
    pub hidden_params: Vec<String>,
    pub tooltip_class: String,
    pub tooltip_style: String,
}

/// Where and how big the window was when it was closed, to open it the same way (also the window of the updater).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

pub fn placement_file(user_data: &Path) -> PathBuf {
    user_data.join("window.json")
}

/// Where the window is and how big, as a normal one.
fn current_placement(window: &Window) -> Option<Placement> {
    let position = window.outer_position().ok()?;
    let size = window.inner_size();
    Some(Placement {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized: false,
    })
}

/// The place saved, if a screen still shows its top left corner (not one disconnected since).
pub fn saved_placement<T>(file: &Path, target: &EventLoopWindowTarget<T>) -> Option<Placement> {
    let text = std::fs::read_to_string(file).ok()?;
    let placement: Placement = serde_json::from_str(&text).ok()?;
    let (x, y) = (placement.x + 40, placement.y + 40);
    target
        .available_monitors()
        .any(|m| {
            let (p, s) = (m.position(), m.size());
            x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
        })
        .then_some(placement)
}

/// A window in that place (or of that size in the middle of the screen), hidden until it is shown.
pub fn build_window<T>(
    target: &EventLoopWindowTarget<T>,
    title: &str,
    placement: Option<Placement>,
    default_size: PhysicalSize<u32>,
) -> anyhow::Result<Window> {
    let mut builder = WindowBuilder::new()
        .with_title(title)
        .with_window_icon(icon())
        .with_min_inner_size(MIN_SIZE)
        .with_inner_size(placement.map_or(default_size, |p| {
            PhysicalSize::new(p.width.max(MIN_SIZE.width), p.height.max(MIN_SIZE.height))
        }))
        .with_maximized(placement.is_some_and(|p| p.maximized))
        .with_background_color(PAGE_COLOR)
        .with_visible(false);
    if let Some(p) = placement {
        builder = builder.with_position(PhysicalPosition::new(p.x, p.y));
    }
    let window = builder.build(target)?;
    if placement.is_none() {
        center(&window);
    }
    Ok(window)
}

struct Open {
    window: Rc<Window>,
    /// Opened minimized (show_minimized) and not restored yet: tao doesn't know that it is on screen.
    opened_minimized: Cell<bool>,
    /// The page and the bar: each one reaches the other through these (Weak in their handlers, so they are freed).
    page: Rc<OnceCell<WebView>>,
    toolbar: Rc<OnceCell<WebView>>,
}

impl Open {
    fn page(&self) -> Option<&WebView> {
        self.page.get()
    }

    /// The bar on top, the page below it, in the size of the window.
    fn layout(&self) {
        layout(&self.window, self.page.get(), self.toolbar.get());
    }
}

fn bounds(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width, height.max(0.0)).into(),
    }
}

fn layout(window: &Window, page: Option<&WebView>, toolbar: Option<&WebView>) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    if let Some(toolbar) = toolbar {
        let _ = toolbar.set_bounds(bounds(0.0, 0.0, size.width, TOOLBAR_HEIGHT));
    }
    if let Some(page) = page {
        let _ = page.set_bounds(bounds(
            0.0,
            TOOLBAR_HEIGHT,
            size.width,
            size.height - TOOLBAR_HEIGHT,
        ));
    }
}

/// Tells the bar the address of the page and whether it can go back and forward.
fn update_toolbar(page: &WebView, toolbar: &WebView, href: &str) {
    let core = page.webview();
    let (mut back, mut forward) = (Default::default(), Default::default());
    // SAFETY: plain getters of the ICoreWebView2 of this webview, on its thread
    let (back, forward) = unsafe {
        let _ = core.CanGoBack(&mut back);
        let _ = core.CanGoForward(&mut forward);
        (back.as_bool(), forward.as_bool())
    };
    let href = serde_json::to_string(href).unwrap_or_else(|_| "\"\"".into());
    let _ = toolbar.evaluate_script(&format!(
        "window.setLocation && window.setLocation({href}, {back}, {forward})"
    ));
}

/// The tooltip of a button of the bar (tooltip:<center>:<text>, tooltip:hide).
fn on_tooltip_message(page: &WebView, message: &str, toolbar: &Toolbar) {
    if message == "hide" {
        let _ = page.evaluate_script(HIDE_TOOLTIP_SCRIPT);
        return;
    }
    let Some((x, text)) = message.split_once(':') else {
        return;
    };
    let Ok(x) = x.parse::<f64>() else {
        return;
    };
    let json = |value: &str| serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into());
    let _ = page.evaluate_script(&format!(
        "{TOOLTIP_SCRIPT}({x}, {}, {}, {})",
        json(text),
        json(&toolbar.tooltip_class),
        json(&toolbar.tooltip_style)
    ));
}

/// What the bar asks: home, back, forward, reload, a path of the app (go:/path), and the focus back to the page.
fn on_toolbar_message(page: &WebView, message: &str, home: &str, own_origins: &[String]) {
    let _ = page.evaluate_script(HIDE_TOOLTIP_SCRIPT);
    match message {
        "home" => {
            let _ = page.load_url(home);
        }
        "back" => {
            let _ = page.evaluate_script("history.back()");
        }
        "forward" => {
            let _ = page.evaluate_script("history.forward()");
        }
        "reload" => {
            let _ = page.reload();
        }
        "focus" => {}
        _ => {
            let Some(path) = message.strip_prefix("go:") else {
                return;
            };
            // Only paths of the app, from the origin of the page (or the main one if it is out of the app)
            let current = page.url().ok().and_then(|u| reqwest::Url::parse(&u).ok());
            let base = current
                .filter(|u| own_origins.contains(&u.origin().ascii_serialization()))
                .or_else(|| reqwest::Url::parse(home).ok());
            let target = base
                .and_then(|base| base.join(path).ok())
                .filter(|target| own_origins.contains(&target.origin().ascii_serialization()));
            if let Some(target) = target {
                let _ = page.load_url(target.as_str());
            }
        }
    }
    let _ = page.focus();
}

pub struct AppWindow {
    title: String,
    home: String,
    toolbar: Rc<Toolbar>,
    downloaded: Rc<OnDownloaded>,
    /// The folder of the blocker of advertising, once it is known.
    ad_blocker: Option<PathBuf>,
    placement_file: PathBuf,
    context: WebContext,
    open: Option<Open>,
    /// The last place of the window when it was neither minimized nor maximized.
    restored: Option<Placement>,
}

pub fn icon() -> Option<Icon> {
    Icon::from_resource(ICON_RESOURCE, None).ok()
}

/// Whether a page may load in the window: the web (http, https) and what the pages make themselves (blob:, data:...).
fn stays_in_window(url: &str) -> bool {
    let scheme = url.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
    matches!(
        scheme.as_deref(),
        Some("http" | "https" | "about" | "blob" | "data")
    )
}

/// What the page opens out of the window goes to the browser (or the app of its protocol).
fn open_outside(url: &str) {
    if url.is_empty() || url == "about:blank" {
        return;
    }
    if let Err(e) = winsys::open_url(url) {
        tracing::warn!("{e}");
    }
}

/// With extensions (adblock.rs). All the ones that share their data must be created alike, or WebView2 fails.
fn new_webview(context: &mut WebContext) -> WebViewBuilder<'_> {
    WebViewBuilder::new_with_web_context(context).with_browser_extensions_enabled(true)
}

/// A webview with the links out of the window sent to the browser.
pub fn webview_builder<'a>(context: &'a mut WebContext, url: &str) -> WebViewBuilder<'a> {
    new_webview(context)
        .with_url(url)
        .with_background_color(PAGE_COLOR)
        .with_new_window_req_handler(|url, _| {
            open_outside(&url);
            NewWindowResponse::Deny
        })
        .with_navigation_handler(|url| {
            if stays_in_window(&url) {
                return true;
            }
            open_outside(&url);
            false
        })
}

/// Leaves a mark (an empty file) saying that a window is on screen (updater.rs).
pub fn mark_shown(mark: &Path) {
    if let Err(e) = std::fs::write(mark, "") {
        tracing::warn!("No se pudo marcar la ventana como abierta: {e}");
    }
}

/// For with_on_page_load_handler: runs once, when the first page has loaded.
pub fn on_first_load(callback: impl Fn() + 'static) -> impl Fn(PageLoadEvent, String) + 'static {
    let done = Cell::new(false);
    move |event, _| {
        if matches!(event, PageLoadEvent::Finished) && !done.replace(true) {
            callback();
        }
    }
}

/// The data of the webview (cookies, localStorage), kept between windows and versions.
pub fn web_context(user_data: &Path) -> WebContext {
    WebContext::new(Some(user_data.join("WebView2")))
}

/// Puts a hidden window in the taskbar, without showing it before nor taking the focus. Restoring it, it is maximized if
/// it was before.
fn show_minimized(window: &Window) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, SW_SHOWMINIMIZED, SetWindowPlacement, WINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED,
    };
    let hwnd = HWND(window.hwnd() as *mut _);
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: the window is alive, on its thread, and the structure has its length
    let result = unsafe {
        GetWindowPlacement(hwnd, &mut placement).and_then(|()| {
            placement.showCmd = SW_SHOWMINIMIZED.0 as u32;
            if window.is_maximized() {
                placement.flags |= WPF_RESTORETOMAXIMIZED;
            }
            SetWindowPlacement(hwnd, &placement)
        })
    };
    if let Err(e) = result {
        tracing::warn!("No se pudo abrir la ventana minimizada: {e}");
        bring_to_front(window);
    }
}

/// Whether Windows has the window maximized, or will when it is restored. tao forgets it when minimizing it, and when
/// maximizing it, it only knows after the window has moved.
fn is_maximized(window: &Window) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, IsIconic, IsZoomed, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    };
    let hwnd = HWND(window.hwnd() as *mut _);
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: the window is alive, and the structure has its length
    unsafe {
        if !IsIconic(hwnd).as_bool() {
            return IsZoomed(hwnd).as_bool();
        }
        GetWindowPlacement(hwnd, &mut placement).is_ok()
            && placement.flags.contains(WPF_RESTORETOMAXIMIZED)
    }
}

fn bring_to_front(window: &Window) {
    if window.is_minimized() {
        window.set_minimized(false);
    }
    window.set_visible(true);
    window.set_focus();
}

impl AppWindow {
    pub fn new(
        title: &str,
        home: &str,
        user_data: &Path,
        toolbar: Toolbar,
        downloaded: Rc<OnDownloaded>,
    ) -> Self {
        Self {
            title: title.to_string(),
            home: home.to_string(),
            toolbar: Rc::new(toolbar),
            downloaded,
            ad_blocker: None,
            placement_file: placement_file(user_data),
            context: web_context(user_data),
            open: None,
            restored: None,
        }
    }

    /// Shows the window (creating it, on the main page, if it is closed). With a URL it also goes there. With a mark
    /// (after an update), a new window stays hidden until its page has loaded, and then the mark is left: the window
    /// of the updater, in its place until then, closes.
    pub fn show<T>(
        &mut self,
        target: &EventLoopWindowTarget<T>,
        url: Option<&str>,
        mark: Option<PathBuf>,
    ) {
        if let Some(open) = &self.open {
            if let (Some(url), Some(page)) = (url, open.page())
                && let Err(e) = page.load_url(url)
            {
                tracing::warn!("No se pudo abrir {url} en la ventana: {e}");
            }
            bring_to_front(&open.window);
            if let Some(page) = open.page() {
                let _ = page.focus();
            }
            if let Some(mark) = &mark {
                mark_shown(mark);
            }
            return;
        }
        let url = url.unwrap_or(&self.home).to_string();
        match self.create(target, &url, mark.clone(), false) {
            Ok(open) => self.open = Some(open),
            Err(e) => {
                tracing::error!("No se pudo abrir la ventana: {e}");
                if let Some(mark) = mark {
                    mark_shown(&mark);
                }
                // Without WebView2 (or if it fails) the page is still there, in the browser
                winsys::open_in_browser(&url);
            }
        }
    }

    /// The window as it was before restarting the app.
    pub fn reopen<T>(
        &mut self,
        target: &EventLoopWindowTarget<T>,
        url: Option<&str>,
        minimized: bool,
    ) {
        if !minimized || self.open.is_some() {
            self.show(target, url, None);
            return;
        }
        let url = url.unwrap_or(&self.home).to_string();
        match self.create(target, &url, None, true) {
            Ok(open) => self.open = Some(open),
            Err(e) => tracing::error!("No se pudo abrir la ventana: {e}"),
        }
    }

    /// How the window is now, and its page (only the ones of the app), to open it the same way after restarting.
    pub fn state(&self) -> WindowState {
        let Some(open) = &self.open else {
            return WindowState::Closed;
        };
        let url = open.page().and_then(|page| page.url().ok()).filter(|url| {
            reqwest::Url::parse(url).is_ok_and(|url| {
                self.toolbar
                    .own_origins
                    .contains(&url.origin().ascii_serialization())
            })
        });
        if open.window.is_minimized() {
            WindowState::Minimized(url)
        } else {
            WindowState::Open(url)
        }
    }

    fn create<T>(
        &mut self,
        target: &EventLoopWindowTarget<T>,
        url: &str,
        mark: Option<PathBuf>,
        minimized: bool,
    ) -> anyhow::Result<Open> {
        let placement = saved_placement(&self.placement_file, target);
        let window = Rc::new(build_window(target, &self.title, placement, DEFAULT_SIZE)?);
        let page_cell: Rc<OnceCell<WebView>> = Rc::new(OnceCell::new());
        let toolbar_cell: Rc<OnceCell<WebView>> = Rc::new(OnceCell::new());
        let (page_ref, toolbar_ref) = (Rc::downgrade(&page_cell), Rc::downgrade(&toolbar_cell));

        // The page tells the bar where it is
        let to_toolbar = toolbar_ref.clone();
        let from_page = page_ref.clone();
        let opener = page_ref.clone();
        let mut builder = webview_builder(&mut self.context, url)
            .with_initialization_script(NAVIGATION_SCRIPT)
            .with_initialization_script(
                APKMIRROR_SCRIPT.replace(
                    "__TEXTS__",
                    &serde_json::json!({
                        "none": tr!("droid.desktop.store.none"),
                        "download": tr!("droid.desktop.store.download"),
                        "downloading": tr!("droid.desktop.store.downloading"),
                    })
                    .to_string(),
                ),
            )
            // The store stays in the window, where its downloads go to the library. What it opens of other webs is
            // advertising
            .with_new_window_req_handler(move |url, _| {
                let page = opener.upgrade();
                let page = page.as_ref().and_then(|page| page.get());
                let in_store = page
                    .and_then(|page| page.url().ok())
                    .is_some_and(|address| apkmirror::contains(&address));
                if apkmirror::contains(&url)
                    && let Some(page) = page
                {
                    let _ = page.load_url(&url);
                } else if !in_store {
                    open_outside(&url);
                }
                NewWindowResponse::Deny
            })
            .with_ipc_handler(move |request| {
                if let Some(href) = request.body().strip_prefix("nav:")
                    && let (Some(page), Some(toolbar)) = (from_page.upgrade(), to_toolbar.upgrade())
                    && let (Some(page), Some(toolbar)) = (page.get(), toolbar.get())
                {
                    update_toolbar(page, toolbar, href);
                }
            });
        let handing_over = mark.is_some();
        if let Some(mark) = mark {
            let shown = window.clone();
            builder = builder.with_on_page_load_handler(on_first_load(move || {
                bring_to_front(&shown);
                mark_shown(&mark);
            }));
        }
        let page = builder.build_as_child(window.as_ref())?;
        if let Err(e) = downloads::watch(&page, self.downloaded.clone()) {
            tracing::error!("Las descargas no irán a la biblioteca: {e}");
        }
        if let Some(folder) = &self.ad_blocker {
            adblock::add(&page, folder);
        }
        let _ = page_cell.set(page);

        // The bar asks the page
        let config = serde_json::json!({
            "ownOrigins": self.toolbar.own_origins,
            "hiddenParams": self.toolbar.hidden_params,
        });
        let (home, settings) = (self.home.clone(), self.toolbar.clone());
        let toolbar = new_webview(&mut self.context)
            .with_background_color(TOOLBAR_COLOR)
            .with_html(crate::i18n::page(TOOLBAR_PAGE).replace("__CONFIG__", &config.to_string()))
            .with_ipc_handler(move |request| {
                let (Some(page), Some(toolbar)) = (page_ref.upgrade(), toolbar_ref.upgrade())
                else {
                    return;
                };
                let (Some(page), Some(toolbar)) = (page.get(), toolbar.get()) else {
                    return;
                };
                if request.body() == "ready" {
                    if let Ok(href) = page.url() {
                        update_toolbar(page, toolbar, &href);
                    }
                } else if let Some(tooltip) = request.body().strip_prefix("tooltip:") {
                    on_tooltip_message(page, tooltip, &settings);
                } else {
                    on_toolbar_message(page, request.body(), &home, &settings.own_origins);
                }
            })
            .build_as_child(window.as_ref())?;
        let _ = toolbar_cell.set(toolbar);

        let open = Open {
            window,
            opened_minimized: Cell::new(minimized),
            page: page_cell,
            toolbar: toolbar_cell,
        };
        open.layout();
        if minimized {
            show_minimized(&open.window);
        } else if !handing_over {
            bring_to_front(&open.window);
            if let Some(page) = open.page() {
                let _ = page.focus();
            }
        }
        tracing::info!("Ventana abierta.");
        Ok(open)
    }

    pub fn block_ads(&mut self, folder: PathBuf) {
        if let Some(page) = self.open.as_ref().and_then(Open::page) {
            adblock::add(page, &folder);
        }
        self.ad_blocker = Some(folder);
    }

    /// An app of the store is in the library: back to it, which says so (src/routes/home.tsx). If the user is no longer in
    /// the store, they stay where they are.
    pub fn added(&self, package: &str, text: &str) {
        let Some(page) = self.open.as_ref().and_then(Open::page) else {
            return;
        };
        if page.url().is_ok_and(|url| apkmirror::contains(&url)) {
            let _ = page.load_url(&format!("{}/?added={package}", self.home));
        } else {
            self.notice(text, false);
        }
    }

    /// Says something on the page, if the window is open.
    pub fn notice(&self, text: &str, error: bool) {
        let text = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
        if let Some(page) = self.open.as_ref().and_then(Open::page) {
            let _ = page.evaluate_script(&format!("{NOTICE_SCRIPT}({text}, {error})"));
        }
    }

    /// Closing the window: its place is kept and the webviews are freed (the app goes on in the tray). Resizing it: the
    /// bar and the page take its new size.
    pub fn on_event(&mut self, id: WindowId, event: &WindowEvent) {
        let Some(open) = self.open.as_ref().filter(|o| o.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.close(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                open.layout();
                if open.opened_minimized.get() && !open.window.is_minimized() {
                    open.opened_minimized.set(false);
                    open.window.set_visible(true);
                }
                self.remember_restored();
            }
            WindowEvent::Moved(_) => self.remember_restored(),
            _ => {}
        }
    }

    /// Keeps the place of the window while it is a normal one: minimized or maximized, it isn't known.
    fn remember_restored(&mut self) {
        let Some(window) = self.open.as_ref().map(|open| open.window.clone()) else {
            return;
        };
        if window.is_visible()
            && !window.is_minimized()
            && !is_maximized(&window)
            && let Some(placement) = current_placement(&window)
        {
            self.restored = Some(placement);
        }
    }

    pub fn close(&mut self) {
        if let Some(open) = self.open.take() {
            self.save_placement(&open.window);
            drop(open);
            tracing::info!("Ventana cerrada.");
        }
    }

    /// Keeps where the window is now (for the window of the updater, which takes its place).
    pub fn save_now(&self) {
        if let Some(open) = &self.open {
            self.save_placement(&open.window);
        }
    }

    fn save_placement(&self, window: &Window) {
        let maximized = is_maximized(window);
        // Minimized or maximized, the size and position are the ones it had before (or the last ones saved)
        let previous = self.restored.or_else(|| {
            std::fs::read_to_string(&self.placement_file)
                .ok()
                .and_then(|text| serde_json::from_str::<Placement>(&text).ok())
        });
        let placement = match (window.is_minimized() || maximized, previous) {
            (true, Some(previous)) => Placement {
                maximized,
                ..previous
            },
            (true, None) if !maximized => return,
            _ => {
                let Some(placement) = current_placement(window) else {
                    return;
                };
                Placement {
                    maximized,
                    ..placement
                }
            }
        };
        if let Ok(text) = serde_json::to_string(&placement)
            && let Err(e) = std::fs::write(&self.placement_file, text)
        {
            tracing::warn!("No se pudo guardar la posición de la ventana: {e}");
        }
    }
}

/// In the middle of its screen, no bigger than it.
pub fn center(window: &Window) {
    let Some(monitor) = window.current_monitor() else {
        return;
    };
    let (area, at) = (monitor.size(), monitor.position());
    let mut size = window.outer_size();
    if size.width > area.width || size.height > area.height {
        window.set_inner_size(PhysicalSize::new(
            (area.width * 9 / 10).max(MIN_SIZE.width),
            (area.height * 9 / 10).max(MIN_SIZE.height),
        ));
        size = window.outer_size();
    }
    window.set_outer_position(PhysicalPosition::new(
        at.x + (area.width.saturating_sub(size.width) / 2) as i32,
        at.y + (area.height.saturating_sub(size.height) / 2) as i32,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_web_stays_in_the_window() {
        assert!(stays_in_window("http://localhost:5210/update"));
        assert!(stays_in_window("https://example.com/page"));
        assert!(stays_in_window("about:blank"));
        assert!(stays_in_window("blob:http://localhost:5210/1"));
        assert!(!stays_in_window("mailto:a@b.c"));
        assert!(!stays_in_window("discord://invite"));
        assert!(!stays_in_window("ms-settings:"));
    }
}
