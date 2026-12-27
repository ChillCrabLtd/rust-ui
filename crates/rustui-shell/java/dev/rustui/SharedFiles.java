package dev.rustui;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/** Gives other apps the files that the user shares with them, which are copies in one folder. */
public final class SharedFiles extends ContentProvider {
    private static File folder(Context context) {
        return new File(context.getCacheDir(), "shared");
    }

    /** Copies a file to where other apps can be given it. */
    public static Uri address(Context context, File file) {
        File own = new File(folder(context), Long.toString(System.nanoTime(), 36));
        try {
            Files.createDirectories(own.toPath());
            Files.copy(file.toPath(), new File(own, file.getName()).toPath(), StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException e) {
            throw new IllegalArgumentException("cannot share " + file, e);
        }
        return new Uri.Builder().scheme("content").authority(context.getPackageName() + ".shared").appendPath(own.getName()).appendPath(file.getName())
                .build();
    }

    /** An empty file that another app, such as the camera, can write to. */
    public static File empty(Context context, String name) throws IOException {
        File own = new File(folder(context), Long.toString(System.nanoTime(), 36));
        Files.createDirectories(own.toPath());
        File file = new File(own, name);
        file.createNewFile();
        return file;
    }

    /** The address of a file that {@link #empty} made. */
    public static Uri addressOf(Context context, File file) {
        return new Uri.Builder().scheme("content").authority(context.getPackageName() + ".shared").appendPath(file.getParentFile().getName())
                .appendPath(file.getName()).build();
    }

    /** The kind of a file by its name, such as {@code image/png}. */
    public static String type(String name) {
        int dot = name.lastIndexOf('.');
        String type = dot < 0 ? null : MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substring(dot + 1).toLowerCase());
        return type == null ? "application/octet-stream" : type;
    }

    private File file(Uri address) throws FileNotFoundException {
        File file = folder(getContext());
        for (String part : address.getPathSegments()) {
            if (part.equals("..") || part.contains("/")) {
                throw new FileNotFoundException(address.toString());
            }
            file = new File(file, part);
        }
        return file;
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri address, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(address), ParcelFileDescriptor.parseMode(mode));
    }

    @Override
    public String getType(Uri address) {
        return type(String.valueOf(address.getLastPathSegment()));
    }

    @Override
    public Cursor query(Uri address, String[] columns, String where, String[] arguments, String order) {
        String[] wanted = columns == null ? new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE} : columns;
        Object[] row = new Object[wanted.length];
        for (int i = 0; i < wanted.length; i++) {
            try {
                row[i] = wanted[i].equals(OpenableColumns.DISPLAY_NAME) ? address.getLastPathSegment()
                        : wanted[i].equals(OpenableColumns.SIZE) ? (Object) file(address).length() : null;
            } catch (FileNotFoundException e) {
                return null;
            }
        }
        MatrixCursor cursor = new MatrixCursor(wanted, 1);
        cursor.addRow(row);
        return cursor;
    }

    @Override
    public Uri insert(Uri address, ContentValues values) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri address, String where, String[] arguments) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri address, ContentValues values, String where, String[] arguments) {
        throw new UnsupportedOperationException();
    }
}
