// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

package com.vikalp.mexdex;

import android.accessibilityservice.AccessibilityService;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;

public class MexDexAccessibilityService extends AccessibilityService {
    private static volatile MexDexAccessibilityService instance = null;

    @Override
    protected void onServiceConnected() {
        super.onServiceConnected();
        instance = this;
    }

    @Override
    public void onDestroy() {
        super.onDestroy();
        if (instance == this) {
            instance = null;
        }
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {}

    @Override
    public void onInterrupt() {}

    public static boolean isRunning() {
        return instance != null;
    }

    public static boolean dispatchKeyOrGlobal(int keyCode, int metaState) {
        MexDexAccessibilityService svc = instance;
        if (svc == null) {
            return false;
        }
        // Map common keys & shortcuts cleanly to Android Accessibility global actions
        if (keyCode == KeyEvent.KEYCODE_ESCAPE) {
            return svc.performGlobalAction(GLOBAL_ACTION_BACK);
        }
        if (keyCode == KeyEvent.KEYCODE_HOME && metaState == 0) {
            return svc.performGlobalAction(GLOBAL_ACTION_HOME);
        }
        if (keyCode == KeyEvent.KEYCODE_TAB && (metaState & (KeyEvent.META_ALT_ON | KeyEvent.META_META_ON)) != 0) {
            return svc.performGlobalAction(GLOBAL_ACTION_RECENTS);
        }
        if (keyCode == KeyEvent.KEYCODE_SYSRQ) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                return svc.performGlobalAction(GLOBAL_ACTION_TAKE_SCREENSHOT);
            }
        }
        if (keyCode == KeyEvent.KEYCODE_ENTER || keyCode == KeyEvent.KEYCODE_SPACE) {
            AccessibilityNodeInfo root = svc.getRootInActiveWindow();
            if (root != null) {
                AccessibilityNodeInfo focused = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
                if (focused != null) {
                    boolean clicked = focused.performAction(AccessibilityNodeInfo.ACTION_CLICK);
                    if (clicked) return true;
                }
            }
        }
        return false;
    }

    public static boolean typeTextIntoFocused(String text) {
        MexDexAccessibilityService svc = instance;
        if (svc == null) {
            return false;
        }
        AccessibilityNodeInfo root = svc.getRootInActiveWindow();
        if (root == null) {
            return false;
        }
        AccessibilityNodeInfo focused = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
        if (focused == null) {
            return false;
        }
        CharSequence existing = focused.getText();
        String combined = (existing != null ? existing.toString() : "") + text;
        Bundle args = new Bundle();
        args.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, combined);
        return focused.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args);
    }
}
