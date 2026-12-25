package org.erotemic.ambition.platform;

import android.view.View;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.androidgamesdk.GameActivity;

public class SafeAreaActivity extends GameActivity {
    private static native void publishInsets(int left, int top, int right, int bottom);

    @Override
    public WindowInsetsCompat onApplyWindowInsets(View view, WindowInsetsCompat insets) {
        WindowInsetsCompat result = super.onApplyWindowInsets(view, insets);
        updateSafeArea(view, insets);
        return result;
    }

    @Override
    public void onGlobalLayout() {
        super.onGlobalLayout();
        if (mSurfaceView != null) {
            updateSafeArea(mSurfaceView, ViewCompat.getRootWindowInsets(mSurfaceView));
        }
    }

    private void updateSafeArea(View surface, WindowInsetsCompat insets) {
        if (insets == null || surface.getWidth() == 0 || surface.getHeight() == 0) {
            return;
        }
        Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars()
                | WindowInsetsCompat.Type.displayCutout()
                | WindowInsetsCompat.Type.mandatorySystemGestures());
        View root = surface.getRootView();
        int[] surfaceLocation = new int[2];
        int[] rootLocation = new int[2];
        surface.getLocationInWindow(surfaceLocation);
        root.getLocationInWindow(rootLocation);
        int x = surfaceLocation[0] - rootLocation[0];
        int y = surfaceLocation[1] - rootLocation[1];

        // Report only the part of each inset that covers the render surface.
        publishInsets(
                Math.max(0, bars.left - x),
                Math.max(0, bars.top - y),
                Math.max(0, x + surface.getWidth() - (root.getWidth() - bars.right)),
                Math.max(0, y + surface.getHeight() - (root.getHeight() - bars.bottom)));
    }
}
