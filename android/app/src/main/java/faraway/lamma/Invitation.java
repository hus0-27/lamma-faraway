package faraway.lamma;

import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.service.notification.StatusBarNotification;
import android.view.WindowManager;

/**
 * A friend asks us over while Lamma is off the screen: rings like a call. On a locked phone
 * Android opens Lamma on its invitation (rust/src/invite.rs); in use, it shows a notice to press.
 */
final class Invitation {
    /** The friend's id, in what opens the window. */
    static final String FROM = "calling";
    private static final String CHANNEL = "invitations";
    private static final int CARD = 2;

    private static final Handler main = new Handler(Looper.getMainLooper());
    /** The window may show in front of the lock screen, for this invitation alone. */
    private static boolean overLock;

    /** Any thread. `scene`: it may take the whole screen. */
    static void ring(Context app, String from, String title, String words, boolean scene) {
        main.post(() -> {
            // Somebody came back to Lamma meanwhile, and sees it there.
            if (!RoomService.isAway()) return;
            NotificationManager notices = app.getSystemService(NotificationManager.class);
            NotificationChannel channel = new NotificationChannel(CHANNEL, "Invitations", NotificationManager.IMPORTANCE_HIGH);
            channel.setDescription("A friend asks you over to their room");
            notices.createNotificationChannel(channel);

            Intent open = new Intent(app, MainActivity.class).putExtra(FROM, from).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            PendingIntent press = PendingIntent.getActivity(app, from.hashCode(), open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            Notification.Builder n = new Notification.Builder(app, CHANNEL)
                .setSmallIcon(R.drawable.ic_notice)
                .setColor(0xFFFFB547)
                .setContentTitle(title)
                .setContentText(words)
                .setContentIntent(press)
                .setCategory(Notification.CATEGORY_CALL)
                .setAutoCancel(true);
            if (scene) {
                n.setFullScreenIntent(press, true);
                overLock = true;
                if (Native.window != null) lockScreen(Native.window);
            }
            notices.notify(from, CARD, n.build());
        });
    }

    /** Main thread: Lamma is on the screen, where the invitation is now. */
    static void seen(Context app) {
        NotificationManager notices = app.getSystemService(NotificationManager.class);
        for (StatusBarNotification n : notices.getActiveNotifications()) if (n.getId() == CARD) notices.cancel(n.getTag(), CARD);
    }

    /** Main thread: lets this window in front of the lock screen while an invitation asks for it, and no longer. */
    static void lockScreen(MainActivity window) {
        if (Build.VERSION.SDK_INT >= 27) {
            window.setShowWhenLocked(overLock);
            window.setTurnScreenOn(overLock);
        } else {
            int flags = WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON;
            if (overLock) window.getWindow().addFlags(flags);
            else window.getWindow().clearFlags(flags);
        }
    }

    /** Main thread: answered, or over. The room itself is only for whoever can unlock the phone. */
    static void over(MainActivity window, boolean join) {
        seen(window);
        Runnable lock = () -> {
            overLock = false;
            lockScreen(window);
        };
        KeyguardManager guard = window.getSystemService(KeyguardManager.class);
        if (!join || !guard.isKeyguardLocked()) {
            lock.run();
            return;
        }
        guard.requestDismissKeyguard(window, new KeyguardManager.KeyguardDismissCallback() {
            @Override public void onDismissSucceeded() { lock.run(); }
            @Override public void onDismissCancelled() { lock.run(); }
            @Override public void onDismissError() { lock.run(); }
        });
    }

    private Invitation() {}
}
