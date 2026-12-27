package dev.rustui.camera;

import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.provider.MediaStore;
import dev.rustui.SharedFiles;
import java.io.File;
import java.io.IOException;

/** Has the camera app of the device take photos. */
final class Photographer {
    private Photographer() {}

    static boolean hasCamera(Context context) {
        return context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY);
    }

    /** An empty file for a photo. */
    static String film(Context context) throws IOException {
        return SharedFiles.empty(context, "photo.jpg").getPath();
    }

    /** Shows the camera, which puts the photo into the file. */
    static Intent take(Context context, String file) {
        Uri address = SharedFiles.addressOf(context, new File(file));
        Intent intent = new Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, address)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        intent.setClipData(ClipData.newRawUri("", address));
        return intent;
    }
}
