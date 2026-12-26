package io.github.samuelxs.sxournal;

import android.app.AlertDialog;
import android.content.*;
import android.content.pm.PackageInfo;
import android.net.Uri;
import android.provider.Settings;
import android.widget.*;
import java.io.*;
import java.net.URL;
import java.security.MessageDigest;
import java.util.Locale;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

final class Updates {
    private static final String API="https://api.github.com/repos/samuelxs/SXournal/releases";
    private static final String RELEASES="https://github.com/samuelxs/SXournal/releases";
    private static final String AUTO="automaticUpdates";
    private final MainActivity app;
    private PackageInfo installed;
    private boolean running;
    Updates(MainActivity activity){app=activity;}

    void start(){
        // Store builds have no update provider or installation permission.
        if(app.getPackageManager().resolveContentProvider(UpdateProvider.URI.getAuthority(),0)==null)return;
        try{installed=app.getPackageManager().getPackageInfo(app.getPackageName(),0);}
        catch(Exception ignored){return;}
        long age=System.currentTimeMillis()-app.prefs.getLong("checked",0);
        if(age<0||age>=86400000)app.main.postDelayed(()->{
            if(available()&&!app.dirty&&!app.busy)check(true);
        },3000);
    }
    private boolean available(){return !app.isFinishing()&&!app.isDestroyed()&&app.hasWindowFocus();}
    private void launch(Intent intent){
        try{app.startActivity(intent);}catch(ActivityNotFoundException e){app.say("No compatible app found");}
    }
    private boolean automatic(){return app.prefs.getBoolean(AUTO,false);}
    void settings(){
        if(installed==null){
            launch(new Intent(Intent.ACTION_VIEW,Uri.parse("https://play.google.com/store/apps/details?id="+app.getPackageName())));
            return;
        }
        if(running){app.say("Update in progress");return;}
        new AlertDialog.Builder(app).setTitle("SXournal "+installed.versionName)
            .setMessage("Automatic updates are "+(automatic()?"on":"off")+
                ". When enabled, startup checks can start the Android installer. Android still asks for approval.")
            .setPositiveButton("Check now",(d,i)->check(false))
            .setNegativeButton(automatic()?"Disable automatic updates":"Enable automatic updates",
                (d,i)->app.prefs.edit().putBoolean(AUTO,!automatic()).apply())
            .setNeutralButton("Releases",(d,i)->launch(new Intent(Intent.ACTION_VIEW,Uri.parse(RELEASES)))).show();
    }
    private static void fetch(String path,OutputStream out,int limit,MessageDigest hash)throws Exception{
        HttpsURLConnection c=(HttpsURLConnection)new URL(API+path).openConnection();
        c.setConnectTimeout(10000);c.setReadTimeout(30000);
        c.setRequestProperty("User-Agent","SXournal");
        c.setRequestProperty("Accept",hash==null?"application/vnd.github+json":"application/octet-stream");
        try{
            if(c.getResponseCode()!=200)throw new IOException("GitHub unavailable");
            try(InputStream in=c.getInputStream()){
                byte[] b=new byte[32768];
                for(int n;(n=in.read(b))!=-1;){
                    limit-=n;
                    if(limit<0)throw new IOException("Download too large");
                    if(hash!=null)hash.update(b,0,n);
                    out.write(b,0,n);
                }
            }
        }finally{c.disconnect();}
    }
    private void check(boolean background){
        if(running)return;
        running=true;
        if(!background)app.say("Checking GitHub…");
        new Thread(()->{
            try{
                ByteArrayOutputStream feed=new ByteArrayOutputStream();
                fetch("?per_page=100",feed,8<<20,null);
                String json=app.core.updates(installed.versionName,feed.toByteArray());
                JSONObject offer=json.equals("null")?null:new JSONObject(json);
                app.main.post(()->{
                    running=false;
                    if(!available())return;
                    app.prefs.edit().putLong("checked",System.currentTimeMillis()).apply();
                    if(offer==null){if(!background)app.say("You’re up to date");return;}
                    if(background&&automatic()&&!app.dirty&&!app.busy)download(offer);
                    else show(offer);
                });
            }catch(Exception e){app.main.post(()->{
                running=false;
                if(!background&&available())app.say("Update check failed. See More → Updates → Releases.");
            });}
        },"release-check").start();
    }
    private void show(JSONObject offer){
        TextView text=new TextView(app);
        text.setPadding(36,20,36,24);
        text.setText("Automatic updates include this release. Android may request confirmation.\n\n"+offer.optString("notes"));
        ScrollView scroll=new ScrollView(app);scroll.addView(text);
        LinearLayout body=new LinearLayout(app);body.setOrientation(LinearLayout.VERTICAL);
        Button notes=new Button(app);notes.setText("Full release notes");
        notes.setOnClickListener(v->launch(new Intent(Intent.ACTION_VIEW,Uri.parse(offer.optString("url")))));
        body.addView(notes);body.addView(scroll);
        AlertDialog.Builder prompt=new AlertDialog.Builder(app)
            .setTitle(installed.versionName+" → "+offer.optString("tag")).setView(body)
            .setNegativeButton("Later",null);
        if(app.dirty||app.busy)text.setText("Save your notes first, then check again.\n\n"+text.getText());
        else{
            prompt.setPositiveButton("Update once",(d,i)->download(offer));
            if(!automatic())prompt.setNeutralButton("Enable automatic updates",(d,i)->{
                app.prefs.edit().putBoolean(AUTO,true).apply();download(offer);
            });
        }
        prompt.show();
    }
    static boolean verified(File file,JSONObject offer,byte[] digest){
        StringBuilder hex=new StringBuilder();
        for(byte b:digest)hex.append(String.format(Locale.ROOT,"%02x",b));
        return file.length()==offer.optLong("size")&&hex.toString().equals(offer.optString("sha256"));
    }
    private void download(JSONObject offer){
        if(running||app.dirty||app.busy)return;
        if(!app.getPackageManager().canRequestPackageInstalls()){
            new AlertDialog.Builder(app).setTitle("Allow installation?")
                .setMessage("Android requires permission to install this APK. After allowing it, return to More → Updates → Check now.")
                .setNegativeButton("Later",null).setPositiveButton("Settings",(d,i)->launch(
                    new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+app.getPackageName())))).show();
            return;
        }
        running=true;app.say("Downloading "+offer.optString("tag")+" and checking its SHA-256…");
        new Thread(()->{
            File tmp=null;
            try{
                tmp=File.createTempFile("update",".apk",app.getCacheDir());
                MessageDigest hash=MessageDigest.getInstance("SHA-256");
                try(OutputStream out=new FileOutputStream(tmp)){
                    fetch("/assets/"+offer.getLong("asset"),out,offer.getInt("size"),hash);
                }
                if(!verified(tmp,offer,hash.digest()))throw new IOException();
                PackageInfo pkg=app.getPackageManager().getPackageArchiveInfo(tmp.getPath(),0);
                if(pkg==null||!app.getPackageName().equals(pkg.packageName)||
                    pkg.getLongVersionCode()<=installed.getLongVersionCode()||
                    !offer.getString("tag").equals("v"+pkg.versionName)||
                    !tmp.renameTo(UpdateProvider.file(app)))throw new IOException();
                app.main.post(()->{
                    running=false;
                    if(!available())return;
                    if(app.dirty||app.busy){app.say("Save your work before installing.");return;}
                    launch(new Intent(Intent.ACTION_VIEW).setDataAndType(UpdateProvider.URI,UpdateProvider.APK)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
                });
            }catch(Exception e){app.main.post(()->{
                running=false;if(available())app.say("Download or verification failed. Nothing was installed.");
            });}finally{if(tmp!=null)tmp.delete();}
        },"verified-update").start();
    }
}
