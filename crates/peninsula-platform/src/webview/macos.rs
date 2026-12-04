pub struct Reader {
    window: objc2::rc::Retained<objc2_app_kit::NSWindow>,
    webview: objc2::rc::Retained<objc2_web_kit::WKWebView>,
}

impl Reader {
    pub fn new() -> Result<Self, String> {
        use objc2_app_kit::{
            NSAutoresizingMaskOptions, NSBackingStoreType, NSStatusWindowLevel, NSView, NSWindow,
            NSWindowStyleMask,
        };
        use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
        use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

        let mtm = MainThreadMarker::new().ok_or("阅读窗口需要在主线程打开")?;
        let bounds = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(900.0, 700.0));
        // AppKit owns event delivery through eframe's existing native event loop.
        // Keep the window and WebView retained until the extension stops.
        let (window, webview) = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                bounds,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::NSBackingStoreBuffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            // Keep the reader above the capsule's transparent status-level window.
            // Otherwise WebKit can regard its drawing surface as occluded.
            window.setLevel(NSStatusWindowLevel + 1);
            let container = NSView::initWithFrame(mtm.alloc(), bounds);
            container.setWantsLayer(true);
            window.setContentView(Some(&container));
            let configuration = WKWebViewConfiguration::new();
            let webview = WKWebView::initWithFrame_configuration(
                mtm.alloc(),
                container.bounds(),
                &configuration,
            );
            webview.setAutoresizingMask(
                NSAutoresizingMaskOptions::NSViewWidthSizable
                    | NSAutoresizingMaskOptions::NSViewHeightSizable,
            );
            webview.setWantsLayer(true);
            container.addSubview(&webview);
            window.center();
            (window, webview)
        };
        Ok(Self { window, webview })
    }

    pub fn is_closed(&self) -> bool {
        !self.window.isVisible()
    }

    pub fn show_url(&self, title: &str, url: &str) -> Result<(), String> {
        use objc2_foundation::{NSString, NSURLRequest, NSURL};

        let url =
            unsafe { NSURL::URLWithString(&NSString::from_str(url)) }.ok_or("无法打开文档链接")?;
        self.window.setTitle(&NSString::from_str(title));
        unsafe {
            self.window.makeKeyAndOrderFront(None);
            self.webview.layoutSubtreeIfNeeded();
            self.webview
                .loadRequest(&NSURLRequest::requestWithURL(&url));
            self.webview.setNeedsDisplay(true);
            self.window.displayIfNeeded();
        }
        Ok(())
    }

    pub fn show_html(&self, title: &str, html: &str, base: Option<&str>) -> Result<(), String> {
        use objc2_foundation::{NSString, NSURL};
        let base = base.and_then(|url| unsafe { NSURL::URLWithString(&NSString::from_str(url)) });

        self.window.setTitle(&NSString::from_str(title));
        unsafe {
            self.window.makeKeyAndOrderFront(None);
            self.webview.layoutSubtreeIfNeeded();
            self.webview
                .loadHTMLString_baseURL(&NSString::from_str(html), base.as_deref());
            self.webview.setNeedsDisplay(true);
            self.window.displayIfNeeded();
        }
        Ok(())
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            self.webview.stopLoading();
        }
        self.window.close();
    }
}
