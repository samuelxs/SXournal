package io.github.samuelxs.sxournal;

import android.content.Context;
import android.graphics.PointF;
import java.io.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static io.github.samuelxs.sxournal.Notebook.*;

// Local process only. The Rust helper receives bytes, never a document URI or path.
final class RustCore {
    private final String binary;
    RustCore(Context context){
        binary=new File(context.getApplicationInfo().nativeLibraryDir,"libsxournal.so").getPath();
    }
    private interface Request { void send(DataOutputStream out)throws IOException; }
    private static void copy(InputStream in,OutputStream out)throws IOException{
        byte[] buffer=new byte[32768];
        for(int n;(n=in.read(buffer))!=-1;)out.write(buffer,0,n);
    }
    private byte[] call(String mode,Request request)throws IOException{
        Process child=new ProcessBuilder(binary,mode).start();
        try(InputStream response=child.getInputStream();InputStream errors=child.getErrorStream()){
            try(DataOutputStream out=new DataOutputStream(new BufferedOutputStream(child.getOutputStream()))){
                request.send(out);
            }
            ByteArrayOutputStream bytes=new ByteArrayOutputStream();
            copy(response,bytes);
            // The helper emits one short diagnostic on failure.
            if(child.waitFor()!=0){
                bytes.reset();copy(errors,bytes);
                String message=bytes.toString("UTF-8").trim();
                throw new IOException(message.isEmpty()?"Notebook conversion failed":message);
            }
            return bytes.toByteArray();
        }catch(InterruptedException e){
            Thread.currentThread().interrupt();
            throw new IOException("Notebook operation interrupted",e);
        }finally{child.destroy();}
    }
    private static void string(DataOutputStream out,String s)throws IOException{
        byte[] data=s.getBytes(UTF_8);
        out.writeInt(data.length);out.write(data);
    }
    private static String string(DataInputStream in)throws IOException{
        int n=in.readInt();
        if(n<0||n>in.available())throw new IOException("Invalid text length");
        byte[] data=new byte[n];in.readFully(data);
        return new String(data,UTF_8);
    }
    String updates(String installed,byte[] feed)throws IOException{
        return new String(call("updates:"+installed,out->out.write(feed)),UTF_8);
    }
    byte[] encode(Notebook book)throws IOException{
        return call("write",out->{
            out.writeInt(1);
            string(out,book.pdfName);string(out,book.hash);
            out.writeInt(book.pages.size());
            for(Page p:book.pages){
                out.writeFloat(p.width);out.writeFloat(p.height);out.writeInt(p.pdf+1);
                out.writeInt(p.marks.size());
                for(Mark m:p.marks){
                    out.writeInt(m.tool);out.writeInt(m.color);out.writeFloat(m.width);
                    string(out,m.text);out.writeInt(m.pts.size());
                    for(PointF pt:m.pts){out.writeFloat(pt.x);out.writeFloat(pt.y);}
                }
            }
        });
    }
    Notebook read(InputStream input)throws IOException{
        if(input==null)throw new IOException("Storage unavailable");
        try(InputStream source=input){
            byte[] bytes=call("read",out->copy(source,out));
            DataInputStream in=new DataInputStream(new ByteArrayInputStream(bytes));
            if(in.readInt()!=1)throw new IOException("Incompatible notebook helper");
            Notebook book=new Notebook();
            book.pdfName=string(in);book.hash=string(in);
            for(int pages=in.readInt();pages>0;pages--){
                Page p=new Page();
                p.width=in.readFloat();p.height=in.readFloat();p.pdf=in.readInt()-1;
                for(int marks=in.readInt();marks>0;marks--){
                    Mark m=new Mark(in.readInt(),in.readInt(),in.readFloat());
                    m.text=string(in);
                    for(int pts=in.readInt();pts>0;pts--)m.pts.add(new PointF(in.readFloat(),in.readFloat()));
                    p.marks.add(m);
                }
                book.pages.add(p);
            }
            if(in.available()!=0||book.pages.isEmpty())throw new IOException("Invalid notebook response");
            return book;
        }
    }
}
