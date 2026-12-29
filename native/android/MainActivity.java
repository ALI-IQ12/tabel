package iq.school.timetable;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.graphics.drawable.GradientDrawable;
import android.text.InputType;
import android.text.method.DigitsKeyListener;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.TextView;

// Android owns the document picker and the text input connection. No
// keyboard, key map, or input method service is bundled in the application.
public final class MainActivity extends NativeActivity implements Runnable,
        DialogInterface.OnClickListener, DialogInterface.OnDismissListener,
        TextView.OnEditorActionListener {
    // Read a single snapshot from the previous Android package's database.
    // Only the fixed school tables are needed, never the audit log.
    public String legacyBackup() throws org.json.JSONException {
        java.io.File old = getDatabasePath("iraqi_school_timetable.db");
        if (!old.isFile()) return null;
        org.json.JSONObject tables = new org.json.JSONObject();
        String[] names = {
            "academic_years",
            "school_settings",
            "stages",
            "grades",
            "sections",
            "subjects",
            "teachers",
            "teacher_subjects",
            "teacher_grades",
            "teacher_subject_grades",
            "school_days",
            "time_slots",
            "subject_blocked_slots",
            "teacher_availability",
            "section_subject_requirements",
            "rooms",
            "timetable_versions",
            "timetable_entries"
        };
        try (android.database.sqlite.SQLiteDatabase database =
                android.database.sqlite.SQLiteDatabase.openDatabase(old.getAbsolutePath(), null,
                android.database.sqlite.SQLiteDatabase.OPEN_READONLY |
                android.database.sqlite.SQLiteDatabase.NO_LOCALIZED_COLLATORS)) {
            for (String name : names) {
                org.json.JSONArray rows = new org.json.JSONArray();
                try (android.database.Cursor c = database.rawQuery("SELECT * FROM " + name, null)) {
                    String[] columns = c.getColumnNames();
                    while (c.moveToNext()) {
                        org.json.JSONObject row = new org.json.JSONObject();
                        for (int i=0; i<columns.length; i++) {
                            switch (c.getType(i)) {
                                case android.database.Cursor.FIELD_TYPE_INTEGER:
                                    row.put(columns[i], c.getLong(i)); break;
                                case android.database.Cursor.FIELD_TYPE_FLOAT:
                                    row.put(columns[i], c.getDouble(i)); break;
                                case android.database.Cursor.FIELD_TYPE_STRING:
                                    row.put(columns[i], c.getString(i)); break;
                                default: row.put(columns[i], org.json.JSONObject.NULL);
                            }
                        }
                        rows.put(row);
                    }
                }
                tables.put(name,rows);
            }
        }
        return new org.json.JSONObject().put("format","iraqi_school_timetable_backup")
                .put("tables", tables).toString();
    }

    public SearchService.Session startSearch() {
        SearchService.Session session = SearchService.begin(this);
        if (android.os.Build.VERSION.SDK_INT >= 33 &&
                checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            final android.content.SharedPreferences pref = getSharedPreferences("search",MODE_PRIVATE);
            if (!pref.getBoolean("asked",false)) {
                pref.edit().putBoolean("asked",true).apply();
                runOnUiThread(new Runnable(){
                    @Override public void run(){
                        if (!isFinishing()&&!isDestroyed()) requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS},116);
                    }
                });
            }
        }
        return session;
    }

    private String initialText, editorTitle, textResult;
    private int inputKind;
    private boolean night;
    private AlertDialog dialog;
    private EditText editor;

    // NativeActivity paints the search field and results on its own surface.
    // This view supplies only the Android IME connection, never a dialog.
    private EditText searchInput;
    private String pendingQuery;
    private boolean editorQueued;

    private void attachSearchInput() {
        final EditText input = new EditText(this) {
            @Override public boolean onKeyPreIme(int key, KeyEvent event) {
                if (key == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_UP) {
                    finishSearchInput(this);
                    return true;
                }
                return super.onKeyPreIme(key, event);
            }
        };
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        input.setSingleLine(true);
        input.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        input.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(160)});
        input.setText(initialText);
        input.setSelection(input.length());
        initialText = null;
        input.setAlpha(0f);
        input.setFocusableInTouchMode(true);
        input.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        input.setContentDescription("بحث");
        addContentView(input, new FrameLayout.LayoutParams(1, 1));
        searchInput = input;
        pendingQuery = input.getText().toString();
        input.addTextChangedListener(new android.text.TextWatcher() {
            public void beforeTextChanged(CharSequence t,int s,int n,int a) {}
            public void onTextChanged(CharSequence t,int s,int b,int n) {}
            public void afterTextChanged(android.text.Editable value) {
                synchronized(MainActivity.this) {
                    if (searchInput != input) return;
                    pendingQuery = value.toString();
                    textResult = "2" + pendingQuery;
                }
            }
        });
        input.setOnEditorActionListener(this);
        input.requestFocus();
        input.post(new Runnable() {
            public void run() {
                if (input == searchInput && input.isAttachedToWindow()) {
                    getSystemService(android.view.inputmethod.InputMethodManager.class)
                            .showSoftInput(input, android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT);
                }
            }
        });
    }
    private synchronized void finishSearchInput(EditText who) {
        if (who != searchInput || who == null) return;
        String result = closeSearchInput();
        textResult = "1" + result;
    }
    public synchronized String closeSearchInput() {
        final EditText old = searchInput;
        if (old == null) {
            // A rapid second tap can arrive before the UI thread has attached the IME.
            if (inputKind == 4 && editorQueued) {
                editorQueued = false;
                pendingQuery = initialText;
                initialText = null;
            }
            return pendingQuery;
        }
        searchInput = null;
        textResult = null;
        runOnUiThread(new Runnable() {
            public void run() {
                if (old.isAttachedToWindow()) {
                    getSystemService(android.view.inputmethod.InputMethodManager.class)
                            .hideSoftInputFromWindow(old.getWindowToken(), 0);
                    old.clearFocus();
                    ((android.view.ViewGroup)old.getParent()).removeView(old);
                }
            }
        });
        return pendingQuery;
    }

    // Keep the other flags, including Android's edge-to-edge layout, intact.
    public void setDarkStatusIcons(final boolean dark) {
        runOnUiThread(new Runnable() {
            @Override public void run() {
                View decor = getWindow().getDecorView();
                int flags = decor.getSystemUiVisibility();
                int mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                decor.setSystemUiVisibility(dark ? flags | mask : flags & ~mask);
            }
        });
    }

    // Called from the NativeActivity worker. View work belongs on Android's UI thread.
    public synchronized void requestText(String label, String text, int kind, boolean dark) {
        editorTitle = label;
        initialText = text;
        inputKind = kind;
        night = dark;
        textResult = null;
        editorQueued = true;
        runOnUiThread(this);
    }

    @Override public synchronized void run() {
        if (!editorQueued) return;
        editorQueued = false;
        if (isFinishing() || isDestroyed()) {
            textResult = "0";
            return;
        }
        if (inputKind == 4) {
            attachSearchInput();
            return;
        }
        int style = night ? android.R.style.Theme_Material_Dialog_Alert
                          : android.R.style.Theme_Material_Light_Dialog_Alert;
        AlertDialog.Builder builder = new AlertDialog.Builder(this, style);
        editor = new EditText(builder.getContext());
        editor.setSingleLine(true);
        int kind = InputType.TYPE_CLASS_TEXT;
        String digits = "0123456789٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹";
        if (inputKind >= 1 && inputKind <= 3) {
            if (inputKind == 1) {
                kind = InputType.TYPE_CLASS_NUMBER;
            } else if (inputKind == 2) {
                digits += ":";
                kind = InputType.TYPE_CLASS_DATETIME | InputType.TYPE_DATETIME_VARIATION_TIME;
            } else {
                digits += "/-.";
                kind = InputType.TYPE_CLASS_DATETIME | InputType.TYPE_DATETIME_VARIATION_DATE;
            }
            editor.setKeyListener(DigitsKeyListener.getInstance(digits));
            editor.setRawInputType(kind);
            editor.setTextDirection(View.TEXT_DIRECTION_LTR);
        } else {
            if (inputKind == 5) kind |= InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            editor.setInputType(kind);
            editor.setTextDirection(View.TEXT_DIRECTION_FIRST_STRONG_RTL);
        }
        android.graphics.Typeface alex = android.graphics.Typeface.createFromAsset(getAssets(), "Alexandria.ttf");
        editor.setTypeface(alex);
        editor.setText(initialText);
        initialText = null;
        editor.setSelection(editor.length());
        editor.setSelectAllOnFocus(inputKind >= 1 && inputKind <= 3);
        editor.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI |
                EditorInfo.IME_ACTION_DONE);
        editor.setOnEditorActionListener(this);
        float dp = getResources().getDisplayMetrics().density;
        int inset = Math.round(20 * dp);
        FrameLayout panelContent = new FrameLayout(builder.getContext());
        panelContent.setPadding(inset, inset / 2, inset, 0);
        panelContent.addView(editor,FrameLayout.LayoutParams.MATCH_PARENT,FrameLayout.LayoutParams.WRAP_CONTENT);
        TextView heading = new TextView(builder.getContext());
        heading.setText(editorTitle);
        heading.setTextSize(18);
        heading.setTextDirection(View.TEXT_DIRECTION_RTL);
        heading.setTypeface(android.graphics.Typeface.create(alex, 700, false));
        int headingInset = (int)(20 * getResources().getDisplayMetrics().density);
        heading.setPadding(headingInset, headingInset, headingInset, 0);
        dialog = builder.setCustomTitle(heading).setView(panelContent)
                .setPositiveButton("تم", this)
                .setNegativeButton("إلغاء", this).create();
        dialog.setOnDismissListener(this);
        dialog.getWindow().getDecorView().setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        GradientDrawable panel = new GradientDrawable();
        panel.setColor(night ? 0xff000000 : 0xffffffff);
        panel.setCornerRadius(22 * dp);
        panel.setStroke(Math.max(1, Math.round(dp)), night ? 0xff323236 : 0xffe5e5e9);
        dialog.getWindow().setBackgroundDrawable(panel);
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        dialog.show();
        int accent = night ? 0xffffbd8b : 0xff19191c;
        editor.setBackgroundTintList(android.content.res.ColorStateList.valueOf(accent));
        editor.setTextColor(night ? 0xfff5f5f7 : 0xff19191c);
        heading.setTextColor(night ? 0xfff5f5f7 : 0xff19191c);
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setTextColor(accent);
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setTextColor(accent);
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setTypeface(alex);
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setTypeface(alex);
        editor.requestFocus();
    }

    @Override public boolean onEditorAction(TextView field, int action, KeyEvent event) {
        if (action == EditorInfo.IME_ACTION_DONE || action == EditorInfo.IME_ACTION_SEARCH
                || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                    && event.getAction() == KeyEvent.ACTION_DOWN)) {
            if (field == searchInput) finishSearchInput(searchInput);
            else if (dialog != null) dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
            return true;
        }
        return false;
    }

    @Override public void onClick(DialogInterface d, int which) {
        if (which == DialogInterface.BUTTON_POSITIVE) initialText = editor.getText().toString();
        else initialText = null;
    }

    @Override public synchronized void onDismiss(DialogInterface d) {
        if (dialog != d) return;
        textResult = initialText == null ? "0" : "1" + initialText;
        initialText = null;
        editor = null;
        dialog = null;
    }

    public synchronized String takeText() {
        String result = textResult;
        textResult = null;
        return result;
    }

    @Override protected void onDestroy() {
        closeSearchInput();
        if (dialog != null) dialog.dismiss();
        super.onDestroy();
    }

    private Uri result, destination;

    // Called only after an explicit tap on "Import from clipboard".
    // A copied file is usually a content URI, not its textual path.
    public synchronized String clipboardBackup() {
        android.content.ClipboardManager manager = getSystemService(android.content.ClipboardManager.class);
        android.content.ClipData clip = manager == null ? null : manager.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) return null;
        android.content.ClipData.Item item = clip.getItemAt(0);
        Uri uri = item.getUri();
        CharSequence text = item.getText();
        if (uri == null && text != null && text.toString().trim().startsWith("content://"))
            uri = Uri.parse(text.toString().trim());
        if (uri != null && "content".equals(uri.getScheme())) {
            result = uri;
            return null;
        }
        return text == null ? null : text.toString();
    }

    @Override protected synchronized void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (Intent.ACTION_VIEW.equals(intent.getAction())) result = intent.getData();
    }

    @Override protected synchronized void onActivityResult(int request, int status, Intent data) {
        super.onActivityResult(request, status, data);
        Uri uri = status == RESULT_OK && data != null ? data.getData() : null;
        if (request == 41) result = uri;
        if (request == 42) destination = uri;
    }

    public synchronized Uri takeDestination() {
        Uri uri = destination;
        destination = null;
        return uri;
    }

    public synchronized Uri takeDocument() {
        Uri uri = result;
        result = null;
        return uri;
    }
}
