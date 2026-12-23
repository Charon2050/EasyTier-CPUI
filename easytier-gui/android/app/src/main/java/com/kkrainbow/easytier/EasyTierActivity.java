package com.kkrainbow.easytier;

import android.content.Intent;
import android.net.VpnService;
import android.os.Build;
import android.os.Bundle;
import dev.cpui.CpuiActivity;

/**
 * EasyTier Android entry activity extending CPUI's {@link CpuiActivity}.
 * Bridges Android VpnService permission & TUN lifecycle with the Rust core.
 */
public class EasyTierActivity extends CpuiActivity {
    private static final int VPN_REQUEST_CODE = 0xEA51;

    private String pendingIpv4 = "";
    private String pendingRoutes = "";
    private String pendingDns = "";
    private int pendingMtu = 1380;

    static {
        System.loadLibrary("easytier_gui");
    }

    private native void nativeRegisterActivity(String filesDir);

    public static native void nativeOnVpnFdReady(int fd);

    public static native void nativeOnVpnStopped();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        nativeRegisterActivity(getFilesDir().getAbsolutePath());
    }

    /** Called from Rust over JNI when an instance needs an Android VPN TUN interface. */
    public void requestStartVpnFromNative(String ipv4Csv, String routesCsv, String dns, int mtu) {
        runOnUiThread(() -> {
            pendingIpv4 = ipv4Csv != null ? ipv4Csv : "";
            pendingRoutes = routesCsv != null ? routesCsv : "";
            pendingDns = dns != null ? dns : "";
            pendingMtu = mtu > 0 ? mtu : 1380;

            Intent prepare = VpnService.prepare(this);
            if (prepare != null) {
                startActivityForResult(prepare, VPN_REQUEST_CODE);
            } else {
                launchVpnService();
            }
        });
    }

    /** Called from Rust over JNI when all TUN networks have stopped. */
    public void stopVpnFromNative() {
        runOnUiThread(() -> {
            Intent intent = new Intent(this, EasyTierVpnService.class);
            intent.setAction(EasyTierVpnService.ACTION_STOP);
            startService(intent);
        });
    }

    @Override
    @SuppressWarnings("deprecation")
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == VPN_REQUEST_CODE && resultCode == RESULT_OK) {
            launchVpnService();
        }
    }

    private void launchVpnService() {
        Intent intent = new Intent(this, EasyTierVpnService.class);
        intent.setAction(EasyTierVpnService.ACTION_START);
        intent.putExtra(EasyTierVpnService.EXTRA_IPV4_CSV, pendingIpv4);
        intent.putExtra(EasyTierVpnService.EXTRA_ROUTES_CSV, pendingRoutes);
        intent.putExtra(EasyTierVpnService.EXTRA_DNS, pendingDns);
        intent.putExtra(EasyTierVpnService.EXTRA_MTU, pendingMtu);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            startForegroundService(intent);
        } else {
            startService(intent);
        }
    }
}
