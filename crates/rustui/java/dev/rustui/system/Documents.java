package dev.rustui.system;

import android.app.Activity;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.ext.SdkExtensions;
import android.provider.DocumentsContract;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import dev.rustui.SharedFiles;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;

/** Photos and files that the user picks, which come from other apps under an address. */
final class Documents {
    private static final String ANYTHING = "*/*";

    private Documents() {}

    /** Shows photos of these types, no more than {@code limit}; 0 is any number. */
    static Intent photos(String[] types, int limit) {
        boolean picker = Build.VERSION.SDK_INT >= 33
                || Build.VERSION.SDK_INT >= 30 && SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) >= 2;
        if (!picker) {
            return some(new Intent(Intent.ACTION_GET_CONTENT), types, limit != 1);
        }
        Intent intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
        if (types.length == 1) {
            intent.setType(types[0]);
        }
        if (limit != 1) {
            int most = MediaStore.getPickImagesMaxLimit();
            intent.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, limit == 0 ? most : Math.min(limit, most));
        }
        return intent;
    }

    /** Shows files of these types, or folders if there are none. */
    static Intent open(String[] types, boolean several) {
        return types.length == 0 ? new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE) : some(new Intent(Intent.ACTION_OPEN_DOCUMENT), types, several);
    }

    private static Intent some(Intent intent, String[] types, boolean several) {
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(types.length == 1 ? types[0] : ANYTHING);
        if (types.length > 1) {
            intent.putExtra(Intent.EXTRA_MIME_TYPES, types);
        }
        return intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, several);
    }

    /** Asks where to save a file with this name. */
    static Intent save(String name) {
        return new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(SharedFiles.type(name))
                .putExtra(Intent.EXTRA_TITLE, name);
    }

    /** Shows a file in an app that can. */
    static Intent look(Activity activity, String file) {
        return new Intent(Intent.ACTION_VIEW).setDataAndType(SharedFiles.address(activity, new File(file)), SharedFiles.type(file))
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
    }

    /** The addresses in what a picker returns. */
    static String[] picked(Intent result) {
        ClipData several = result == null ? null : result.getClipData();
        if (several != null && several.getItemCount() > 0) {
            String[] all = new String[several.getItemCount()];
            for (int i = 0; i < all.length; i++) {
                all[i] = several.getItemAt(i).getUri().toString();
            }
            return all;
        }
        return result == null || result.getData() == null ? new String[0] : new String[] {result.getData().toString()};
    }

    static byte[] read(Context context, String address) throws IOException {
        try (InputStream in = input(context.getContentResolver(), Uri.parse(address))) {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            pour(in, all);
            return all.toByteArray();
        }
    }

    /** Copies a file, or all that is in a folder, into a folder of the app. Returns where it is there. */
    static String copy(Context context, String address, String folder) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        Uri uri = Uri.parse(address);
        File own = new File(folder, "picked-" + Long.toString(System.nanoTime(), 36));
        if (DocumentsContract.isTreeUri(uri)) {
            Uri top = DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri));
            File copy = new File(own, name(resolver, top));
            copyFolder(resolver, top, copy);
            return copy.getPath();
        }
        File copy = new File(own, name(resolver, uri));
        copyFile(resolver, uri, copy);
        return copy.getPath();
    }

    private static void copyFolder(ContentResolver resolver, Uri folder, File to) throws IOException {
        Files.createDirectories(to.toPath());
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getDocumentId(folder));
        String[] columns = {DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_MIME_TYPE};
        try (Cursor found = resolver.query(children, columns, null, null, null)) {
            while (found != null && found.moveToNext()) {
                Uri child = DocumentsContract.buildDocumentUriUsingTree(folder, found.getString(0));
                File copy = new File(to, name(resolver, child));
                if (DocumentsContract.Document.MIME_TYPE_DIR.equals(found.getString(1))) {
                    copyFolder(resolver, child, copy);
                } else {
                    copyFile(resolver, child, copy);
                }
            }
        }
    }

    private static void copyFile(ContentResolver resolver, Uri from, File to) throws IOException {
        Files.createDirectories(to.getParentFile().toPath());
        try (InputStream in = input(resolver, from); OutputStream out = Files.newOutputStream(to.toPath())) {
            pour(in, out);
        }
    }

    /** Writes a file to where the user wants it, and returns what they called it. */
    static String write(Context context, String file, String address) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        Uri uri = Uri.parse(address);
        try (InputStream in = Files.newInputStream(new File(file).toPath()); OutputStream out = resolver.openOutputStream(uri, "wt")) {
            if (out == null) {
                throw new FileNotFoundException(address);
            }
            pour(in, out);
        }
        return name(resolver, uri);
    }

    private static InputStream input(ContentResolver resolver, Uri address) throws IOException {
        InputStream in = resolver.openInputStream(address);
        if (in == null) {
            throw new FileNotFoundException(address.toString());
        }
        return in;
    }

    private static void pour(InputStream in, OutputStream out) throws IOException {
        byte[] part = new byte[1 << 16];
        for (int count = in.read(part); count >= 0; count = in.read(part)) {
            out.write(part, 0, count);
        }
    }

    /** What the user calls it. Another app says so, which must not lead out of the folder for it. */
    private static String name(ContentResolver resolver, Uri address) {
        String name = null;
        try (Cursor found = resolver.query(address, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (found != null && found.moveToFirst()) {
                name = found.getString(0);
            }
        }
        name = name == null ? "" : name.replace('/', '_').replace('\0', '_');
        return name.isEmpty() || name.equals(".") || name.equals("..") ? "file" : name;
    }
}
