use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Deferral, ICoreWebView2Environment, ICoreWebView2WebResourceRequestedEventArgs,
};

/// COM objects remain on the main thread while the background request runs.
pub(crate) struct WindowsResource {
    pub(in crate::services) env: ICoreWebView2Environment,
    pub(in crate::services) args: ICoreWebView2WebResourceRequestedEventArgs,
    pub(in crate::services) deferral: ICoreWebView2Deferral,
}
