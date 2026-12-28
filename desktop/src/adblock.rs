//! Adding the blocker of advertising (server/adblock.rs) to the window. WebView2 keeps it in its data: it is the
//! same for every page of the window.

use std::path::Path;

use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_13, ICoreWebView2Profile7};
use webview2_com::ProfileAddBrowserExtensionCompletedHandler;
use windows_core::{HSTRING, Interface};
use wry::{WebView, WebViewExtWindows};

fn profile(page: &WebView) -> windows_core::Result<ICoreWebView2Profile7> {
    let core: ICoreWebView2_13 = page.webview().cast()?;
    // SAFETY: a getter of this webview, on its thread
    unsafe { core.Profile()?.cast() }
}

fn report(result: windows_core::Result<()>) {
    if let Err(e) = result {
        tracing::warn!("[Publicidad] {e}");
    }
}

pub fn add(page: &WebView, folder: &Path) {
    let added = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(|result, _| {
        report(result);
        Ok(())
    }));
    // SAFETY: on the thread of the webview, which keeps the handler until it ends
    report(profile(page).and_then(|profile| unsafe {
        profile.AddBrowserExtension(&HSTRING::from(folder), &added)
    }));
}
