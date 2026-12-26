package faraway.lamma;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

/**
 * Keeps a room alive while Lamma is off the screen: the film goes on as sound, with its
 * buttons on a notification and the lock screen. It runs from entering a room to leaving it.
 * While nothing is drawn it calls Native.tick() in place of the frames (rust/src/behind.rs).
 */
public class RoomService extends Service {
    private static final String CHANNEL = "room";
    private static final int CARD = 1;
    /** Between two ticks. A press on the notification comes sooner, through Native.wake(). */
    private static final long BEAT = 250;
    /** Outside a room there is only an invitation to wait for, and that comes through Native.wake(). */
    private static final long REST = 5 * 60_000;
    /** The same with tonight's film on its way: while it moves, and while it waits for something. */
    private static final long MOVES = 1000, WAITS = 15_000;
    /** A paused film nobody returns to may sleep after this long; a playing one renews it. */
    private static final long AWAKE = 10 * 60_000;

    /** As Rust counts them (`Press::from_number`). */
    private static final int PLAY = 1, PAUSE = 2, BACK = 3, AHEAD = 4, SYNC = 5, TO = 6;

    /** What the notification says. */
    record Card(String title, String with, String poster, boolean on, boolean playing, long at, long length) {}

    private static final Handler main = new Handler(Looper.getMainLooper());
    private static Card card;
    private static volatile RoomService running;
    private static volatile boolean away;
    /** Its own thread while away; never the main one, which must not wait for the film. */
    private static final Handler room;
    static {
        HandlerThread thread = new HandlerThread("room");
        thread.start();
        room = new Handler(thread.getLooper());
    }

    private MediaSession session;
    private PowerManager.WakeLock awake;
    private AudioFocusRequest wish;
    /** We asked for the speaker and have not given it back. */
    private boolean asked;
    /** Another app took the speaker for good: it keeps it until our own person comes back. */
    private boolean taken;
    private String posterOf = "";
    private Bitmap poster;

    // --- From Rust and the window ---

    /** Any thread: we are in a room, and this is true now. */
    static void show(Context app, Card now) {
        main.post(() -> {
            card = now;
            main.removeCallbacks(over);
            if (running != null) running.update();
            else {
                try {
                    app.startForegroundService(new Intent(app, RoomService.class));
                } catch (RuntimeException e) {
                    // Android lets nobody start one from the background. The room works until Android stops it.
                    Log.w("Lamma", "the room cannot stay open in the background: " + e.getClass().getSimpleName());
                }
            }
        });
    }

    private static final Runnable over = () -> { if (running != null) running.stopSelf(); };

    /** Any thread: the room is over. A little later, so our goodbye still reaches the others. */
    static void end() {
        main.post(() -> {
            card = null;
            if (running != null) running.quieten();
            main.removeCallbacks(over);
            main.postDelayed(over, 1500);
        });
    }

    /** Main thread: Lamma left the screen, or is back on it. */
    static void away(boolean now) {
        away = now;
        Native.away(now);
        room.removeCallbacks(tick);
        if (now) {
            // Paused, too: the room must outlast a screen that goes dark for a few minutes.
            if (running != null) running.awake.acquire(AWAKE);
            soon();
        } else if (running != null) {
            if (running.awake.isHeld()) running.awake.release();
            running.taken = false;
            running.listen();
        }
        WaitService.away(Native.app, now);
    }

    /** Any thread: something happened while nothing is drawn. Whether anyone looks at it. */
    static boolean soon() {
        // With neither service Android puts us to sleep anyway.
        if (!away || (running == null && WaitService.running == null)) return false;
        room.removeCallbacks(tick);
        // A moment for more to arrive: one tick takes it all.
        return room.postDelayed(tick, 50);
    }

    static boolean isAway() { return away; }

    private static final Runnable tick = new Runnable() {
        @Override public void run() {
            if (!away || (running == null && WaitService.running == null)) return;
            // Before the tick, not after: a wake during it must bring the next one sooner, or
            // Rust goes on believing that one is on its way.
            room.removeCallbacks(this);
            room.postDelayed(this, running != null ? BEAT : REST);
            int now = Native.tick();
            RoomService r = running;
            if (r != null && (now & 1) != 0) r.awake.acquire(AWAKE);
            if (r != null) return;
            WaitService.moving((now & 1) != 0);
            if ((now & 6) != 0) room.postDelayed(this, (now & 3) != 0 ? MOVES : WAITS);
        }
    };

    // --- The service ---

