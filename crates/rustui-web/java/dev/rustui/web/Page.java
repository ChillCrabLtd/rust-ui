package dev.rustui.web;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Bitmap;
import android.net.Uri;
import android.view.ViewGroup;
import android.webkit.WebChromeClient;
import android.webkit.WebMessage;
import android.webkit.WebMessagePort;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import dev.rustui.Closure;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;

/** Makes web views, and tells Rust what their pages do. Everything here runs on the UI thread. */
final class Page extends WebViewClient {
    /** What a web view shows by itself; other addresses belong to other apps. */
    private static final String OWN = " http https about data blob javascript file ";
    private static final String READY = "\"ready\"";
    private static final String LEFT = "The page was left before the code was done", WRONG = "This is not JavaScript that the page can run";

    private final Closure closure;
    private boolean loading;
    /** Those that wait for code that runs in the page. */
    private final ArrayList<Closure> waiting = new ArrayList<>();

    private Page(Closure closure) {
        this.closure = closure;
    }

    /** The closure gets {@code now(title, url, loading, progress, back, forward)}, {@code started()} and {@code failed(message)}. */
    @SuppressWarnings("SetJavaScriptEnabled")
    static WebView make(Activity activity, Closure closure) {
        WebView view = new WebView(activity);
        Page page = new Page(closure);
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        view.setWebViewClient(page);
        view.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onProgressChanged(WebView view, int progress) {
                page.tell(view);
            }

            @Override
            public void onReceivedTitle(WebView view, String title) {
                page.tell(view);
            }
        });
        return view;
    }

    static void load(WebView view, String address, String[] headers, int cache) {
        Map<String, String> all = new HashMap<>();
        for (int i = 0; i + 1 < headers.length; i += 2) {
            all.put(headers[i], headers[i + 1]);
        }
        view.getSettings().setCacheMode(cache);
        view.loadUrl(address, all);
    }

    static void loadHtml(WebView view, String html, String base) {
        view.getSettings().setCacheMode(WebSettings.LOAD_DEFAULT);
        view.loadDataWithBaseURL(base, html, "text/html", "UTF-8", null);
    }

    /**
     * Runs the body of an asynchronous function, and hands its result as JSON to {@code done(json)}, or {@code failed(message)}.
     * Android does not wait for promises, so the page gets one end of a channel to answer through.
     */
    static void run(WebView view, String body, Closure answer) {
        String key = UUID.randomUUID().toString();
        String code = "(() => { const work = async () => { " + body + "\n};"
                + "const hear = event => { if (event.data !== '" + key + "') return;"
                + "event.stopImmediatePropagation(); removeEventListener('message', hear, true); const port = event.ports[0];"
                + "work().then(r => JSON.stringify(r === undefined ? null : r)).then(r => port.postMessage('+' + r), e => port.postMessage('-' + e)); };"
                + "addEventListener('message', hear, true); return 'ready'; })()";
        ArrayList<Closure> waiting = ((Page) view.getWebViewClient()).waiting;
        waiting.add(answer);
        view.evaluateJavascript(code, ready -> {
            if (!READY.equals(ready)) {
                if (waiting.remove(answer)) {
                    answer.call("failed", WRONG);
                }
                return;
            }
            WebMessagePort[] ends = view.createWebMessageChannel();
            ends[0].setWebMessageCallback(new WebMessagePort.WebMessageCallback() {
                @Override
                public void onMessage(WebMessagePort port, WebMessage message) {
                    port.close();
                    if (waiting.remove(answer)) {
                        answer.call(message.getData().startsWith("+") ? "done" : "failed", message.getData().substring(1));
                    }
                }
            });
            view.postWebMessage(new WebMessage(key, new WebMessagePort[] {ends[1]}), Uri.parse("*"));
        });
    }

    /** Ends a web view that nobody needs any more. */
    static void end(WebView view) {
        ((Page) view.getWebViewClient()).leave();
        if (view.getParent() instanceof ViewGroup) {
            ((ViewGroup) view.getParent()).removeView(view);
        }
        view.destroy();
    }

    private void leave() {
        ArrayList<Closure> left = new ArrayList<>(waiting);
        waiting.clear();
        for (Closure answer : left) {
            answer.call("failed", LEFT);
        }
    }

    private void tell(WebView view) {
        String title = String.valueOf(view.getTitle()), address = view.getUrl();
        boolean named = view.getTitle() != null && !title.equals(address) && !(address != null && address.endsWith("://" + title));
        closure.call("now", named ? title : "", address, loading, view.getProgress() / 100.0, view.canGoBack(), view.canGoForward());
    }

    @Override
    public void onPageStarted(WebView view, String address, Bitmap icon) {
        loading = true;
        leave();
        closure.call("started");
        tell(view);
    }

    @Override
    public void onPageFinished(WebView view, String address) {
        loading = false;
        tell(view);
    }

    @Override
    public void doUpdateVisitedHistory(WebView view, String address, boolean isReload) {
        tell(view);
    }

    @Override
    public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
        if (request.isForMainFrame()) {
            closure.call("failed", String.valueOf(error.getDescription()));
        }
    }

    /** Links to other apps, such as those for mail, open these if the user has tapped them. */
    @Override
    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        String scheme = String.valueOf(request.getUrl().getScheme()).toLowerCase(Locale.ROOT);
        if (OWN.contains(" " + scheme + " ")) {
            return false;
        }
        if (request.hasGesture()) {
            try {
                view.getContext().startActivity(new Intent(Intent.ACTION_VIEW, request.getUrl()).addCategory(Intent.CATEGORY_BROWSABLE));
            } catch (ActivityNotFoundException e) {
                closure.call("failed", "No app opens " + request.getUrl());
            }
        }
        return true;
    }
}
