package io.github.samuelxs.sxournal;

import android.graphics.*;

import java.util.*;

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
}