    @Override public void onCreate() {
        super.onCreate();
        running = this;
        NotificationChannel channel = new NotificationChannel(CHANNEL, "Watching together", NotificationManager.IMPORTANCE_LOW);
        channel.setDescription("What your room is watching, while Lamma is in the background");
        channel.setShowBadge(false);
        getSystemService(NotificationManager.class).createNotificationChannel(channel);

        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lamma:room");
        awake.setReferenceCounted(false);
        AudioAttributes film = new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build();
        wish = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(film).setAcceptsDelayedFocusGain(true).setOnAudioFocusChangeListener(this::speaker, main).build();

        session = new MediaSession(this, "Lamma");
        session.setPlaybackToLocal(film);
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { press(PLAY, 0); }
            @Override public void onPause() { press(PAUSE, 0); }
            @Override public void onRewind() { press(BACK, 0); }
            @Override public void onFastForward() { press(AHEAD, 0); }
            @Override public void onSeekTo(long ms) { press(TO, ms); }
            @Override public void onCustomAction(String action, Bundle extras) { press(Integer.parseInt(action), 0); }
        }, main);

        soon();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        // Android wants the notification within seconds of every start, even for a room already over.
        stand();
        if (card == null) stopSelf();
        else {
            int what = intent == null ? 0 : intent.getIntExtra("press", 0);
            if (what != 0) press(what, 0);
            update();
        }
        return START_NOT_STICKY;
    }

    @Override public IBinder onBind(Intent intent) { return null; }

    /** Swiped away from the recent apps: we leave the room, and say so. */
    @Override public void onTaskRemoved(Intent root) {
        WaitService.offline();
        Native.swiped();
    }

    @Override public void onDestroy() {
        running = null;
        quieten();
        session.release();
        super.onDestroy();
        // A new room was entered while this one was ending.
        Card next = card;
        if (next != null) show(getApplicationContext(), next);
    }

    private void press(int what, long ms) {
        // Pressing play here means: I am listening again.
        if (what == PLAY) taken = false;
        Native.press(what, ms);
        listen();
    }

    private void update() {
        Card c = card;
        if (c == null) return;
        listen();
        if (!c.poster.equals(posterOf)) {
            posterOf = c.poster;
            poster = c.poster.isEmpty() ? null : BitmapFactory.decodeFile(c.poster);
        }
        MediaMetadata.Builder about = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, c.title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, c.with);
        if (c.length > 0) about.putLong(MediaMetadata.METADATA_KEY_DURATION, c.length);
        if (poster != null) about.putBitmap(MediaMetadata.METADATA_KEY_ART, poster);
        session.setMetadata(about.build());
        long can = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
            | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_REWIND | PlaybackState.ACTION_FAST_FORWARD;
        // Android 13 and newer draw the buttons from this list, older ones from the notification's.
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(can)
            .setState(c.playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, c.at, c.playing ? 1f : 0f)
            .addCustomAction("" + BACK, "Back 10 seconds", R.drawable.ic_back10)
            .addCustomAction("" + AHEAD, "Ahead 10 seconds", R.drawable.ic_ahead10)
            .addCustomAction("" + SYNC, "Sync everyone", R.drawable.ic_sync)
            .build());
        session.setActive(c.on);
        stand();
    }

    /** Puts the notification up, or changes it. While it stands Android keeps us running. */
    private void stand() {
        try {
            Notification now = notification();
            if (Build.VERSION.SDK_INT >= 29) startForeground(CARD, now, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            else startForeground(CARD, now);
        } catch (RuntimeException e) {
            Log.w("Lamma", "the room cannot stay open in the background: " + e.getClass().getSimpleName());
        }
    }

    private Notification notification() {
        Card c = card;
        Intent open = new Intent(this, MainActivity.class).setAction(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        Notification.Builder n = new Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notice)
            .setContentTitle(c == null ? getString(R.string.name) : c.title)
            .setContentText(c == null ? null : c.with)
            .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setShowWhen(false)
            .setOngoing(true);
        if (poster != null) n.setLargeIcon(poster);
        if (c != null && c.on) {
            n.addAction(button(BACK, R.drawable.ic_back10, "Back 10 seconds"));
            n.addAction(c.playing ? button(PAUSE, R.drawable.ic_pause, "Pause") : button(PLAY, R.drawable.ic_play, "Play"));
            n.addAction(button(AHEAD, R.drawable.ic_ahead10, "Ahead 10 seconds"));
            n.addAction(button(SYNC, R.drawable.ic_sync, "Sync everyone"));
            n.setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2));
        }
        return n.build();
    }

    private Notification.Action button(int what, int icon, String words) {
        Intent press = new Intent(this, RoomService.class).putExtra("press", what);
        PendingIntent sent = PendingIntent.getService(this, what, press, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), words, sent).build();
    }

    // --- The speaker ---

    /** Asks for the speaker while the film plays, and gives it back when it does not. */
    private void listen() {
        AudioManager audio = getSystemService(AudioManager.class);
        boolean want = card != null && card.playing && !taken;
        if (want && !asked) {
            asked = true;
            // Not now (a call, say): silent here until Android says otherwise. The room plays on.
            Native.quiet(audio.requestAudioFocus(wish) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED);
        } else if (!want && asked) {
            asked = false;
            audio.abandonAudioFocusRequest(wish);
        }
    }

    private void speaker(int change) {
        switch (change) {
            case AudioManager.AUDIOFOCUS_GAIN -> Native.quiet(false);
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> Native.quiet(true);
            case AudioManager.AUDIOFOCUS_LOSS -> {
                taken = true;
                asked = false;
                Native.quiet(true);
            }
            // Turned down for a moment: Android does that by itself.
            default -> {}
        }
    }

    /** The room is over: no buttons, no speaker, no keeping the phone awake. */
    private void quieten() {
        session.setActive(false);
        listen();
        if (awake.isHeld()) awake.release();
        stopForeground(STOP_FOREGROUND_REMOVE);
    }
}
