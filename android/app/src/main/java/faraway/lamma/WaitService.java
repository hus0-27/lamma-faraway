package faraway.lamma;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.service.notification.StatusBarNotification;
import android.util.Log;
import java.util.List;

/**
 * Off the screen and outside a room, Android would put Lamma to sleep within seconds, and no
 * invitation could reach it. This keeps it awake, with a quiet notification that says so. It
 * ends when Lamma is opened, swiped away or told to go offline, and never starts for someone
 * who hides from friends ("Friends see when I'm online") or has none yet.
 *
 * While the film of an evening comes here, or goes from here to friends, the notification is
 * about that instead (rust/src/evening.rs). Then it also outlasts being swiped away.
 */
public class WaitService extends Service {
    private static final String CHANNEL = "waiting", FILMS = "films", EVENINGS = "evenings";
    private static final int CARD = 3, TOLD = 5;
    /** A film on its way keeps the phone awake; every tick while it moves renews this. */
    private static final long AWAKE = 10 * 60_000;

    /** What the notification says of a film. `part`: hundredths of it, or -1. The buttons go back to Rust by number. */
    record Film(String title, String words, int part, String first, int firstIs, String second, int secondIs) {}

    /** What a button of the notification carries. */
    private static final String OFFLINE = "offline", FILM = "film";

    private static final Handler main = new Handler(Looper.getMainLooper());
    static volatile WaitService running;
    /** Friends could ask us over now. */
    private static boolean reachable;
    /** Told to go offline, or swiped away: not again until Lamma is opened. */
    private static boolean enough;
    private static Film film;

    private PowerManager.WakeLock awake;

    /** Any thread, from Rust: this film is on its way, or none is any more. */
    static void film(Context app, Film now) {
        main.post(() -> {
            film = now;
            if (now != null && Native.window != null) Native.window.askToNotify();
            check(app);
        });
    }

    /** Any thread, from Rust: something about an evening, while nobody is looking at Lamma. */
    static void say(Context app, String key, String title, String words, boolean loud) {
        main.post(() -> {
            if (!RoomService.isAway()) return;
            NotificationManager notices = app.getSystemService(NotificationManager.class);
            channels(notices);
            notices.notify(key, TOLD, new Notification.Builder(app, loud ? EVENINGS : FILMS)
                .setSmallIcon(R.drawable.ic_notice)
                .setColor(0xFFFFB547)
                .setContentTitle(title)
                .setContentText(words)
                .setStyle(new Notification.BigTextStyle().bigText(words))
                .setContentIntent(open(app))
                .setAutoCancel(true)
                .build());
        });
    }

    /** Lamma is open: everything told is there to see. */
    static void seen(NotificationManager notices) {
        for (StatusBarNotification n : notices.getActiveNotifications()) if (n.getId() == TOLD) notices.cancel(n.getTag(), TOLD);
    }

    /** The evening's hour: awake long enough for Rust to ring. False when this isn't running. */
    static boolean hour() {
        WaitService now = running;
        if (now != null) now.awake.acquire(20_000);
        return now != null;
    }

    /** After every tick: whether a film moves. */
    static void moving(boolean moves) {
        WaitService now = running;
        if (now == null) return;
        if (moves) now.awake.acquire(AWAKE);
        else if (now.awake.isHeld()) now.awake.release();
    }

    /** Any thread, from Rust. */
    static void reachable(Context app, boolean now) {
        main.post(() -> {
            reachable = now;
            if (now && Native.window != null) Native.window.askToNotify();
            check(app);
        });
    }

    /** Main thread: Lamma left the screen, or is back on it. */
    static void away(Context app, boolean now) {
        if (!now) enough = false;
        check(app);
    }

    /** Main thread. */
    static void offline() {
        enough = true;
        if (running != null) check(running.getApplicationContext());
    }

    private static void check(Context app) {
        boolean friends = reachable && !enough && app.getSystemService(NotificationManager.class).areNotificationsEnabled();
        boolean want = RoomService.isAway() && (film != null || friends);
        if (running != null) {
            if (want) running.stand();
            else running.stopSelf();
        }
        if (!want || running != null) return;
        try {
            app.startForegroundService(new Intent(app, WaitService.class));
        } catch (RuntimeException e) {
            Log.w("Lamma", "friends cannot reach Lamma in the background: " + e.getClass().getSimpleName());
        }
    }

    @Override public void onCreate() {
        super.onCreate();
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lamma:film");
        awake.setReferenceCounted(false);
        running = this;
        channels(getSystemService(NotificationManager.class));
        stand();
        RoomService.soon();
    }

    private static void channels(NotificationManager notices) {
        NotificationChannel friends = new NotificationChannel(CHANNEL, "Waiting for friends", NotificationManager.IMPORTANCE_LOW);
        friends.setDescription("Shows that friends can ask you over while Lamma is closed");
        NotificationChannel films = new NotificationChannel(FILMS, "Tonight's film", NotificationManager.IMPORTANCE_LOW);
        films.setDescription("How far the film is, and when everyone has it");
        NotificationChannel evenings = new NotificationChannel(EVENINGS, "Tonight", NotificationManager.IMPORTANCE_DEFAULT);
        evenings.setDescription("A friend asks who is in tonight, or a copy will be late");
        friends.setShowBadge(false);
        films.setShowBadge(false);
        notices.createNotificationChannels(List.of(friends, films, evenings));
    }

    private static PendingIntent open(Context app) {
        Intent open = new Intent(app, MainActivity.class).setAction(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        return PendingIntent.getActivity(app, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification.Action button(String words, String extra, int what) {
        Intent press = new Intent(this, WaitService.class).putExtra(extra, what);
        return new Notification.Action.Builder((Icon) null, words, PendingIntent.getService(this, what, press, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT)).build();
    }

    /** Puts the notification up, or changes it. While it stands Android keeps us running. */
    private void stand() {
        Film f = film;
        Notification.Builder n = new Notification.Builder(this, f == null ? CHANNEL : FILMS)
            .setSmallIcon(R.drawable.ic_notice)
            .setContentTitle(f == null ? "Friends can ask you over" : f.title)
            .setContentIntent(open(this))
            .setShowWhen(false)
            .setOnlyAlertOnce(true)
            .setOngoing(true);
        if (f == null) n.addAction(button("Go offline", OFFLINE, 0));
        else {
            n.setContentText(f.words).setColor(0xFFFFB547);
            if (f.part >= 0) n.setProgress(100, f.part, false);
            if (f.firstIs != 0) n.addAction(button(f.first, FILM, f.firstIs));
            if (f.secondIs != 0) n.addAction(button(f.second, FILM, f.secondIs));
        }
        Notification card = n.build();
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(CARD, card, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(CARD, card);
        } catch (RuntimeException e) {
            Log.w("Lamma", "friends cannot reach Lamma in the background: " + e.getClass().getSimpleName());
        }
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        if (intent != null && intent.hasExtra(OFFLINE)) offline();
        else if (intent != null && intent.hasExtra(FILM)) Native.noticed(intent.getIntExtra(FILM, 0));
        // Back on the screen before this had begun.
        else if (!RoomService.isAway()) stopSelf();
        return START_NOT_STICKY;
    }

    @Override public void onTaskRemoved(Intent root) { offline(); }

    @Override public void onDestroy() {
        running = null;
        if (awake.isHeld()) awake.release();
        super.onDestroy();
        // Left again while this one was ending.
        check(getApplicationContext());
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
