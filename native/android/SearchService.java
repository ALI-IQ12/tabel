package iq.school.timetable;

import android.app.*;
import android.content.*;
import android.content.pm.ServiceInfo;
import android.os.*;
import android.graphics.drawable.Icon;
import java.util.concurrent.atomic.AtomicInteger;

/** One user-initiated, offline timetable run. Never starts at boot. */
public final class SearchService extends Service {
    private static final String CHANNEL = "jadwali_search";
    private static final int LIVE = 116, RESULT = 117;
    private static volatile Session current;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private PowerManager.WakeLock wake;
    private Session shown;
    private String last = "";
    private long refreshed;
    private int lastPhase;
    private static int nextId;

    // Stored by Rust as a global JNI reference. No Activity is retained.
    public static final class Session {
        final int id = ++nextId;
        final AtomicInteger command = new AtomicInteger();
        volatile int done, total, phase = 1;
        volatile String detail = "";
        volatile boolean slow, failed;

        public int update(int phase, int done, int total, String detail) {
            if (failed || current != this) return 8;
            this.detail = detail;
            this.done = done;
            this.total = total;
            this.phase = phase;
            return command.getAndSet(0) | (slow ? 4 : 0);
        }
    }

    public static synchronized Session begin(Activity owner) {
        Session s = new Session();
        current = s;
        try {
            owner.startForegroundService(new Intent(owner, SearchService.class));
        } catch (RuntimeException e) {
            current = null;
            s.failed = true;
        }
        return s;
    }

    @Override public IBinder onBind(Intent i) { return null; }

    private NotificationManager notices() { return getSystemService(NotificationManager.class); }

    @Override public void onCreate() {
        super.onCreate();
        NotificationChannel c = new NotificationChannel(CHANNEL,"توزيع الحصص",NotificationManager.IMPORTANCE_LOW);
        c.setShowBadge(false);
        notices().createNotificationChannel(c);
        wake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Jadwali:Distribution");
        wake.setReferenceCounted(false);
    }

    private Notification.Action action(Session s, int command, String title, int icon) {
        Intent i = new Intent(this,SearchService.class).setAction("search."+s.id+"."+command)
                .putExtra("session",s.id).putExtra("command",command);
        PendingIntent pi = PendingIntent.getService(this,command,i,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(Icon.createWithResource(this,icon), title, pi).build();
    }

    private Notification notification(Session s, boolean finished) {
        boolean paused = s.phase == 2;
        Intent i = new Intent(this, MainActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent open = PendingIntent.getActivity(this,0,i,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
        String count = String.format(new java.util.Locale("ar"), "%d من %d حصة · المتبقي %d", s.done,s.total,Math.max(0,s.total-s.done));
        String title = finished ? "نتيجة التوزيع جاهزة للمراجعة" : paused ? "التوزيع متوقف مؤقتًا" : "توزيع الحصص";
        Notification.Builder b = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_search_status).setContentTitle(title)
                .setContentText(count).setContentIntent(open).setOnlyAlertOnce(true)
                .setStyle(new Notification.BigTextStyle().bigText(count+"\n"+s.detail))
                .setVisibility(Notification.VISIBILITY_PRIVATE).setOngoing(!finished).setAutoCancel(finished);
        if (!finished) {
            if (Build.VERSION.SDK_INT>=31) b.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
            b.setProgress(s.total,s.done,s.total==0)
                .addAction(action(s, paused ? 2 : 1, paused ? "استئناف" : "إيقاف مؤقت",
                        paused ? android.R.drawable.ic_media_play : android.R.drawable.ic_media_pause))
                .addAction(action(s,3,"إنهاء ومراجعة",android.R.drawable.ic_menu_view));
        }
        return b.build();
    }

    @Override public int onStartCommand(Intent i, int flags, int startId) {
        Session s=current;
        if (s==null) { stopSelf(startId); return START_NOT_STICKY; }
        if (i!=null && i.getIntExtra("session",-1)==s.id && s.phase>0)
            s.command.set(i.getIntExtra("command",0));
        if (shown!=s) {
            shown=s;
            notices().cancel(RESULT);
            try {
                Notification n=notification(s,false);
                if (Build.VERSION.SDK_INT>=34) startForeground(LIVE,n,ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
                else startForeground(LIVE,n);
            } catch (RuntimeException e) {
                s.failed=true; stopSelf(startId); return START_NOT_STICKY;
            }
            lastPhase=0;
            handler.removeCallbacks(refresh);
            refresh.run();
        }
        return START_NOT_STICKY;
    }

    private final Runnable refresh = new Runnable() {
        public void run() {
            Session s=shown;
            if (s==null || s!=current) return;
            if (s.phase<=0) {
                synchronized(SearchService.class) {
                    if (s!=current) return;
                    current=null;
                    if (wake.isHeld()) wake.release();
                    stopForeground(STOP_FOREGROUND_REMOVE);
                    if (s.phase==0 && notices().areNotificationsEnabled())
                        notices().notify(RESULT, notification(s,true));
                    stopSelf();
                }
                return;
            }
            PowerManager power=getSystemService(PowerManager.class);
            s.slow=power.isPowerSaveMode() || power.getCurrentThermalStatus()>=PowerManager.THERMAL_STATUS_MODERATE;
            if (s.phase==1 && !wake.isHeld()) wake.acquire(35*60*1000L);
            if (s.phase==2 && wake.isHeld()) wake.release();
            String key=s.done+"/"+s.total+"/"+s.detail;
            long now=SystemClock.elapsedRealtime();
            if (lastPhase!=s.phase || (now-refreshed>=1200 && !key.equals(last))) {
                notices().notify(LIVE,notification(s,false));
                last=key;lastPhase=s.phase;refreshed=now;
            }
            handler.postDelayed(this,400);
        }
    };

    @Override public void onDestroy() {
        handler.removeCallbacks(refresh);
        if (wake!=null && wake.isHeld()) wake.release();
        if (shown!=null && shown.phase>0) shown.failed=true;
        super.onDestroy();
    }
}
