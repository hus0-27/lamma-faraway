package faraway.lamma;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.fonts.Font;
import android.graphics.fonts.FontFamily;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.Log;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/**
 * The window. Rust draws everything into one surface; this class brings it touches, the
 * keyboard, safe edges and files, and does the few things only Android can.
 */
public class MainActivity extends Activity implements GLSurfaceView.Renderer {
    private static final int PICK_FILM = 1, PICK_FILE = 2;

    GLSurfaceView surface;
    private final Handler later = new Handler(Looper.getMainLooper());
    private final Runnable frame = () -> surface.requestRender();
    /** Sits over a text box drawn by Rust while someone types in it. */
    private EditText box;
    private Typeface letters;
    private int turn;
    /** Text being put in the box by us, not typed. */
    private boolean filling;
    private OnBackInvokedCallback back;
    private boolean holdsBack;

    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        if (Build.VERSION.SDK_INT >= 29) getWindow().setNavigationBarContrastEnforced(false);
        Native.app = getApplicationContext();
        Native.init(Native.app, getFilesDir().getPath());

        surface = new GLSurfaceView(this);
        surface.setEGLContextClientVersion(3);
        surface.setEGLConfigChooser(8, 8, 8, 8, 0, 0);
        surface.setPreserveEGLContextOnPause(true);
        surface.setRenderer(this);
        // Draw when something changes; a still screen costs no battery.
        surface.setRenderMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        surface.setOnTouchListener((v, e) -> touched(e));

