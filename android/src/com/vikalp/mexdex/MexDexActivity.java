// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

package com.vikalp.mexdex;

import android.app.NativeActivity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.hardware.usb.UsbConstants;
import android.hardware.usb.UsbDevice;
import android.hardware.usb.UsbDeviceConnection;
import android.hardware.usb.UsbEndpoint;
import android.hardware.usb.UsbInterface;
import android.hardware.usb.UsbManager;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.provider.Settings;
import android.view.KeyEvent;

import java.util.HashMap;

public class MexDexActivity extends NativeActivity {
    static {
        System.loadLibrary("mexdex_android");
    }

    private static final String ACTION_USB_PERMISSION = "com.vikalp.mexdex.USB_PERMISSION";

    private native void nativeInitBridge();
    private static native void nativeOnConnectionChanged(boolean connected, String status);
    private static native void nativeOnSerialBytes(byte[] data);

    private UsbManager usbManager;
    private volatile boolean usbRunning = false;
    private Thread usbThread;
    private UsbDeviceConnection usbConnection;

    private final BroadcastReceiver usbReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            String action = intent.getAction();
            if (ACTION_USB_PERMISSION.equals(action)) {
                UsbDevice device = intent.getParcelableExtra(UsbManager.EXTRA_DEVICE);
                if (intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false) && device != null) {
                    openCdcDevice(device);
                } else {
                    nativeOnConnectionChanged(false, "USB permission denied");
                }
            } else if (UsbManager.ACTION_USB_DEVICE_DETACHED.equals(action)) {
                stopUsbReader("USB device detached");
            } else if (UsbManager.ACTION_USB_DEVICE_ATTACHED.equals(action)) {
                mexdexRequestUsb();
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        usbManager = (UsbManager) getSystemService(Context.USB_SERVICE);
        nativeInitBridge();

        IntentFilter filter = new IntentFilter();
        filter.addAction(ACTION_USB_PERMISSION);
        filter.addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED);
        filter.addAction(UsbManager.ACTION_USB_DEVICE_DETACHED);
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(usbReceiver, filter, Context.RECEIVER_EXPORTED);
        } else {
            registerReceiver(usbReceiver, filter);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        nativeInitBridge();
    }

    @Override
    protected void onDestroy() {
        stopUsbReader("Activity destroyed");
        try {
            unregisterReceiver(usbReceiver);
        } catch (IllegalArgumentException ignored) {}
        super.onDestroy();
    }

    // ---- Called from Rust via JNI ----

    public String mexdexGetFilesDir() {
        return getFilesDir().getAbsolutePath();
    }

    public void mexdexOpenAccessibilitySettings() {
        Intent intent = new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(intent);
    }

    public boolean mexdexOpenUrl(String url) {
        try {
            Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(intent);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    public boolean mexdexOpenApp(String packageName) {
        try {
            PackageManager pm = getPackageManager();
            Intent launch = pm.getLaunchIntentForPackage(packageName);
            if (launch == null) {
                return false;
            }
            launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(launch);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    public boolean mexdexTakeSelfie() {
        try {
            Intent cam = new Intent(MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA);
            cam.putExtra("android.intent.extras.CAMERA_FACING", 1);
            cam.putExtra("android.intent.extras.LENS_FACING_FRONT", 1);
            cam.putExtra("android.intent.extra.USE_FRONT_CAMERA", true);
            cam.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(cam);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    public boolean mexdexSendKey(int keyCode, int metaState) {
        AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        if (am != null) {
            if (keyCode == KeyEvent.KEYCODE_VOLUME_UP) {
                am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_RAISE, AudioManager.FLAG_SHOW_UI);
                return true;
            }
            if (keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
                am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_LOWER, AudioManager.FLAG_SHOW_UI);
                return true;
            }
            if (keyCode == KeyEvent.KEYCODE_VOLUME_MUTE) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                    am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_TOGGLE_MUTE, AudioManager.FLAG_SHOW_UI);
                }
                return true;
            }
            if (keyCode == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE
                    || keyCode == KeyEvent.KEYCODE_MEDIA_NEXT
                    || keyCode == KeyEvent.KEYCODE_MEDIA_PREVIOUS) {
                long now = SystemClock.uptimeMillis();
                am.dispatchMediaKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0));
                am.dispatchMediaKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0));
                return true;
            }
        }
        return MexDexAccessibilityService.dispatchKeyOrGlobal(keyCode, metaState);
    }

    public boolean mexdexTypeText(String text) {
        return MexDexAccessibilityService.typeTextIntoFocused(text);
    }

    public void mexdexRequestUsb() {
        if (usbManager == null) {
            nativeOnConnectionChanged(false, "USB Host unsupported");
            return;
        }
        HashMap<String, UsbDevice> map = usbManager.getDeviceList();
        if (map == null || map.isEmpty()) {
            nativeOnConnectionChanged(false, "No USB OTG device attached");
            return;
        }
        UsbDevice chosen = null;
        for (UsbDevice dev : map.values()) {
            int vid = dev.getVendorId();
            if (vid == 0x2886 || vid == 0x2341 || vid == 0x2E8A || vid == 0x1A86 || vid == 0x10C4) {
                chosen = dev;
                break;
            }
            chosen = dev;
        }
        if (chosen == null) {
            nativeOnConnectionChanged(false, "No compatible USB serial device");
            return;
        }
        if (usbManager.hasPermission(chosen)) {
            openCdcDevice(chosen);
        } else {
            Intent permIntent = new Intent(ACTION_USB_PERMISSION);
            permIntent.setPackage(getPackageName());
            PendingIntent pi = PendingIntent.getBroadcast(
                    this,
                    0,
                    permIntent,
                    PendingIntent.FLAG_MUTABLE
            );
            usbManager.requestPermission(chosen, pi);
            nativeOnConnectionChanged(false, "Requesting USB permission…");
        }
    }

    private void openCdcDevice(UsbDevice dev) {
        stopUsbReader(null);
        UsbInterface dataIf = null;
        UsbInterface ctrlIf = null;
        UsbEndpoint epIn = null;
        UsbEndpoint epOut = null;

        for (int i = 0; i < dev.getInterfaceCount(); i++) {
            UsbInterface iface = dev.getInterface(i);
            if (iface.getInterfaceClass() == UsbConstants.USB_CLASS_COMM && ctrlIf == null) {
                ctrlIf = iface;
            }
            if (iface.getInterfaceClass() == UsbConstants.USB_CLASS_CDC_DATA || dataIf == null) {
                for (int e = 0; e < iface.getEndpointCount(); e++) {
                    UsbEndpoint ep = iface.getEndpoint(e);
                    if (ep.getType() == UsbConstants.USB_ENDPOINT_XFER_BULK) {
                        if (ep.getDirection() == UsbConstants.USB_DIR_IN) {
                            epIn = ep;
                            dataIf = iface;
                        } else if (ep.getDirection() == UsbConstants.USB_DIR_OUT) {
                            epOut = ep;
                        }
                    }
                }
            }
        }

        if (dataIf == null || epIn == null) {
            nativeOnConnectionChanged(false, "Device has no CDC bulk IN endpoint");
            return;
        }

        UsbDeviceConnection conn = usbManager.openDevice(dev);
        if (conn == null) {
            nativeOnConnectionChanged(false, "Failed to open USB device");
            return;
        }
        if (ctrlIf != null) conn.claimInterface(ctrlIf, true);
        if (!conn.claimInterface(dataIf, true)) {
            conn.close();
            nativeOnConnectionChanged(false, "Failed to claim USB CDC interface");
            return;
        }

        // Configure 115200 8N1 (little-endian baud) + assert DTR/RTS (0x03) for RP2040 TinyUSB CDC
        int baud = 115200;
        byte[] lineCoding = new byte[]{
                (byte) (baud & 0xff),
                (byte) ((baud >> 8) & 0xff),
                (byte) ((baud >> 16) & 0xff),
                (byte) ((baud >> 24) & 0xff),
                0, // 1 stop bit
                0, // no parity
                8  // 8 data bits
        };
        int ctrlIndex = ctrlIf != null ? ctrlIf.getId() : dataIf.getId();
        conn.controlTransfer(0x21, 0x20, 0, ctrlIndex, lineCoding, lineCoding.length, 1000);
        conn.controlTransfer(0x21, 0x22, 0x03, ctrlIndex, null, 0, 1000);

        if (epOut != null) {
            byte[] ping = "PING\n".getBytes();
            conn.bulkTransfer(epOut, ping, ping.length, 200);
        }

        usbConnection = conn;
        usbRunning = true;
        final UsbEndpoint readEp = epIn;
        final String devName = dev.getProductName() != null ? dev.getProductName() : dev.getDeviceName();
        nativeOnConnectionChanged(true, "Connected: " + devName + " @ 115200");

        usbThread = new Thread(() -> {
            byte[] buf = new byte[512];
            while (usbRunning) {
                int n = conn.bulkTransfer(readEp, buf, buf.length, 100);
                if (n > 0) {
                    byte[] copy = new byte[n];
                    System.arraycopy(buf, 0, copy, 0, n);
                    nativeOnSerialBytes(copy);
                }
            }
        }, "MexDexUsbReader");
        usbThread.start();
    }

    private void stopUsbReader(String reason) {
        usbRunning = false;
        if (usbThread != null) {
            try {
                usbThread.join(250);
            } catch (InterruptedException ignored) {}
            usbThread = null;
        }
        if (usbConnection != null) {
            try {
                usbConnection.close();
            } catch (Exception ignored) {}
            usbConnection = null;
        }
        if (reason != null) {
            nativeOnConnectionChanged(false, reason);
        }
    }
}
