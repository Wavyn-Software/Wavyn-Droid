//! The downloads of the window: an app downloaded from a store goes to the library instead of the folder of downloads.
//! WebView2 downloads it and shows it as always, with its progress and its warnings.

use std::cell::RefCell;
use std::path::Path;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_DOWNLOAD_STATE, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
    COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS, ICoreWebView2_4,
    ICoreWebView2DownloadStartingEventArgs,
};
use webview2_com::{DownloadStartingEventHandler, StateChangedEventHandler, take_pwstr};
use windows_core::{HSTRING, Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};

use crate::server::library::apkmirror;
use crate::server::library::import::Incoming;

/// An app that has been downloaded, and the address of the store it was downloaded from.
pub type OnDownloaded = dyn Fn(Incoming, &str);

pub fn watch(page: &WebView, downloaded: std::rc::Rc<OnDownloaded>) -> anyhow::Result<()> {
    let core: ICoreWebView2_4 = page.webview().cast()?;
    let handler = DownloadStartingEventHandler::create(Box::new(move |page, args| {
        let (Some(page), Some(args)) = (page, args) else {
            return Ok(());
        };
        let mut address = PWSTR::null();
        // SAFETY: a getter of the webview of the event, on its thread. take_pwstr frees the text
        let address = unsafe {
            page.Source(&mut address)?;
            take_pwstr(address)
        };
        if !apkmirror::contains(&address) {
            return Ok(());
        }
        start(&args, address, downloaded.clone())
    }));
    let mut token = Default::default();
    // SAFETY: the webview keeps the handler for as long as it lives
    unsafe { core.add_DownloadStarting(&handler, &mut token)? };
    Ok(())
}

fn start(
    args: &ICoreWebView2DownloadStartingEventArgs,
    address: String,
    downloaded: std::rc::Rc<OnDownloaded>,
) -> windows_core::Result<()> {
    let mut path = PWSTR::null();
    // SAFETY: getters of the event, on its thread. take_pwstr frees the text
    let (path, operation) = unsafe {
        args.ResultFilePath(&mut path)?;
        (take_pwstr(path), args.DownloadOperation()?)
    };
    let name = Path::new(&path).file_name().and_then(|name| name.to_str());
    let Some(name) = name.filter(|name| apkmirror::is_app(name)) else {
        return Ok(());
    };
    let incoming = match Incoming::named(name) {
        Ok(incoming) => incoming,
        Err(e) => {
            tracing::error!("[Descargas] {name}: {e:#}");
            return Ok(());
        }
    };
    tracing::info!("[Descargas] {name} ({address})");
    let target = HSTRING::from(incoming.file().as_path());
    let incoming = RefCell::new(Some(incoming));
    let changed = StateChangedEventHandler::create(Box::new(move |operation, _| {
        let Some(operation) = operation else {
            return Ok(());
        };
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        // SAFETY: a getter of the download of the event, on its thread
        unsafe { operation.State(&mut state)? };
        if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
            && let Some(incoming) = incoming.take()
        {
            downloaded(incoming, &address);
        } else if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
            tracing::info!("[Descargas] No ha terminado ({address}).");
        }
        Ok(())
    }));
    let mut token = Default::default();
    // SAFETY: the download keeps the handler, and with it the folder of the file, until it is freed
    unsafe {
        operation.add_StateChanged(&changed, &mut token)?;
        args.SetResultFilePath(&target)
    }
}