        box = typingBox();
        FrameLayout root = new FrameLayout(this);
        root.addView(surface);
        root.addView(box, new FrameLayout.LayoutParams(0, 0, Gravity.TOP | Gravity.LEFT));
        root.setOnApplyWindowInsetsListener((v, in) -> edges(in));
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 33) back = Native::back;
        Native.window = this;
        // Not again when Android brings the app back by itself.
        if (saved == null) arrived(getIntent());
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        arrived(intent);
    }

    /** What opened the app: a tapped invite link fills in the join sheet, a shared file goes to the room. */
    private void arrived(Intent intent) {
        if ((intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null) Native.invite(intent.getDataString());
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            Uri shared = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (shared != null) new Thread(() -> bringFile(shared)).start();
        }
    }

    @Override protected void onDestroy() {
        if (Native.window == this) Native.window = null;
        later.removeCallbacks(frame);
        super.onDestroy();
    }

    @Override protected void onPause() {
        super.onPause();
        later.removeCallbacks(frame);
        surface.onPause();
    }

    @Override protected void onResume() {
        super.onResume();
        float speed = Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1f);
        Native.reducedMotion(speed == 0f);
        surface.onResume();
        surface.requestRender();
    }

    // --- Drawing ---

    @Override public void onSurfaceCreated(GL10 gl, EGLConfig config) { Native.surface(); }

    @Override public void onSurfaceChanged(GL10 gl, int width, int height) {
        Native.resize(width, height, getResources().getDisplayMetrics().density);
    }

    @Override public void onDrawFrame(GL10 gl) {
        int wait = Native.draw();
        if (wait == 0) {
            surface.requestRender();
        } else if (wait > 0) {
            later.removeCallbacks(frame);
            later.postDelayed(frame, wait);
        }
    }

    // --- Touches and edges ---

    private boolean touched(MotionEvent e) {
        int action = e.getActionMasked(), at = e.getActionIndex();
        switch (action) {
            case MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> touch(0, e, at);
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> touch(1, e, at);
            case MotionEvent.ACTION_MOVE -> { for (int i = 0; i < e.getPointerCount(); i++) touch(2, e, i); }
            case MotionEvent.ACTION_CANCEL -> { for (int i = 0; i < e.getPointerCount(); i++) touch(3, e, i); }
            default -> { return false; }
        }
        return true;
    }

    private void touch(int phase, MotionEvent e, int at) {
        int finger = e.getPointerId(at);
        Native.touch(phase, finger, finger == 0, e.getX(at), e.getY(at));
    }

    private WindowInsets edges(WindowInsets in) {
        if (Build.VERSION.SDK_INT >= 30) {
            Insets s = in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Native.edges(s.left, s.top, s.right, s.bottom, in.getInsets(WindowInsets.Type.ime()).bottom);
        } else {
            int bar = in.getStableInsetBottom(), bottom = in.getSystemWindowInsetBottom();
            Native.edges(in.getSystemWindowInsetLeft(), in.getSystemWindowInsetTop(), in.getSystemWindowInsetRight(), bar, bottom > bar ? bottom : 0);
        }
        return in;
    }

    // --- What Rust asks for (rust/src/app.rs, `Ask`) ---

    void ask(int what, int turn, int how, String text, String hint, int x, int y, int width, int height) {
        switch (what) {
            case 1 -> startTyping(turn, how, text, hint, x, y, width, height);
            case 2 -> place(x, y, width, height);
            case 3 -> stopTyping();
            case 4 -> holdBack(how != 0);
            case 5 -> pickFilm(text);
            case 6 -> paste();
            case 7 -> getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Lamma", text));
            case 8 -> startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null));
            case 9 -> Native.phone(getFilesDir().getUsableSpace(), getSystemService(ConnectivityManager.class).isActiveNetworkMetered());
            case 10 -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), PICK_FILE);
            case 11 -> {
                if (how != 0) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
            default -> Log.w("Lamma", "unknown request " + what);
        }
    }

    // --- Typing ---

    private EditText typingBox() {
        EditText b = new EditText(this);
        b.setVisibility(View.GONE);
        b.setBackground(null);
        b.setPadding(0, 0, 0, 0);
        b.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        letters = plex();
        b.setTextColor(0xFFF2EBDD);
        b.setHintTextColor(0xFF9C96AB);
        b.setHighlightColor(0x46FFB547);
        if (Build.VERSION.SDK_INT >= 29) {
            android.graphics.drawable.GradientDrawable cursor = new android.graphics.drawable.GradientDrawable();
            cursor.setColor(0xFFFFB547);
            cursor.setSize(Math.round(2 * getResources().getDisplayMetrics().density), 0);
            b.setTextCursorDrawable(cursor);
        }
        b.setSingleLine(true);
        b.setTextDirection(View.TEXT_DIRECTION_FIRST_STRONG);
        b.setTextAlignment(View.TEXT_ALIGNMENT_TEXT_START);
        b.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int c, int n) {}
            @Override public void onTextChanged(CharSequence s, int a, int c, int n) {}
            @Override public void afterTextChanged(Editable s) { if (!filling) Native.typed(turn, s.toString(), false, false); }
        });
        b.setOnEditorActionListener((v, action, event) -> {
            Native.typed(turn, b.getText().toString(), true, true);
            return true;
        });
        return b;
    }

    /** Lamma's letters, with the Arabic ones behind them. */
    private Typeface plex() {
        File fonts = new File(getFilesDir(), "fonts"), latin = new File(fonts, "IBMPlexSans-Regular.ttf");
        try {
            if (Build.VERSION.SDK_INT < 29) return Typeface.createFromFile(latin);
            FontFamily arabic = new FontFamily.Builder(new Font.Builder(new File(fonts, "IBMPlexSansArabic-Regular.ttf")).build()).build();
            return new Typeface.CustomFallbackBuilder(new FontFamily.Builder(new Font.Builder(latin).build()).build())
                .addCustomFallback(arabic).setSystemFallback("sans-serif").build();
        } catch (Exception e) {
            Log.e("Lamma", "no Lamma letters for typing", e);
            return Typeface.DEFAULT;
        }
    }

    /** What each kind of box offers: a message, a room's code, a name (rust/src/field.rs, `Writing`). */
    private void dress(int how) {
        boolean code = how == 1;
        int words = how == 2 ? InputType.TYPE_TEXT_FLAG_CAP_WORDS : InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT;
        box.setInputType(InputType.TYPE_CLASS_TEXT | (code ? InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS : words));
        box.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | (code ? EditorInfo.IME_ACTION_GO : how == 2 ? EditorInfo.IME_ACTION_DONE : EditorInfo.IME_ACTION_SEND));
        File mono = new File(getFilesDir(), "fonts/IBMPlexMono-Medium.ttf");
        box.setTypeface(code && mono.exists() ? Typeface.createFromFile(mono) : letters);
        box.setTextSize(TypedValue.COMPLEX_UNIT_DIP, code ? 22 : 16);
        box.setLetterSpacing(code ? 0.04f : 0);
    }

    private void startTyping(int turn, int how, String text, String hint, int x, int y, int width, int height) {
        this.turn = turn;
        filling = true;
        dress(how);
        box.setText(text);
        box.setSelection(box.length());
        filling = false;
        box.setHint(hint);
        place(x, y, width, height);
        box.setVisibility(View.VISIBLE);
        box.requestFocus();
        getSystemService(InputMethodManager.class).showSoftInput(box, 0);
    }

    private void place(int x, int y, int width, int height) {
        FrameLayout.LayoutParams at = (FrameLayout.LayoutParams) box.getLayoutParams();
        at.leftMargin = x;
        at.topMargin = y;
        at.width = width;
        at.height = height;
        box.setLayoutParams(at);
    }

    private void stopTyping() {
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(box.getWindowToken(), 0);
        box.setVisibility(View.GONE);
    }

    // --- Back ---

    /** While something is open here, the back gesture closes it; otherwise it leaves the app. */
    private void holdBack(boolean on) {
        if (Build.VERSION.SDK_INT >= 33 && on != holdsBack) {
            if (on) getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, back);
            else getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(back);
        }
        holdsBack = on;
    }

    /** Android 12 and older. */
    @Override public void onBackPressed() {
        if (holdsBack) Native.back();
        else super.onBackPressed();
    }

    // --- Films and the clipboard ---

    private void pickFilm(String folder) {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        // Many phones do not know what an .mkv is and call it plain data.
        pick.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"video/*", "application/octet-stream"});
        if (!folder.isEmpty()) pick.putExtra(DocumentsContract.EXTRA_INITIAL_URI, DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", "primary:" + folder));
        startActivityForResult(pick, PICK_FILM);
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Uri picked = data == null ? null : data.getData();
        if (result != RESULT_OK || picked == null) return;
        // It may live in the cloud: never wait for it here.
        if (request == PICK_FILE) new Thread(() -> bringFile(picked)).start();
        if (request == PICK_FILM) new Thread(() -> bringFilm(picked)).start();
    }

    /** A film stays where it is. Rust gets its address, with its folders and name after "#/". */
    private void bringFilm(Uri film) {
        try {
            // Keep the right to open it again, for "Continue" another evening.
            getContentResolver().takePersistableUriPermission(film, Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (SecurityException e) {
            Log.w("Lamma", "this film can only be opened today");
        }
        String name = nameOf(film, "Film");
        // Folders name the show when the file is just "03.mkv". Only Android's own storage tells them.
        String place = " / /" + name;
        if ("com.android.externalstorage.documents".equals(film.getAuthority())) {
            String id = DocumentsContract.getDocumentId(film);
            if (id.endsWith("/" + name)) place = id.substring(id.indexOf(':') + 1);
        }
        Native.film(film + "#/" + place);
    }

    /** What a picked file is called, safe to use as a file name. */
    private String nameOf(Uri file, String otherwise) {
        try (Cursor c = getContentResolver().query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && c.getString(0) != null) return c.getString(0).replaceAll("^\\.+|[/\\\\\\x00]", "_");
        } catch (Exception e) {
            Log.w("Lamma", "a picked file has no name");
        }
        return otherwise;
    }

    /** Copies a small file (subtitles, scenes to skip) to where Rust can read it, under its own name. */
    private void bringFile(Uri from) {
        File folder = new File(getCacheDir(), "files"), to = new File(folder, nameOf(from, "subtitles.srt"));
        folder.mkdirs();
        try (InputStream in = getContentResolver().openInputStream(from); OutputStream out = new FileOutputStream(to)) {
            byte[] some = new byte[65536];
            // Rust turns away anything over 2 MB; no need to bring a whole film first.
            for (int n, all = 0; all < 3_000_000 && (n = in.read(some)) > 0; all += n) out.write(some, 0, n);
        } catch (Exception e) {
            Log.e("Lamma", "could not bring the file", e);
        }
        Native.file(to.getPath());
    }

    private void paste() {
        ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
        Native.pasted(clip != null && clip.getItemCount() > 0 ? clip.getItemAt(0).coerceToText(this).toString() : "");
    }
}
