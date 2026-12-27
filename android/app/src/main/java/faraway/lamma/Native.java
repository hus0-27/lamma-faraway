package faraway.lamma;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.util.Log;

/** The Rust side (rust/src/shell.rs). */
final class Native {
    static { System.loadLibrary("lamma"); }

    /** The window on screen now, or none. */
    static volatile MainActivity window;
    /** Outlives every window: a film is still read, and sent to friends, without one. */
    static Context app;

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
    static native void film(String address);
    static native void shared(String words);
    static native void called(String from);
    static native void phone(long free, boolean metered);
    static native void file(String path);
    static native void offered(String path);

    // While Lamma is off the screen (RoomService).
    static native void away(boolean away);
    /** In place of draw(). 1 while the phone has to stay awake, plus 2 to be called again in a moment, plus 4 while tonight's film needs looking after. */
    static native int tick();
    static native void press(int what, long ms);
    static native void quiet(boolean on);
    static native void swiped();
    static native void noticed(int what);

    /** From Rust, on any thread: the room's notification, from now on. */
    static void room(String title, String with, String poster, boolean on, boolean playing, long at, long length) {
        RoomService.show(app, new RoomService.Card(title, with, poster, on, playing, at, length));
    }

    /** From Rust, on any thread: we left the room. */
    static void roomOver() { RoomService.end(); }

    /** From Rust, on any thread: a friend asks us over, and nobody is looking at Lamma. */
    static void ring(String from, String title, String words, String missed, boolean scene) {
        Invitation.ring(app, new Invitation(from, title, words, missed, scene));
    }

    /** From Rust, on any thread: whether friends could ask us over now. */
    static void reach(boolean on) { WaitService.reachable(app, on); }

    /** From Rust, on any thread: how much room there is, and whether this connection costs money. */
    static void look() {
        phone(app.getFilesDir().getUsableSpace(), app.getSystemService(ConnectivityManager.class).isActiveNetworkMetered());
    }

    /** From Rust, on any thread: tonight's film is on its way. Without a title, no longer. */
    static void evening(String title, String words, int part, String first, int firstIs, String second, int secondIs) {
        WaitService.film(app, title.isEmpty() ? null : new WaitService.Film(title, words, part, first, firstIs, second, secondIs));
    }

    /** From Rust, on any thread: something about an evening, while nobody is looking. */
    static void say(String key, String title, String words, boolean loud) { WaitService.say(app, key, title, words, loud); }

    /** From Rust, on any thread: wake the phone for the evening's hour. `at` 0: no longer. */
    static void alarm(String from, String title, String words, String missed, long at) { Hour.set(app, from, title, words, missed, at); }

    /** From Rust, on any thread: something changed, draw. */
    static void wake() {
        if (RoomService.isAway()) {
            RoomService.soon();
            return;
        }
        MainActivity w = window;
        if (w != null) w.surface.requestRender();
    }

    /** From Rust, on any thread: open a film again by its address. The caller closes it; -1 if it cannot be. */
    static int openFilm(String address) {
        int name = address.indexOf('#');
        try {
            ParcelFileDescriptor file = app.getContentResolver().openFileDescriptor(Uri.parse(name < 0 ? address : address.substring(0, name)), "r");
            return file == null ? -1 : file.detachFd();
        } catch (Exception e) {
            // Only the kind of trouble: the address can hold the film's name.
            Log.w("Lamma", "could not open a film: " + e.getClass().getSimpleName());
            return -1;
        }
    }

    /** From Rust, on the drawing thread: do something only Android can. */
    static void ask(int what, int turn, int how, String text, String hint, int x, int y, int width, int height) {
        MainActivity w = window;
        if (w != null) w.runOnUiThread(() -> w.ask(what, turn, how, text, hint, x, y, width, height));
    }
}
