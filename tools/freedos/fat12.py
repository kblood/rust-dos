# Lists a FAT12 floppy image, prints a file, or replaces the text of a file in place (same clusters, new size).
import sys, struct
img=bytearray(open(sys.argv[1],'rb').read())
bps,spc,res,nf,rootn,tot,_,spf=struct.unpack_from('<HBHBHHBH',img,11)
fat=res*bps; root=(res+nf*spf)*bps; data=root+rootn*32
def nxt(c):
    v=struct.unpack_from('<H',img,fat+c*3//2)[0]; return v>>4 if c&1 else v&0xfff
def chain(c):
    out=[]
    while 2<=c<0xff0: out.append(c); c=nxt(c)
    return out
def entries(off,n):
    for i in range(n):
        o=off+i*32
        if img[o]==0: return
        if img[o]==0xe5 or img[o+11]==15: continue
        nm=img[o:o+8].decode('latin1').strip(); ex=img[o+8:o+11].decode('latin1').strip()
        yield o,nm+('.'+ex if ex else ''),img[o+11],struct.unpack_from('<H',img,o+26)[0],struct.unpack_from('<I',img,o+28)[0]
def off(c): return data+(c-2)*spc*bps
def walk(offn,prefix=''):
    for o,name,a,c,s in offn:
        yield o,prefix+name,a,c,s
        if a&16 and name not in('.','..'):
            for cc in chain(c): yield from walk(entries(off(cc),spc*bps//32),prefix+name+'/')
cmd=sys.argv[2]
allf=list(walk(entries(root,rootn)))
if cmd=='ls':
    for o,n,a,c,s in allf: print(n,a,s)
elif cmd=='cat':
    for o,n,a,c,s in allf:
        if n==sys.argv[3]: sys.stdout.buffer.write(b''.join(img[off(k):off(k)+spc*bps] for k in chain(c))[:s])
elif cmd=='put':
    new=open(sys.argv[4],'rb').read()
    for o,n,a,c,s in allf:
        if n==sys.argv[3]:
            ch=chain(c); assert len(new)<=len(ch)*spc*bps,(len(new),len(ch)*spc*bps)
            pad=new+bytes(len(ch)*spc*bps-len(new))
            for i,k in enumerate(ch): img[off(k):off(k)+spc*bps]=pad[i*spc*bps:(i+1)*spc*bps]
            struct.pack_into('<I',img,o+28,len(new)); break
    else: sys.exit('not there')
    open(sys.argv[5],'wb').write(img)
