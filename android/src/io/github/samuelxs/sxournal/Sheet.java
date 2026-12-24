package io.github.samuelxs.sxournal;

import android.graphics.*;
import android.view.*;
import java.util.*;
import static io.github.samuelxs.sxournal.Notebook.*;

final class Sheet extends View {
    final MainActivity host;
    final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
    int tool=PEN;
    float weight=2f;
    Bitmap image;
    float zoom=1,tx,ty,scale=1;
    PointF anchor;
    private Mark active;
    private ArrayList<Mark> before;
    private float x0,y0,cx,cy,span;
    private boolean navigating,changed,penInput,writing;
    private int gesture;
    private PointF hold,pendingText;
    private boolean buttonMove;
    private final Runnable pickObject=this::selectForDrag;
    private void waitForSelection(PointF p){
        hold=new PointF(p.x,p.y);
        postDelayed(pickObject,ViewConfiguration.getLongPressTimeout());
    }
    private void selectForDrag(){
        if(hold==null||!writing||gesture!=ERASE)return;
        active=hit(hold,false);
        stopHold();
        buttonMove=true;
        gesture=MOVE;
        if(active!=null)performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
        invalidate();
    }
    private final Runnable openKeyboard=this::showKeyboard;
    private void showKeyboard(){
        if(hold==null||!writing||navigating)return;
        PointF point=hold;
        cancel();
        pendingText=point;
        performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS);
    }
    private void stopHold(){removeCallbacks(openKeyboard);removeCallbacks(pickObject);hold=null;}
    Sheet(MainActivity a){
        super(a);host=a;setBackgroundColor(0xffe4ebee);
        setContentDescription("Notebook page. Hold pen to type. With pen button pressed, tap to erase or hold and drag to move.");
    }
    Page page(){return host.book.pages.get(host.index);}
    float fit(){return Math.max(.001f,(getWidth()-host.dp(20))/page().width);}
    void reset(){
        cancel();zoom=1;anchor=null;
        tx=host.dp(10);ty=host.dp(12);scale=fit();invalidate();
    }
    void bound(){
        scale=fit()*zoom;
        float margin=host.dp(10);
        tx=Math.max(Math.min(margin,getWidth()-page().width*scale-margin),Math.min(margin,tx));
        ty=Math.max(Math.min(margin,getHeight()-page().height*scale-margin),Math.min(margin,ty));
    }
    @Override protected void onSizeChanged(int w,int h,int ow,int oh){bound();}
    @Override protected void onDraw(Canvas c){
        super.onDraw(c);
        Page p=page();
        c.save();c.translate(tx,ty);c.scale(scale,scale);
        RectF rect=new RectF(0,0,p.width,p.height);
        c.clipRect(rect);c.drawColor(Color.WHITE);
        if(image!=null){paint.setAlpha(255);c.drawBitmap(image,null,rect,paint);}
        for(Mark m:p.marks)m.draw(c,paint);
        if(buttonMove&&active!=null){
            PointF first=active.pts.get(0);
            RectF bounds=new RectF(first.x,first.y,first.x,first.y);
            for(PointF point:active.pts)bounds.union(point.x,point.y);
            if(active.tool==TEXT){
                paint.setTextSize(active.width);
                for(String line:active.text.split("\n",-1)){
                    bounds.right=Math.max(bounds.right,first.x+paint.measureText(line));
                    bounds.bottom+=1.2f*active.width;
                }
            }
            float pad=host.dp(5)/scale+(active.tool==TEXT?0:active.width/2);
            bounds.inset(-pad,-pad);
            paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(host.dp(2)/scale);
            paint.setColor(0xff007970);
            c.drawRoundRect(bounds,pad,pad,paint);
        }
        c.restore();
    }
    PointF at(float x,float y){
        return new PointF(Math.max(0,Math.min(page().width,(x-tx)/scale)),
            Math.max(0,Math.min(page().height,(y-ty)/scale)));
    }
    PointF insertion(){
        PointF p=anchor==null?at(getWidth()*.15f,getHeight()*.35f):new PointF(anchor.x,anchor.y+6);
        p.x=Math.min(p.x,page().width*.8f);p.y=Math.max(0,Math.min(p.y,page().height-24));return p;
    }
    Mark hit(PointF p,boolean onlyText){
        List<Mark> marks=page().marks;
        for(int i=marks.size()-1;i>=0;i--){
            Mark m=marks.get(i);
            if((!onlyText||m.tool==TEXT)&&m.hit(p.x,p.y,host.dp(9)/scale))return m;
        }
        return null;
    }
    void cancel(){
        buttonMove=false;
        stopHold();
        if(before!=null&&changed)page().marks=before;
        before=null;active=null;changed=false;writing=false;navigating=false;invalidate();
    }
    static boolean barrel(MotionEvent e){
        return e.getToolType(0)==MotionEvent.TOOL_TYPE_STYLUS &&
            (e.getButtonState()&(MotionEvent.BUTTON_STYLUS_PRIMARY|MotionEvent.BUTTON_STYLUS_SECONDARY))!=0;
    }
    @Override public boolean onTouchEvent(MotionEvent e){
        int action=e.getActionMasked();
        if(pendingText!=null){
            PointF point=pendingText;
            if(action!=MotionEvent.ACTION_MOVE)pendingText=null;
            if(action==MotionEvent.ACTION_UP&&!host.busy){
                // Let Android finish dispatching the stylus release before taking focus.
                post(()->host.edit(point,hit(point,true),false));
            }
            if(action!=MotionEvent.ACTION_DOWN)return true;
        }
        if(host.busy)return true;
        if(action==MotionEvent.ACTION_CANCEL){cancel();return true;}
        if(action==MotionEvent.ACTION_DOWN){
            cancel();penInput=e.getToolType(0)==MotionEvent.TOOL_TYPE_STYLUS;
            gesture=e.getToolType(0)==MotionEvent.TOOL_TYPE_ERASER||barrel(e)?ERASE:tool;
            PointF p=at(e.getX(),e.getY());
            if(e.getX()<tx||e.getY()<ty||e.getY()>ty+page().height*scale||e.getX()>tx+page().width*scale)return true;
            if(penInput && gesture!=ERASE){
                hold=new PointF(p.x,p.y);
                postDelayed(openKeyboard,ViewConfiguration.getLongPressTimeout());
            }
            writing=true;x0=p.x;y0=p.y;before=page().copy();
            if(barrel(e)){waitForSelection(p);return true;}
            if(gesture==MOVE)active=hit(p,false);
            else if(gesture!=ERASE){
                active=new Mark(gesture,host.inks[gesture],gesture==HIGHLIGHT?13:weight);
                active.pts.add(p);page().marks.add(active);changed=true;
            }
            sample(p);invalidate();return true;
        }
        if(!penInput&&e.getPointerCount()>=2){
            float xx=(e.getX()+e.getX(1))/2,yy=(e.getY()+e.getY(1))/2;
            float d=Math.max(1,(float)Math.hypot(e.getX()-e.getX(1),e.getY()-e.getY(1)));
            if(!navigating){cancel();navigating=true;}
            else if(action==MotionEvent.ACTION_MOVE){
                float z=Math.min(6,Math.max(1,zoom*d/span));
                tx=xx-(cx-tx)*z/zoom;ty=yy-(cy-ty)*z/zoom;zoom=z;bound();invalidate();
            }
            cx=xx;cy=yy;span=d;return true;
        }
        if(navigating||!writing)return true;
        if(barrel(e)&&gesture!=ERASE&&!buttonMove){
            cancel();gesture=ERASE;writing=true;
            before=page().copy();
            PointF p=at(e.getX(),e.getY());x0=p.x;y0=p.y;
            waitForSelection(p);
        }
        if(action==MotionEvent.ACTION_MOVE||action==MotionEvent.ACTION_UP){
            for(int i=0;i<e.getHistorySize();i++)sample(at(e.getHistoricalX(i),e.getHistoricalY(i)));
            PointF p=at(e.getX(),e.getY());
            if(action==MotionEvent.ACTION_UP&&gesture==ERASE&&hold!=null)startErase();
            sample(p);invalidate();
            if(action==MotionEvent.ACTION_UP){
                stopHold();
                if(changed)host.record(before);
                anchor=p;
                if(gesture==ERASE&&tool==ERASE)host.choose(host.lastInk);
                if(gesture==MOVE&&!buttonMove&&active!=null&&!changed&&active.tool==TEXT)host.edit(p,active,false);
                buttonMove=false;
                active=null;before=null;writing=false;changed=false;
            }
        }
        return true;
    }
    private void startErase(){
        PointF start=hold;
        stopHold();
        sample(start);
    }
    private void sample(PointF p){
        if(gesture==ERASE&&hold!=null){
            if(Math.hypot(p.x-hold.x,p.y-hold.y)*scale<=host.dp(5))return;
            startErase();
        }
        if(hold!=null&&Math.hypot(p.x-hold.x,p.y-hold.y)*scale>host.dp(5))stopHold();
        float dx=p.x-x0,dy=p.y-y0;
        if(gesture==ERASE){
            int steps=Math.max(1,(int)Math.ceil(Math.hypot(dx,dy)*scale/host.dp(6)));
            for(int i=1;i<=steps;i++){
                float x=x0+dx*i/steps,y=y0+dy*i/steps;
                changed|=page().marks.removeIf(m->m.hit(x,y,host.dp(10)/scale));
            }
        }else if(active!=null){
            if(gesture==MOVE){
                if(dx!=0||dy!=0){for(PointF a:active.pts)a.offset(dx,dy);changed=true;}
            }else if(gesture==PEN){
                PointF last=active.pts.get(active.pts.size()-1);
                if(Math.hypot(p.x-last.x,p.y-last.y)*scale>.8)active.pts.add(p);
            }else{
                PointF a=active.pts.get(0);
                if(Math.abs(p.y-a.y)<Math.abs(p.x-a.x)*.10)p.y=a.y;
                if(active.pts.size()==1)active.pts.add(p);else active.pts.set(1,p);
            }
        }
        x0=p.x;y0=p.y;
    }
}
