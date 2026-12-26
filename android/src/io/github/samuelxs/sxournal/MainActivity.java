package io.github.samuelxs.sxournal;

import android.app.*;
import android.content.*;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.util.AtomicFile;
import android.util.TypedValue;
import android.view.*;
import android.view.inputmethod.InputMethodManager;
import android.widget.*;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;
import java.util.concurrent.*;
import static io.github.samuelxs.sxournal.Notebook.*;

public final class MainActivity extends Activity {
    static final int TEAL=0xff006b65,NAVY=0xff172f46;
    static final int[] COLORS={NAVY,0xff1260cb,0xffc93442,TEAL,0xff7342be,0xffe06611,0xffffcf16};
    static final String[] NAMES={"Midnight","Blue","Red","Teal","Purple","Orange","Yellow"};
    final int[] inks={NAVY,NAVY,0xffffcf16,0,NAVY};
    TextView colorButton;
    LinearLayout textColors;
    static final int OPEN=11,LINK=12,SAVE=13,EXPORT=14;
    final String[] labels={"Pen","Line","Mark","Erase","Text","Move"};
    final TextView[] buttons=new TextView[6];
    final Handler main=new Handler(Looper.getMainLooper());
    final ExecutorService jobs=Executors.newSingleThreadExecutor();
    final ArrayDeque<ArrayList<Mark>> undo=new ArrayDeque<>(),redo=new ArrayDeque<>();
    Notebook book=new Notebook(),pending;
    RustCore core;
    final Updates updates=new Updates(this);
    Sheet sheet;
    int index,lastInk=PEN,revision,backed;
    boolean dirty,busy,restoring;
    LinearLayout top;
    TextView saveButton,position,back,forward,more;
    AlertDialog editor;
    EditText field;
    String name="Untitled",pendingName;
    PdfSource pdf;
    AtomicFile draft;
    SharedPreferences prefs;
    int dp(int n){return Math.round(getResources().getDisplayMetrics().density*n);}
    void say(String s){Toast.makeText(this,s,Toast.LENGTH_LONG).show();}
    LinearLayout row(LinearLayout root,int height){
        LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setPadding(dp(4),0,dp(4),0);
        root.addView(bar,new LinearLayout.LayoutParams(-1,dp(height)));return bar;
    }
    TextView action(LinearLayout bar,String label,float weight,Runnable task){
        TextView v=new TextView(this);
        v.setText(label);v.setGravity(Gravity.CENTER);v.setSingleLine(true);
        v.setTypeface(Typeface.DEFAULT_BOLD);v.setTextSize(14);v.setTextColor(NAVY);
        v.setAutoSizeTextTypeUniformWithConfiguration(10,15,1,TypedValue.COMPLEX_UNIT_SP);
        v.setPadding(dp(2),0,dp(2),0);
        v.setOnClickListener(t->{if(!busy)task.run();});
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,-1,weight);
        lp.setMargins(dp(1),dp(2),dp(1),dp(2));bar.addView(v,lp);
        return v;
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        core=new RustCore(this);
        prefs=getSharedPreferences("session",MODE_PRIVATE);
        for(int t:new int[]{PEN,LINE,HIGHLIGHT,TEXT})inks[t]=prefs.getInt("ink"+t,inks[t]);
        draft=new AtomicFile(new File(getFilesDir(),"recovery.xoj"));
        book.pages.add(new Page());
        Window w=getWindow();w.setDecorFitsSystemWindows(false);
        LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);root.setBackgroundColor(Color.WHITE);
        root.setOnApplyWindowInsetsListener((v,in)->{
            Insets i=in.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
            v.setPadding(i.left,i.top,i.right,i.bottom);return in;
        });
        top=row(root,52);
        back=action(top,"Undo",1,()->history(undo,redo));
        forward=action(top,"Redo",1,()->history(redo,undo));
        action(top,"‹",1,()->go(index-1)).setContentDescription("Previous page");
        position=action(top,"1 / 1",1.2f,()->sheet.reset());
        position.setContentDescription("Page number. Tap to fit width");
        action(top,"›",1,()->go(index+1)).setContentDescription("Next page");
        saveButton=action(top,"Save",1,this::saveAs);
        saveButton.setTextColor(TEAL);
        FrameLayout canvas=new FrameLayout(this);
        root.addView(canvas,new LinearLayout.LayoutParams(-1,0,1));
        sheet=new Sheet(this);canvas.addView(sheet,-1,-1);
        addInkButton(canvas);
        LinearLayout tools=row(root,52);
        for(int i=0;i<labels.length;i++){
            final int t=i;
            buttons[i]=action(tools,labels[i],1,()->{
                if(t==TEXT)edit(sheet.insertion(),null,true);
                else if(t==sheet.tool&&(t==PEN||t==LINE||t==HIGHLIGHT))palette();
                else choose(t);
            });
        }
        more=action(tools,"More",1,this::menu);
        more.setTextColor(TEAL);
        buttons[TEXT].setContentDescription("Open keyboard");
        buttons[HIGHLIGHT].setContentDescription("Highlight");
        setContentView(root);
        w.getInsetsController().setSystemBarsAppearance(24,24);
        choose(PEN);refresh();sheet.post(sheet::reset);
        main.postDelayed(timer,10000);
        Uri start=getIntent().getData();
        if(draft.getBaseFile().exists())recover();
        else if(start!=null&&"content".equals(start.getScheme()))load(start);
        updates.start();
    }
    void refresh(){
        saveButton.setText(dirty?"• Save":"Save");
        more.setText(busy?"…":dirty&&top.getVisibility()==View.GONE?"• More":"More");
        more.setContentDescription("More options for "+name+(dirty?", unsaved changes":""));
        position.setText((index+1)+" / "+book.pages.size());
        back.setAlpha(undo.isEmpty()?.35f:1);forward.setAlpha(redo.isEmpty()?.35f:1);
        sheet.invalidate();
    }
    void choose(int t){
        if(t==PEN||t==LINE||t==HIGHLIGHT)lastInk=t;
        sheet.tool=t;
        updateColor();
        for(int i=0;i<buttons.length;i++){
            GradientDrawable shape=new GradientDrawable();shape.setCornerRadius(dp(12));
            shape.setColor(i==t?TEAL:0xffeff4f6);
            buttons[i].setBackground(shape);buttons[i].setTextColor(i==t?Color.WHITE:NAVY);
            buttons[i].setSelected(i==t);
        }
    }
    void addInkButton(FrameLayout canvas){
        colorButton=new TextView(this);
        colorButton.setElevation(dp(4));
        canvas.addView(colorButton,dp(48),dp(48));
        colorButton.setOnClickListener(v->{if(!busy)palette();});
        canvas.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
            colorButton.setX((v.getWidth()-dp(48))*prefs.getFloat("dotX",.96f));
            colorButton.setY((v.getHeight()-dp(48))*prefs.getFloat("dotY",.12f));
        });
        colorButton.setOnTouchListener(new View.OnTouchListener(){
            float downX,downY,startX,startY;
            boolean moving;
            public boolean onTouch(View v,MotionEvent e){
                float dx=e.getRawX()-downX,dy=e.getRawY()-downY;
                float maxX=Math.max(1,canvas.getWidth()-v.getWidth());
                float maxY=Math.max(1,canvas.getHeight()-v.getHeight());
                switch(e.getActionMasked()){
                    case MotionEvent.ACTION_DOWN:
                        downX=e.getRawX();downY=e.getRawY();startX=v.getX();startY=v.getY();
                        moving=false;break;
                    case MotionEvent.ACTION_MOVE:
                        if(!moving&&Math.hypot(dx,dy)<ViewConfiguration.get(v.getContext()).getScaledTouchSlop())break;
                        moving=true;
                        v.setX(Math.max(0,Math.min(maxX,startX+dx)));
                        v.setY(Math.max(0,Math.min(maxY,startY+dy)));break;
                    case MotionEvent.ACTION_UP:
                        if(moving)prefs.edit().putFloat("dotX",v.getX()/maxX).putFloat("dotY",v.getY()/maxY).apply();
                        else v.performClick();
                        break;
                    case MotionEvent.ACTION_CANCEL:v.setX(startX);v.setY(startY);break;
                }
                return true;
            }
        });
    }
    void updateColor(){
        GradientDrawable dot=new GradientDrawable();
        dot.setShape(GradientDrawable.OVAL);dot.setColor(inks[lastInk]);
        dot.setStroke(dp(6),Color.WHITE);
        colorButton.setBackground(dot);
        colorButton.setContentDescription("Color for "+labels[lastInk]);
    }
    void setInk(int tool,int color){
        inks[tool]=color;
        prefs.edit().putInt("ink"+tool,color).apply();
        updateColor();
    }
    interface Pick {void choose(int color);}
    LinearLayout swatches(int selected,Pick pick){
        LinearLayout bar=new LinearLayout(this);
        bar.setPadding(dp(6),0,dp(6),0);
        for(int i=0;i<COLORS.length;i++){
            final int color=COLORS[i];
            TextView swatch=action(bar,"",1,()->pick.choose(color));
            swatch.setContentDescription(NAMES[i]);
            swatch.setTag(color);
        }
        showSelection(bar,selected);
        return bar;
    }
    void showSelection(LinearLayout bar,int selected){
        for(int i=0;i<bar.getChildCount();i++){
            TextView v=(TextView)bar.getChildAt(i);
            int color=(Integer)v.getTag();
            GradientDrawable bg=new GradientDrawable();
            bg.setCornerRadius(dp(12));bg.setColor(color);
            v.setBackground(bg);v.setSelected(color==selected);
            v.setTextColor(Color.luminance(color)>.4?NAVY:Color.WHITE);
            v.setText(color==selected?"✓":"");
        }
    }
    void palette(){
        final int tool=lastInk;
        LinearLayout box=new LinearLayout(this);box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(6),dp(12),dp(6),dp(8));
        AlertDialog dialog=new AlertDialog.Builder(this).setTitle(labels[tool]+" color")
            .setView(box).setNegativeButton("Close",null).create();
        box.addView(swatches(inks[tool],color->{setInk(tool,color);dialog.dismiss();}),-1,dp(48));
        if(tool!=HIGHLIGHT){
            LinearLayout widths=row(box,52);
            String[] names={"Fine","Medium","Bold"};
            for(int i=0;i<3;i++){
                float width=1<<i;
                action(widths,(sheet.weight==width?"✓ ":"")+names[i],1,()->{sheet.weight=width;dialog.dismiss();});
            }
        }
        dialog.show();
    }
    void toggleFocus(){
        top.setVisibility(top.getVisibility()==View.VISIBLE?View.GONE:View.VISIBLE);
        refresh();
    }
    void menu(){
        boolean compact=top.getVisibility()==View.GONE;
        new AlertDialog.Builder(this).setTitle(name+(dirty?" • Unsaved":""))
        .setItems(new String[]{compact?"Show toolbar":"Focus mode · hide top toolbar",
            "Open PDF or .xoj","Save","Add page","New notebook","Ink and width","Fit page width",
            "Export flattened PDF","Touch and pen help","Updates"},(d,i)->{
            switch(i){
                case 9:updates.settings();break;
                case 0:toggleFocus();break;
                case 1:safe(this::open);break;
                case 2:saveAs();break;
                case 3:book.pages.add(new Page());change();go(book.pages.size()-1);break;
                case 4:safe(()->{Notebook b=new Notebook();b.pages.add(new Page());replace(b,null,"Untitled",false);});break;
                case 5:palette();break;
                case 6:sheet.reset();break;
                case 7:create(EXPORT,"application/pdf","Annotated.pdf");break;
                case 8:new AlertDialog.Builder(this).setTitle("Quick controls")
                    .setMessage("With the pen button pressed, tap or drag immediately to erase. Hold still until the outline appears, then drag to move. Long-press and lift, then tap Show keyboard with your finger. Tap Text to open the keyboard without a pen.\n\nPinch or drag with two fingers to navigate. Tap Move and drag a note, or tap it to edit. Erase returns to ink after one gesture. Tap the selected pen to change color.\n\nSave creates editable .xoj annotations. Keep the original PDF to reopen them.").setPositiveButton("OK",null).show();break;
            }
        }).show();
    }
    void edit(PointF point,Mark existing,boolean fromToolbar){
        if(editor!=null||busy)return;
        EditText input=new EditText(this);field=input;
        input.setFocusableInTouchMode(true);
        input.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        input.setHint("Type a note");input.setMinLines(2);input.setMaxLines(5);
        input.setPadding(dp(24),dp(14),dp(24),dp(14));
        if(Build.VERSION.SDK_INT>=33)input.setAutoHandwritingEnabled(false);
        if(existing!=null){input.setText(existing.text);input.setSelection(input.length());}
        int initial=existing==null?inks[TEXT]:existing.color;
        final int[] selected={initial};
        final float[] size={existing==null?prefs.getFloat("textPt",15f):existing.width};
        LinearLayout box=new LinearLayout(this);box.setOrientation(LinearLayout.VERTICAL);
        box.addView(input,-1,-2);
        LinearLayout options=row(box,52);
        TextView smaller=action(options,"A−",1,()->{});
        TextView label=action(options,"",1.4f,()->{});
        label.setContentDescription("Choose font size in points");
        TextView larger=action(options,"A+",1,()->{});
        smaller.setContentDescription("Decrease font size");
        larger.setContentDescription("Increase font size");
        Runnable preview=()->{
            label.setText((size[0]==(int)size[0]?Integer.toString((int)size[0]):Float.toString(size[0]))+" pt");
            input.setTextSize(size[0]);
            input.setTextColor(selected[0]);
            input.setBackgroundColor(Color.luminance(selected[0])>.5?NAVY:Color.WHITE);
        };
        label.setOnClickListener(v->{
            String[] presets={"6","8","10","12","14","15","16","18","20","24","28","32","36","48","72","96"};
            new AlertDialog.Builder(this).setTitle("Font size in points")
                .setItems(presets,(dialog,index)->{size[0]=Float.parseFloat(presets[index]);preview.run();})
                .setNegativeButton("Cancel",null).show();
        });
        smaller.setOnClickListener(v->{size[0]=Math.max(6,size[0]-1);preview.run();});
        larger.setOnClickListener(v->{size[0]=Math.min(96,size[0]+1);preview.run();});
        preview.run();
        TextView keyboard=action(options,"Show keyboard",2.7f,()->{
            input.requestFocus();
            getSystemService(InputMethodManager.class).showSoftInput(input,0);
        });
        keyboard.setTextColor(TEAL);
        keyboard.setOnLongClickListener(v->{getSystemService(InputMethodManager.class).showInputMethodPicker();return true;});
        textColors=swatches(initial,color->{
            selected[0]=color;showSelection(textColors,color);preview.run();
        });
        box.addView(textColors,-1,dp(48));
        ScrollView scroll=new ScrollView(this);scroll.addView(box);
        editor=new AlertDialog.Builder(this).setTitle(existing==null?"Add text":"Edit text")
            .setView(scroll).setNegativeButton("Cancel",null)
            .setPositiveButton("Done",(d,i)->{
                String value=input.getText().toString();
                if(existing==null&&value.trim().isEmpty())return;
                Page page=sheet.page();ArrayList<Mark> old=page.copy();
                Mark m=existing;
                if(m==null){
                    m=new Mark(TEXT,selected[0],size[0]);
                    m.pts.add(new PointF(Math.min(point.x,page.width-24),Math.min(point.y,page.height-20)));
                    page.marks.add(m);
                }
                if(value.trim().isEmpty())page.marks.remove(m);else{
                    if(existing==null||m.width!=size[0])prefs.edit().putFloat("textPt",size[0]).apply();
                    m.text=value;m.color=selected[0];m.width=size[0];
                    if(existing==null||selected[0]!=initial)setInk(TEXT,selected[0]);
                }
                sheet.anchor=m.pts.get(0);record(old);choose(lastInk);
            }).create();
        editor.setOnDismissListener(d->{editor=null;field=null;textColors=null;});
        int state=fromToolbar?WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE:WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN;
        editor.getWindow().setSoftInputMode(state|WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        editor.show();
        if(fromToolbar)input.requestFocus();
    }
    void change(){revision++;dirty=true;refresh();}
    void record(ArrayList<Mark> old){
        undo.addLast(old);if(undo.size()>60)undo.removeFirst();redo.clear();change();
    }
    void history(ArrayDeque<ArrayList<Mark>> from,ArrayDeque<ArrayList<Mark>> to){
        if(from.isEmpty())return;
        to.addLast(sheet.page().marks);sheet.page().marks=from.removeLast();change();
    }
    void go(int i){
        if(i<0||i>=book.pages.size())return;
        sheet.cancel();index=i;undo.clear();redo.clear();sheet.reset();refresh();render();
    }
    void render(){
        sheet.image=null;sheet.invalidate();
        Page p=sheet.page();if(p.pdf<0)return;
        busy=true;refresh();
        jobs.execute(()->{
            try{
                Bitmap b=pdf.render(p.pdf);
                main.post(()->{sheet.image=b;busy=false;refresh();});
            }catch(Exception e){fail(e);}
        });
    }
    void safe(Runnable task){
        if(!dirty){task.run();return;}
        new AlertDialog.Builder(this).setTitle("Unsaved annotations")
          .setMessage("Save your work before leaving this notebook?")
          .setPositiveButton("Save",(d,i)->saveAs())
          .setNeutralButton("Discard",(d,i)->{clearDraft();dirty=false;refresh();task.run();})
          .setNegativeButton("Cancel",null).show();
    }
    @Override public void onBackPressed(){if(!busy)safe(this::finish);}
    void open(){
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),OPEN);
    }
    void create(int request,String type,String filename){
        startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type).putExtra(Intent.EXTRA_TITLE,filename),request);
    }
    void saveAs(){create(SAVE,"application/x-xournal",name.replaceFirst("(?i)\\.(pdf|xoj)$","")+".xoj");}
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        if(result!=RESULT_OK||data==null||data.getData()==null){pending=null;return;}
        Uri uri=data.getData();
        if(request==OPEN){load(uri);return;}
        if(request==LINK){attach(uri);return;}
        write(uri,request==EXPORT);
    }
    String filename(Uri uri){
        try(Cursor c=getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){
            if(c!=null&&c.moveToFirst()&&!c.isNull(0))return c.getString(0);
        }catch(Exception ignored){}
        return "Document";
    }
    void fail(Exception e){main.post(()->{busy=false;refresh();say("Could not finish: "+e.getMessage());});}
    void load(Uri uri){
        busy=true;refresh();restoring=false;
        jobs.execute(()->{
            try{
                String n=filename(uri);
                if(n.toLowerCase(Locale.ROOT).endsWith(".pdf")||"application/pdf".equals(getContentResolver().getType(uri))){
                    PdfSource src=new PdfSource(this,uri,n);
                    Notebook b=src.notebook();
                    main.post(()->replace(b,src,n,false));
                }else{
                    Notebook b=core.read(getContentResolver().openInputStream(uri));
                    main.post(()->resolve(b,n));
                }
            }catch(Exception e){fail(e);}
        });
    }
    void resolve(Notebook b,String n){
        busy=false;refresh();
        if(b.pdfName.isEmpty()){replace(b,null,n,restoring);return;}
        pending=b;pendingName=n;
        String saved=prefs.getString(b.hash,null);
        if(saved!=null){attach(Uri.parse(saved));return;}
        locate();
    }
    void locate(){
        new AlertDialog.Builder(this).setTitle("Locate original PDF")
          .setMessage(pending.pdfName+"\n\nChoose the source PDF to display these annotations.")
          .setPositiveButton("Choose PDF",(d,i)->startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("application/pdf").addCategory(Intent.CATEGORY_OPENABLE),LINK))
          .setNegativeButton("Cancel",(d,i)->pending=null).show();
    }
    void attach(Uri uri){
        busy=true;refresh();
        jobs.execute(()->{
            try{
                PdfSource src=new PdfSource(this,uri,filename(uri));
                for(Page p:pending.pages)if(p.pdf>=src.renderer.getPageCount()){
                    src.close();throw new IOException("Not enough PDF pages");
                }
                main.post(()->{
                    busy=false;refresh();
                    if(src.hash.equalsIgnoreCase(pending.hash)){usePdf(src,false);return;}
                    new AlertDialog.Builder(this).setTitle("PDF does not match")
                        .setMessage("The SHA-256 hash differs or is missing. Annotations may not line up.")
                        .setPositiveButton("Use anyway",(d,i)->usePdf(src,true))
                        .setNegativeButton("Choose another",(d,i)->{src.close();locate();})
                        .setOnCancelListener(d->src.close()).show();
                });
            }catch(Exception e){main.post(()->{
                busy=false;refresh();prefs.edit().remove(pending.hash).apply();say("Select a readable matching PDF");locate();
            });}
        });
    }
    void usePdf(PdfSource src,boolean different){
        pending.hash=src.hash;pending.pdfName=src.name;
        replace(pending,src,pendingName,restoring||different);
    }
    void replace(Notebook b,PdfSource src,String n,boolean unsaved){
        sheet.cancel();if(pdf!=null)pdf.close();
        pdf=src;book=b;name=n;pending=null;index=0;busy=false;
        if(src!=null){
            try{
                getContentResolver().takePersistableUriPermission(src.uri,Intent.FLAG_GRANT_READ_URI_PERMISSION);
                prefs.edit().putString(src.hash,src.uri.toString()).apply();
            }catch(SecurityException ignored){}
        }
        dirty=unsaved;restoring=false;revision=unsaved?1:0;backed=0;
        go(0);
    }
    void write(Uri uri,boolean export){
        busy=true;refresh();
        jobs.execute(()->{
            try{
                // Complete conversion before truncating an existing notebook.
                byte[] encoded=export?null:core.encode(book);
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("Storage unavailable");
                    if(export)PdfSource.export(book,pdf,out);else out.write(encoded);
                }
                String saved=filename(uri);
                main.post(()->{
                    busy=false;
                    if(!export){dirty=false;name=saved;clearDraft();}
                    refresh();say("Saved "+saved);
                });
            }catch(Exception e){fail(e);}
        });
    }
    final Runnable timer=new Runnable(){public void run(){snapshot();main.postDelayed(this,10000);}};
    void snapshot(){
        if(!dirty||revision==backed)return;
        int rev=revision;backed=rev;
        Notebook copy=new Notebook();copy.pdfName=book.pdfName;copy.hash=book.hash;
        for(Page p:book.pages){
            Page q=new Page();q.width=p.width;q.height=p.height;q.pdf=p.pdf;q.marks=p.copy();copy.pages.add(q);
        }
        String title=name;
        jobs.execute(()->{
            FileOutputStream output=null;
            try{
                byte[] bytes=core.encode(copy);
                output=draft.startWrite();output.write(bytes);draft.finishWrite(output);
                prefs.edit().putString("draftName",title).apply();
            }catch(Exception e){
                if(output!=null)draft.failWrite(output);
                main.post(()->{backed=-1;say("Recovery copy unavailable");});
            }
        });
    }
    void clearDraft(){jobs.execute(draft::delete);}
    void recover(){
        new AlertDialog.Builder(this).setTitle("Recover unsaved annotations?")
        .setMessage(prefs.getString("draftName","Untitled")).setCancelable(false)
        .setNegativeButton("Discard",(d,i)->clearDraft())
        .setPositiveButton("Recover",(d,i)->{
            restoring=true;busy=true;refresh();
            jobs.execute(()->{
                try{
                    Notebook recovered=core.read(draft.openRead());
                    main.post(()->resolve(recovered,prefs.getString("draftName","Untitled")));
                }catch(Exception e){fail(e);}
            });
        }).show();
    }
    @Override protected void onStop(){snapshot();super.onStop();}
    @Override protected void onDestroy(){
        main.removeCallbacks(timer);
        jobs.execute(()->{if(pdf!=null)pdf.close();});jobs.shutdown();super.onDestroy();
    }
}
