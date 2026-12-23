package com.devezio.blobiremote;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Blobi Remote: the phone-remote page from the PC, in a full-screen WebView. */
public class MainActivity extends Activity {
    private static final int PICK = 1;
    private static final String PREFS = "pair";
    private static final String KEY = "url";

    private WebView web;
    private LinearLayout form;
    private TextView message;
    private EditText input;
    private ValueCallback<Uri[]> chooser;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().setStatusBarColor(Color.BLACK);
        getWindow().setNavigationBarColor(Color.BLACK);

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);

        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_ALWAYS_ALLOW);
        web.setBackgroundColor(Color.BLACK);
        web.setWebViewClient(new WebViewClient() {
            @Override
            public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (r.isForMainFrame()) showForm("Can't reach your PC. Check Blobi is running and you are on the same Wi-Fi.");
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> cb, FileChooserParams p) {
                if (chooser != null) chooser.onReceiveValue(null);
                chooser = cb;
                Intent i = new Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                try {
                    startActivityForResult(Intent.createChooser(i, "Send to PC"), PICK);
                } catch (Exception e) {
                    chooser = null;
                    return false;
                }
                return true;
            }
        });
        root.addView(web, new ViewGroup.LayoutParams(-1, -1));

        form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setGravity(Gravity.CENTER);
        form.setPadding(56, 56, 56, 56);
        form.setBackgroundColor(Color.BLACK);

        TextView title = new TextView(this);
        title.setText("Blobi Remote");
        title.setTextColor(Color.WHITE);
        title.setTextSize(28);
        title.setGravity(Gravity.CENTER);
        form.addView(title);

        TextView hint = new TextView(this);
        hint.setText("On your PC open Blobi > Phone remote, then type or paste the pairing link shown there.");
        hint.setTextColor(0xFF9A9AA0);
        hint.setGravity(Gravity.CENTER);
        hint.setPadding(0, 24, 0, 32);
        form.addView(hint);

        input = new EditText(this);
        input.setHint("http://192.168.1.20:51820/?token=...");
        input.setHintTextColor(0xFF6A6A70);
        input.setTextColor(Color.WHITE);
        input.setSingleLine(true);
        input.setInputType(InputType.TYPE_TEXT_VARIATION_URI);
        form.addView(input, new LinearLayout.LayoutParams(-1, -2));

        message = new TextView(this);
        message.setTextColor(0xFFFF453A);
        message.setPadding(0, 16, 0, 16);
        form.addView(message);

        Button go = new Button(this);
        go.setText("Connect");
        go.setOnClickListener(v -> connect(input.getText().toString()));
        form.addView(go, new LinearLayout.LayoutParams(-1, -2));

        root.addView(form, new ViewGroup.LayoutParams(-1, -1));
        setContentView(root);

        String saved = getSharedPreferences(PREFS, MODE_PRIVATE).getString(KEY, "");
        Uri data = getIntent().getData();
        if (data != null) saved = data.toString();
        if (saved.isEmpty()) showForm(null);
        else {
            input.setText(saved);
            connect(saved);
        }
    }

    private void showForm(String error) {
        message.setText(error == null ? "" : error);
        form.setVisibility(View.VISIBLE);
        web.setVisibility(View.GONE);
    }

    private void connect(String raw) {
        String url = raw.trim();
        if (url.isEmpty()) return;
        if (!url.startsWith("http://") && !url.startsWith("https://")) url = "http://" + url;
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(KEY, url).apply();
        form.setVisibility(View.GONE);
        web.setVisibility(View.VISIBLE);
        web.loadUrl(url);
    }

    @Override
    protected void onActivityResult(int req, int res, Intent data) {
        if (req != PICK || chooser == null) return;
        Uri[] out = null;
        if (res == RESULT_OK && data != null) {
            if (data.getClipData() != null) {
                int n = data.getClipData().getItemCount();
                out = new Uri[n];
                for (int i = 0; i < n; i++) out[i] = data.getClipData().getItemAt(i).getUri();
            } else if (data.getData() != null) out = new Uri[] { data.getData() };
        }
        chooser.onReceiveValue(out);
        chooser = null;
    }

    @Override
    public void onBackPressed() {
        if (web.getVisibility() == View.VISIBLE && web.canGoBack()) web.goBack();
        else super.onBackPressed();
    }
}
