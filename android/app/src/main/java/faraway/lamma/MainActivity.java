package faraway.lamma;

import android.Manifest;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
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
import android.view.OrientationEventListener;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import androidx.core.content.FileProvider;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.text.Text;
import com.google.mlkit.vision.text.TextRecognition;
import com.google.mlkit.vision.text.TextRecognizer;
import com.google.mlkit.vision.text.latin.TextRecognizerOptions;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/**
 * The window. Rust draws everything into one surface; this class brings it touches, the
 * keyboard, safe edges and files, and does the few things only Android can.
 */
public class MainActivity extends Activity implements GLSurfaceView.Renderer {
    private static final int PICK_FILM = 1, PICK_FILE = 2;

    /** The window on the screen, if any. */
    private static MainActivity shown;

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
    /** Turned by a button: sideways (true), upright (false), or not (null). */
    private Boolean wanted;
    private OrientationEventListener turned;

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

        turned = new OrientationEventListener(this) {
            @Override public void onOrientationChanged(int degrees) { held(degrees); }
        };
        box = typingBox();
        FrameLayout root = new FrameLayout(this);
        root.addView(surface);
        root.addView(box, new FrameLayout.LayoutParams(0, 0, Gravity.TOP | Gravity.LEFT));
        root.setOnApplyWindowInsetsListener((v, in) -> edges(in));
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 33) back = Native::back;
        Native.window = this;
        Invitation.lockScreen(this);
        // Not again when Android brings the app back by itself.
        if (saved == null) arrived(getIntent());
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        arrived(intent);
    }

    /** Once, when there is a friend who could ask us over. Android remembers the answer. */
    void askToNotify() {
        if (Build.VERSION.SDK_INT < 33 || checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return;
        SharedPreferences kept = getPreferences(MODE_PRIVATE);
        if (kept.getBoolean("asked to notify", false)) return;
        kept.edit().putBoolean("asked to notify", true).apply();
        requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
    }

    /** What opened the app: a tapped invite link fills in the join sheet, a shared file goes to the room. */
    private void arrived(Intent intent) {
        if ((intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        if (intent.hasExtra(Invitation.FROM)) Native.called(intent.getStringExtra(Invitation.FROM));
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null) Native.invite(intent.getDataString());
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            Uri shared = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            String words = intent.getStringExtra(Intent.EXTRA_TEXT), kind = intent.getType();
            if (shared != null && kind != null && kind.startsWith("image/")) readPicture(shared);
            else if (shared != null) new Thread(() -> bringFile(shared)).start();
            else if (words != null) Native.shared(words);
        }
    }

    @Override protected void onDestroy() {
        if (Native.window == this) Native.window = null;
        later.removeCallbacks(frame);
        super.onDestroy();
    }

    /** Off the screen. Only now, not in onPause: behind a share sheet or in half a screen the film goes on. */
    @Override protected void onStop() {
        super.onStop();
        turned.disable();
        later.removeCallbacks(frame);
        surface.onPause();
        // Android may open a second window before it stops this one, which says it is shown first.
        if (shown != this) return;
        shown = null;
        RoomService.away(true);
        Invitation.hidden();
    }

    /** Unlocked with Lamma already in front, too: it did not have to start for that. */
    @Override protected void onResume() {
        super.onResume();
        Invitation.seen(this);
    }

    @Override protected void onStart() {
        super.onStart();
        shown = this;
        RoomService.away(false);
        Invitation.seen(this);
        if (wanted != null) turned.enable();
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
            case 12 -> open(text);
            case 13 -> full(how != 0);
            case 14 -> turn(how);
            case 15 -> Invitation.over(this, how);
            case 16 -> install(text);
            default -> Log.w("Lamma", "unknown request " + what);
        }
    }

    // --- Turning, and the whole screen ---

    /** The film sideways has the whole screen; a swipe from an edge shows Android's bars for a moment. */
    private void full(boolean on) {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars == null) return;
            bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            if (on) bars.hide(WindowInsets.Type.systemBars());
            else bars.show(WindowInsets.Type.systemBars());
        } else {
            int always = View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
            getWindow().getDecorView().setSystemUiVisibility(on ? always | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY : always);
        }
    }

    /** As Rust counts them (`Turn`): as it is held, sideways, as it is now, upright. */
    private void turn(int how) {
        wanted = how == 1 ? Boolean.TRUE : how == 3 ? Boolean.FALSE : null;
        setRequestedOrientation(switch (how) {
            case 1 -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
            case 2 -> ActivityInfo.SCREEN_ORIENTATION_LOCKED;
            case 3 -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
            default -> ActivityInfo.SCREEN_ORIENTATION_USER;
        });
        if (wanted != null) turned.enable();
        else turned.disable();
    }

    /** A button turned the film. Once the phone is really held that way, turning it back works
     *  again, unless this phone is set never to turn by itself. */
    private void held(int degrees) {
        if (wanted == null || degrees == OrientationEventListener.ORIENTATION_UNKNOWN) return;
        boolean sideways = Math.abs(degrees - 90) < 25 || Math.abs(degrees - 270) < 25, upright = degrees < 25 || degrees > 335;
        boolean turns = Settings.System.getInt(getContentResolver(), Settings.System.ACCELEROMETER_ROTATION, 0) == 1;
        if (turns && (wanted ? sideways : upright)) turn(0);
    }

    /** A trailer, or the page a film was found on. */
    private void open(String link) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(link)).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException e) {
            Log.w("Lamma", "nothing here opens web pages");
        }
    }

    /** A new version of Lamma, fetched and checked. Android asks the person, and takes only a file signed with our key. */
    private void install(String file) {
        Uri apk = FileProvider.getUriForFile(this, "faraway.lamma.update", new File(file));
        try {
            startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(apk, "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
        } catch (ActivityNotFoundException e) {
            Log.w("Lamma", "nothing here installs apps");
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

    /** What each kind of box offers: a message, a room's code, a name, a search, an address (rust/src/field.rs, `Writing`). */
    private void dress(int how) {
        boolean code = how == 1;
        int words = switch (how) {
            case 1 -> InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            case 2, 3 -> InputType.TYPE_TEXT_FLAG_CAP_WORDS;
            case 4 -> InputType.TYPE_TEXT_VARIATION_URI;
            default -> InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT;
        };
        int key = switch (how) {
            case 1 -> EditorInfo.IME_ACTION_GO;
            case 2, 4 -> EditorInfo.IME_ACTION_DONE;
            case 3 -> EditorInfo.IME_ACTION_SEARCH;
            default -> EditorInfo.IME_ACTION_SEND;
        };
        box.setInputType(InputType.TYPE_CLASS_TEXT | words);
        box.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | key);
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
            Log.w("Lamma", "could not bring the file: " + e.getClass().getSimpleName());
            Native.file("");
            return;
        }
        Native.file(to.getPath());
    }

    /** Reads the words on a shared picture, here on the phone, and looks the film up by them. */
    private void readPicture(Uri picture) {
        TextRecognizer reader = TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS);
        new Thread(() -> {
            try {
                reader.process(InputImage.fromFilePath(this, picture))
                    .addOnSuccessListener(text -> Native.shared(biggestFirst(text)))
                    .addOnFailureListener(e -> { Log.w("Lamma", "could not read a picture: " + e.getClass().getSimpleName()); Native.shared(""); })
                    .addOnCompleteListener(done -> reader.close());
            } catch (Exception e) {
                Log.w("Lamma", "could not open a shared picture: " + e.getClass().getSimpleName());
                reader.close();
                Native.shared("");
            }
        }).start();
    }

    /** A title is usually the biggest thing on a picture: those words come first, one piece a line. */
    private static String biggestFirst(Text text) {
        List<Text.TextBlock> blocks = new ArrayList<>(text.getTextBlocks());
        blocks.sort(Comparator.comparingInt((Text.TextBlock b) -> -height(b)));
        StringBuilder out = new StringBuilder();
        for (Text.TextBlock block : blocks) {
            String words = block.getText().replace('\n', ' ');
            // The clock, a battery level, a count of likes: no film is called that.
            if (words.chars().filter(Character::isLetter).count() >= 3) out.append(words).append('\n');
        }
        return out.toString();
    }

    private static int height(Text.TextBlock block) {
        int tallest = 0;
        for (Text.Line line : block.getLines()) if (line.getBoundingBox() != null) tallest = Math.max(tallest, line.getBoundingBox().height());
        return tallest;
    }

    private void paste() {
        ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
        Native.pasted(clip != null && clip.getItemCount() > 0 ? clip.getItemAt(0).coerceToText(this).toString() : "");
    }
}
