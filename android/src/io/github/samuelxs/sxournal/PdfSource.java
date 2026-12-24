package io.github.samuelxs.sxournal;

import android.content.Context;
import android.graphics.*;
import android.graphics.pdf.PdfRenderer;
import android.graphics.pdf.PdfDocument;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.*;
import java.security.MessageDigest;
import java.util.Locale;
import static io.github.samuelxs.sxournal.Notebook.*;

final class PdfSource {
    final PdfRenderer renderer;
    final Uri uri;
    final String name,hash;
    PdfSource(Context context,Uri uri,String name)throws Exception{
        this.name=name;this.uri=uri;
        File tmp=File.createTempFile("pdf-",".tmp",context.getCacheDir());
        MessageDigest md=MessageDigest.getInstance("SHA-256");
        try{
            try(InputStream in=context.getContentResolver().openInputStream(uri);
                OutputStream out=new FileOutputStream(tmp)){
                byte[] data=new byte[65536];int n;long total=0;
                while((n=in.read(data))!=-1){
                    total+=n;if(total>512L*1024*1024)throw new IOException("PDF exceeds 512 MB");
                    out.write(data,0,n);md.update(data,0,n);
                }
            }
            StringBuilder hex=new StringBuilder();
            for(byte b:md.digest())hex.append(String.format(Locale.ROOT,"%02x",b&255));
            hash=hex.toString();
            ParcelFileDescriptor fd=ParcelFileDescriptor.open(tmp,ParcelFileDescriptor.MODE_READ_ONLY);
            try{renderer=new PdfRenderer(fd);}catch(Exception e){fd.close();throw e;}
        }finally{tmp.delete();}
    }
    void close(){renderer.close();}
    Notebook notebook()throws IOException{
        Notebook b=new Notebook();b.hash=hash;b.pdfName=name;
        for(int i=0;i<renderer.getPageCount();i++){
            try(PdfRenderer.Page pg=renderer.openPage(i)){
                Page p=new Page();p.pdf=i;p.width=pg.getWidth();p.height=pg.getHeight();b.pages.add(p);
            }
        }
        if(b.pages.isEmpty())throw new IOException("Empty PDF");return b;
    }
    Bitmap render(int index){
        try(PdfRenderer.Page p=renderer.openPage(index)){
            float s= Math.min(4f,2700f/Math.max(p.getWidth(),p.getHeight()));
            Bitmap img=Bitmap.createBitmap(Math.max(1,Math.round(s*p.getWidth())),Math.max(1,Math.round(s*p.getHeight())),Bitmap.Config.ARGB_8888);
            img.eraseColor(Color.WHITE);
            p.render(img,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);return img;
        }
    }
    static void export(Notebook b,PdfSource src,OutputStream out)throws IOException{
        PdfDocument doc=new PdfDocument();
        try{
            int i=0;Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
            for(Page page:b.pages){
                PdfDocument.Page pg=doc.startPage(new PdfDocument.PageInfo.Builder(Math.round(page.width),Math.round(page.height),++i).create());
                Canvas c=pg.getCanvas();c.drawColor(Color.WHITE);
                if(page.pdf>=0){
                    Bitmap bg=src.render(page.pdf);
                    c.drawBitmap(bg,null,new RectF(0,0,page.width,page.height),null);
                }
                for(Mark m:page.marks)m.draw(c,paint);
                doc.finishPage(pg);
            }
            doc.writeTo(out);
        }finally{doc.close();}
    }
}
