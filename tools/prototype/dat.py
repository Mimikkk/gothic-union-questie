# Prototype for docs/SPEC.md, sections 5.2 to 5.6: python place.py g2 | python fac.py g2 (g1, g2, km)
import os
HOME = os.path.expanduser("~")
import struct,sys,glob,collections,re,os
A='C:/Program Files (x86)/Steam/steamapps/common/TheChroniclesOfMyrtana/Data/'
def vdf(path,want):
    f=open(path,'rb'); f.seek(256); f.read(16); n,_,_,_,root,_=struct.unpack('<6I',f.read(24)); f.seek(root); b=f.read(n*80)
    for i in range(n):
        e=b[i*80:i*80+80]; o,z,t,a=struct.unpack('<4I',e[64:80])
        if not t&0x80000000 and e[:64].decode('latin1').strip().upper()==want: f.seek(o); return f.read(z)
class Dat:
    def __init__(s,d):
        p=1; n=struct.unpack_from('<I',d,p)[0]; p+=4+4*n; s.sym=[]
        def st():
            nonlocal p; e=d.index(b'\n',p); r=d[p:e].decode('cp1250','replace'); p=e+1; return r
        for i in range(n):
            h=struct.unpack_from('<I',d,p)[0]; p+=4; name=st() if h else ''; off,bits=struct.unpack_from('<iI',d,p); p+=8+20
            ele,typ,fl=bits&0xFFF,bits>>12&15,bits>>16&63; v=None
            if not fl&4:
                if typ==1: v=struct.unpack_from('<%df'%ele,d,p); p+=4*ele
                elif typ==2: v=struct.unpack_from('<%di'%ele,d,p); p+=4*ele
                elif typ==3: v=[st() for _ in range(ele)]
                elif typ in(4,5,6,7): v=struct.unpack_from('<i',d,p)[0]; p+=4
            par=struct.unpack_from('<i',d,p)[0]; p+=4; s.sym.append((name,typ,fl,ele,v,par))
        z=struct.unpack_from('<I',d,p)[0]; p+=4; s.code=d[p:p+z]
        s.by={x[0]:i for i,x in enumerate(s.sym)}
        s.fn={x[4]:i for i,x in enumerate(s.sym) if x[1] in(5,6,7) and not x[2]&8 and x[4] is not None and (x[1]!=5 or x[2]&1)}
    def ops(s,a):
        c=s.code; seen=set()
        starts=sorted(s.fn); import bisect; e=bisect.bisect_right(starts,a); end=starts[e] if e<len(starts) else len(c); p=a
        while p<end:
            t=c[p]; q=p; p+=1; v=None
            if t in(61,62,64,65,67,75,76,80): v=struct.unpack_from('<i',c,p)[0]; p+=4
            elif t==245: v=struct.unpack_from('<i',c,p)[0]; p+=5
            yield t,v
sys.stdout.reconfigure(encoding='utf-8')

A2=A
def load(which):
    if which=='g1': return Dat(open(HOME+'/gothic1-test/_work/DATA/scripts/_compiled/Gothic.dat','rb').read())
    if which=='g2': return Dat(open(HOME+'/gothic2-test/_work/Data/Scripts/_compiled/GOTHIC.DAT','rb').read())
    return Dat(vdf(A+'KM_ScriptsPL.mod','GOTHIC.DAT'))
