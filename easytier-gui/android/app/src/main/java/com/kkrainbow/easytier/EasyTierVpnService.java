package com.kkrainbow.easytier;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.net.VpnService;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.system.OsConstants;

/**
 * Pure Java Android VpnService backing EasyTier's native Rust TUN dataplane.
 */
public class EasyTierVpnService extends VpnService {
    public static final String ACTION_START = "com.kkrainbow.easytier.VPN_START";
    public static final String ACTION_STOP = "com.kkrainbow.easytier.VPN_STOP";
    public static final String EXTRA_IPV4_CSV = "ipv4_csv";
    public static final String EXTRA_ROUTES_CSV = "routes_csv";
    public static final String EXTRA_DNS = "dns";
    public static final String EXTRA_MTU = "mtu";

    private static final String CHANNEL_ID = "easytier_vpn_channel";
    private static final int NOTIFICATION_ID = 1356;

    private ParcelFileDescriptor vpnInterface;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || ACTION_STOP.equals(intent.getAction())) {
            closeTunnel();
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
            return START_NOT_STICKY;
        }

        String ipv4Csv = intent.getStringExtra(EXTRA_IPV4_CSV);
        if (ipv4Csv == null || ipv4Csv.trim().isEmpty()) {
            stopSelf(startId);
            return START_NOT_STICKY;
        }

        startVpnForeground();
        closeTunnel();

        String routesCsv = intent.getStringExtra(EXTRA_ROUTES_CSV);
        String dns = intent.getStringExtra(EXTRA_DNS);
        int mtu = intent.getIntExtra(EXTRA_MTU, 1380);

        Builder builder = new Builder()
                .setSession("EasyTier")
                .setBlocking(false)
                .setMtu(mtu);

        for (String cidr : ipv4Csv.split(",")) {
            String trimmed = cidr.trim();
            if (trimmed.isEmpty()) continue;
            String[] parts = trimmed.split("/");
            if (parts.length == 2) {
                builder.addAddress(parts[0], Integer.parseInt(parts[1]));
            }
        }
        builder.allowFamily(OsConstants.AF_INET6);

        if (dns != null && !dns.trim().isEmpty()) {
            builder.addDnsServer(dns.trim());
        }

        if (routesCsv != null && !routesCsv.trim().isEmpty()) {
            for (String cidr : routesCsv.split(",")) {
                String trimmed = cidr.trim();
                if (trimmed.isEmpty()) continue;
                String[] parts = trimmed.split("/");
                if (parts.length == 2) {
                    builder.addRoute(parts[0], Integer.parseInt(parts[1]));
                }
            }
        }

        try {
            builder.addDisallowedApplication(getPackageName());
        } catch (Exception ignored) {
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false);
        }

        vpnInterface = builder.establish();
        if (vpnInterface != null) {
            EasyTierActivity.nativeOnVpnFdReady(vpnInterface.getFd());
        }
        return START_STICKY;
    }

    @Override
    public void onRevoke() {
        closeTunnel();
        EasyTierActivity.nativeOnVpnStopped();
        stopForeground(STOP_FOREGROUND_REMOVE);
        super.onRevoke();
    }

    @Override
    public void onDestroy() {
        closeTunnel();
        super.onDestroy();
    }

    private void closeTunnel() {
        if (vpnInterface != null) {
            try {
                vpnInterface.close();
            } catch (Exception ignored) {
            }
            vpnInterface = null;
        }
    }

    private void startVpnForeground() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm != null) {
            NotificationChannel ch = new NotificationChannel(
                    CHANNEL_ID,
                    "EasyTier VPN",
                    NotificationManager.IMPORTANCE_LOW);
            nm.createNotificationChannel(ch);
        }

        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        PendingIntent pi = launch != null
                ? PendingIntent.getActivity(
                        this, 0, launch,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE)
                : null;

        Notification.Builder nb = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                ? new Notification.Builder(this, CHANNEL_ID)
                : new Notification.Builder(this);
        nb.setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle("EasyTier")
                .setContentText("Mesh VPN is active")
                .setOngoing(true);
        if (pi != null) {
            nb.setContentIntent(pi);
        }

        Notification notification = nb.build();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(NOTIFICATION_ID, notification);
        }
    }
}
