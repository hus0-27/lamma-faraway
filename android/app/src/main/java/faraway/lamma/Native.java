package faraway.lamma;

import android.content.Context;

/** The Rust side (rust/src/shell.rs). */
final class Native {
    static { System.loadLibrary("lamma"); }

    /** The window on screen now, or none. */
    static volatile MainActivity window;

    static native void init(Context app, String files);

    // Called on the drawing thread.
    static native void surface();
    static native int draw();

    // Called on the main thread.
    static native void resize(int width, int height, float density);
    static native void edges(int left, int top, int right, int bottom, int keyboard);
    static native void reducedMotion(boolean on);
    static native void touch(int phase, int finger, boolean first, float x, float y);
    static native void typed(int turn, String text, boolean done, boolean sent);
    static native void back();
    static native void pasted(String text);
    static native void invite(String link);
    static native void film(int file);
    static native void phone(long free, boolean metered);
    static native void subtitle(String path);

    /** From Rust, on any thread: something changed, draw. */
    static void wake() {
        MainActivity w = window;
        if (w != null) w.surface.requestRender();
    }

    /** From Rust, on the drawing thread: do something only Android can. */
    static void ask(int what, int turn, int how, String text, String hint, int x, int y, int width, int height) {
        MainActivity w = window;
        if (w != null) w.runOnUiThread(() -> w.ask(what, turn, how, text, hint, x, y, width, height));
    }
}
