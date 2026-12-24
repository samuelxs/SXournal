package io.github.samuelxs.sxournal;

import android.graphics.*;
import android.util.Xml;
import java.io.*;
import java.util.*;
import java.util.zip.*;
import org.xmlpull.v1.*;

final class Notebook {
    static final int PEN=0, LINE=1, HIGHLIGHT=2, ERASE=3, TEXT=4, MOVE=5;
    String pdfName="", hash="";
    final ArrayList<Page> pages=new ArrayList<>();

    static class Page {
        float width=595, height=842;
        int pdf=-1;
        ArrayList<Mark> marks=new ArrayList<>();
        ArrayList<Mark> copy(){
            ArrayList<Mark> result=new ArrayList<>();
            for(Mark m:marks) result.add(m.copy());
            return result;
        }
    }
    static class Mark {
        int tool,color;
        float width;
        String text="";
        ArrayList<PointF> pts=new ArrayList<>();
        Mark(int t,int c,float w){tool=t;color=c;width=w;}
        Mark copy(){
            Mark m=new Mark(tool,color,width);
            m.text=text;
            for(PointF p:pts)m.pts.add(new PointF(p.x,p.y));
            return m;
        }
        void draw(Canvas canvas,Paint paint){
            paint.setColor(color);
            paint.setAlpha(tool==HIGHLIGHT?95:255);
            paint.setStyle(Paint.Style.FILL);
            PointF p=pts.get(0);
            if(tool==TEXT){
                paint.setTextSize(width);
                float baseline=p.y-paint.ascent();
                for(String l:text.split("\n",-1)){
                    canvas.drawText(l,p.x,baseline,paint);
                    baseline+=1.2f*width;
                }
            }else if(pts.size()==1)canvas.drawCircle(p.x,p.y,width/2,paint);
            else{
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(width);
                paint.setStrokeCap(Paint.Cap.ROUND);
                paint.setStrokeJoin(Paint.Join.ROUND);
                Path path=new Path();
                path.moveTo(p.x,p.y);
                for(int i=1;i<pts.size();i++)path.lineTo(pts.get(i).x,pts.get(i).y);
                canvas.drawPath(path,paint);
            }
        }
        boolean hit(float x,float y,float pad){
            PointF a=pts.get(0);
            if(tool==TEXT){
                Paint paint=new Paint();paint.setTextSize(width);
                float w=0;
                String[] lines=text.split("\n",-1);
                for(String l:lines)w=Math.max(w,paint.measureText(l));
                return x>=a.x-pad && x<=a.x+w+pad && y>=a.y-pad && y<=a.y+lines.length*width*1.2f+pad;
            }
            float r=width/2+pad;
            for(PointF b:pts){
                float dx=b.x-a.x,dy=b.y-a.y;
                float t=Math.min(1,Math.max(0,((x-a.x)*dx+(y-a.y)*dy)/Math.max(.00001f,dx*dx+dy*dy)));
                float u=x-a.x-t*dx,v=y-a.y-t*dy;
                if(u*u+v*v<=r*r)return true;
                a=b;
            }
            return false;
        }
    }
    void write(OutputStream stream)throws IOException{
        try(GZIPOutputStream gz=new GZIPOutputStream(stream)){
            XmlSerializer x=Xml.newSerializer();x.setOutput(gz,"UTF-8");
            x.startDocument("UTF-8",false);
            x.startTag(null,"xournal").attribute(null,"version","0.4.8");
            x.startTag(null,"title").text("SXournal notebook").endTag(null,"title");
            if(!hash.isEmpty())x.comment("sxournal-sha256:"+hash);
            boolean first=true;
            for(Page p:pages){
                x.startTag(null,"page").attribute(null,"width",""+p.width).attribute(null,"height",""+p.height);
                x.startTag(null,"background");
                if(p.pdf<0)x.attribute(null,"type","solid").attribute(null,"color","white").attribute(null,"style","plain");
                else{
                    x.attribute(null,"type","pdf");
                    if(first)x.attribute(null,"domain","absolute").attribute(null,"filename",pdfName);
                    first=false;x.attribute(null,"pageno",""+(p.pdf+1));
                }
                x.endTag(null,"background").startTag(null,"layer");
                for(Mark m:p.marks){
                    String c=String.format(Locale.ROOT,"#%06xff",m.color&0xffffff);
                    PointF a=m.pts.get(0);
                    if(m.tool==TEXT){
                        x.startTag(null,"text").attribute(null,"font","Sans").attribute(null,"size",""+m.width)
                        .attribute(null,"x",""+a.x).attribute(null,"y",""+a.y).attribute(null,"color",c)
                        .text(m.text).endTag(null,"text");
                    }else{
                        x.startTag(null,"stroke").attribute(null,"tool",m.tool==HIGHLIGHT?"highlighter":"pen")
                        .attribute(null,"width",""+m.width).attribute(null,"color",c);
                        for(PointF v:m.pts)x.text(v.x+" "+v.y+" ");
                        if(m.pts.size()==1)x.text(a.x+" "+a.y);
                        x.endTag(null,"stroke");
                    }
                }
                x.endTag(null,"layer").endTag(null,"page");
            }
            x.endTag(null,"xournal");x.endDocument();
        }
    }
    private static float num(String s)throws IOException{
        float v=Float.parseFloat(s);
        if(!Float.isFinite(v)||Math.abs(v)>100000)throw new IOException("Invalid coordinate");
        return v;
    }
    private static String attr(XmlPullParser x,String key)throws IOException{
        String v=x.getAttributeValue(null,key);
        if(v==null)throw new IOException("Missing "+key);
        return v;
    }
    static Notebook read(InputStream input)throws Exception{
        Notebook book=new Notebook();
        try(GZIPInputStream gz=new GZIPInputStream(input)){
            ByteArrayOutputStream buf=new ByteArrayOutputStream();
            byte[] chunk=new byte[8192];int n;
            while((n=gz.read(chunk))!=-1){
                if(buf.size()+n>16*1024*1024)throw new IOException("Notebook exceeds 16 MB of annotations");
                buf.write(chunk,0,n);
            }
            String xml=buf.toString("UTF-8");
            if(xml.contains("<!DOCTYPE"))throw new IOException("Invalid XML");
            XmlPullParser x=Xml.newPullParser();
            x.setInput(new StringReader(xml));
            Page p=null;boolean layer=false;
            int points=0;
            for(int ev=x.nextToken();ev!=XmlPullParser.END_DOCUMENT;ev=x.nextToken()){
                if(ev==XmlPullParser.COMMENT && x.getText().startsWith("sxournal-sha256:")){
                    book.hash=x.getText().substring("sxournal-sha256:".length()).trim();
                    if(!book.hash.matches("[0-9a-fA-F]{64}"))throw new IOException("Invalid PDF hash");
                }
                if(ev!=XmlPullParser.START_TAG)continue;
                String tag=x.getName();
                if(tag.equals("xournal")||tag.equals("title"))continue;
                if(tag.equals("page")){
                    p=new Page();layer=false;
                    p.width=num(attr(x,"width"));p.height=num(attr(x,"height"));
                    if(p.width<1||p.height<1||p.width>37500||p.height>37500)throw new IOException("Invalid page size");
                    book.pages.add(p);continue;
                }
                if(p==null)throw new IOException("Missing page");
                if(tag.equals("background")){
                    String type=attr(x,"type");
                    if(type.equals("pdf")){
                        if(book.pdfName.isEmpty()){
                            if(!"absolute".equals(attr(x,"domain")))throw new IOException("Only linked PDFs are supported");
                            book.pdfName=attr(x,"filename").replace('\\','/');
                            book.pdfName=book.pdfName.substring(book.pdfName.lastIndexOf('/')+1);
                            if(book.pdfName.isEmpty())throw new IOException("Missing PDF name");
                        }
                        p.pdf=Integer.parseInt(attr(x,"pageno"))-1;
                        if(p.pdf<0)throw new IOException("Invalid PDF page");
                    }else if(!type.equals("solid")||!"white".equals(attr(x,"color"))||!"plain".equals(attr(x,"style")))throw new IOException("Unsupported background");
                }else if(tag.equals("layer")&&!layer)layer=true;
                else if(layer&&(tag.equals("text")||tag.equals("stroke"))){
                    String color=attr(x,"color");
                    if(!color.matches("#[0-9a-fA-F]{8}"))throw new IOException("Unsupported color");
                    int c=Color.parseColor(color.substring(0,7));
                    Mark m;
                    if(tag.equals("text")){
                        m=new Mark(TEXT,c,num(attr(x,"size")));
                        m.pts.add(new PointF(num(attr(x,"x")),num(attr(x,"y"))));
                        m.text=x.nextText();
                    }else{
                        String tool=attr(x,"tool");
                        if(!tool.equals("pen")&&!tool.equals("highlighter"))throw new IOException("Unsupported stroke");
                        m=new Mark(tool.equals("pen")?PEN:HIGHLIGHT,c,num(attr(x,"width")));
                        StringTokenizer t=new StringTokenizer(x.nextText());
                        while(t.hasMoreTokens()){
                            if(++points>600000)throw new IOException("Too many ink points");
                            m.pts.add(new PointF(num(t.nextToken()),num(t.nextToken())));
                        }
                        if(m.pts.isEmpty())throw new IOException("Empty stroke");
                        if(m.pts.size()==2&&m.pts.get(0).equals(m.pts.get(1)))m.pts.remove(1);
                    }
                    if(m.width<=0||m.width>150)throw new IOException("Invalid width");
                    p.marks.add(m);
                }else throw new IOException("Unsupported Xournal element: "+tag);
            }
        }
        if(book.pages.isEmpty())throw new IOException("Empty notebook");
        return book;
    }
}
