import sys,re,collections,json,time; sys.path.insert(0,'.'); from dat import *; sys.stdout.reconfigure(encoding='utf-8'); sys.setrecursionlimit(10000)
s=load(sys.argv[1]); S=s.sym; N=lambda v:S[v][0].upper() if 0<=v<len(S) else ''
if len(sys.argv)>2 and sys.argv[2]=='names':
    c=collections.Counter()
    for a,i in s.fn.items():
        o=list(s.ops(a))
        for k,(t,v) in enumerate(o):
            if t in(16,17) and k>1:
                for x,y in((o[k-1],o[k-2]),(o[k-2],o[k-1])):
                    if x[0]==65 and N(x[1])=='C_NPC.GUILD': c[(y[0],N(y[1]) if y[1] is not None else None,(S[y[1]][4] or [None])[0] if y[1] is not None and 0<=y[1]<len(S) and S[y[1]][1]==2 and S[y[1]][4] else None)]+=1
    print(c.most_common(14)); print([ (N(i),S[i][4]) for i in range(len(S)) if N(i).startswith('GIL_') and S[i][1]==2][:40]); sys.exit()

C_INFO_COND=s.by['C_INFO.CONDITION']; GUILD=s.by['C_NPC.GUILD']; HEROES={s.by.get('OTHER'),s.by.get('HERO')}
bits={}  # returns a value
def is_const(v): return S[v][2]&1
glob=lambda v:S[v][1]==2 and S[v][3]==1 and not S[v][2]&1 and not S[v][2]&4 and '.' not in S[v][0]
OPS={0:lambda a,b:a+b,1:lambda a,b:a-b,2:lambda a,b:a*b,5:lambda a,b:a|b,6:lambda a,b:a&b,7:lambda a,b:int(a<b),8:lambda a,b:int(a>b),11:lambda a,b:int(bool(a) or bool(b)),12:lambda a,b:int(bool(a) and bool(b)),15:lambda a,b:int(a<=b),16:lambda a,b:int(a==b),17:lambda a,b:int(a!=b),18:lambda a,b:int(a>=b)}
class Run:
    """what can be true. A value is a set of numbers or None = anything"""
    def __init__(r,guilds,chapter):
        r.guilds=frozenset(guilds); r.dom={}; r.chapter=chapter; r.live=set(); r.steps=0
        k=s.by.get('KAPITEL'); r.kap=k
    def val(r,x):
        k,v=x
        if k=='n': return v
        if v==GUILD: return r.guilds if x[0]=='h' else None
        if v==r.kap: return frozenset(range(1,r.chapter+1))
        if S[v][2]&1 and S[v][1]==2 and S[v][4] and S[v][3]==1: return frozenset([S[v][4][0]])
        if glob(v): return r.dom.get(v,frozenset([S[v][4][0] if S[v][4] else 0]))
        return None
    def func(r,a,depth=0):
        """all numbers that a function can return, None = anything"""
        start=a; out=set(); todo=[(a,(),None)]; seen=set(); n=0; code=s.code
        i=s.fn.get(a); params=S[i][3] if i is not None else 0
        st0=()
        while todo:
            p,st,inst=todo.pop(); 
            while True:
                n+=1
                if n>1500: return None
                key=(p,st,inst)
                if key in seen: break
                seen.add(key); t=code[p]; q=p; p+=1; v=None
                if t in(61,62,64,65,67,75,76,80): v=struct.unpack_from('<i',code,p)[0]; p+=4
                elif t==245: v=struct.unpack_from('<i',code,p)[0]; p+=5
                st=list(st)
                if t==60:
                    x=r.val(st[-1]) if st else frozenset([0])
                    if x is None: return None
                    out|=x; break
                if t==64: st.append(('n',frozenset([v])))
                elif t==65: st.append(('h' if v==GUILD and inst in HEROES else 'v',v))
                elif t==67: st.append(('i',v))
                elif t==245: st.append(('n',None))
                elif t==80: inst=v
                elif t==75: p=v
                elif t==76:
                    x=r.val(st.pop()) if st else None
                    if x is None or 0 in x: 
                        if x is not None and x=={0}: p=v
                        else: todo.append((v,tuple(st),inst))
                elif t in OPS:
                    A=st.pop() if st else('n',None); B=st.pop() if st else('n',None); x,y=r.val(A) if A[0]!='i' else None,r.val(B) if B[0]!='i' else None
                    if t==12 and (x==frozenset([0]) or y==frozenset([0])): z=frozenset([0])
                    elif t==11 and any(w is not None and 0 not in w for w in(x,y)): z=frozenset([1])
                    elif x is None or y is None or len(x)*len(y)>400: z=None
                    else: z=frozenset(OPS[t](a_,b_) for a_ in x for b_ in y)
                    st.append(('n',z))
                elif t in(30,31,32,33):
                    A=st.pop() if st else('n',None); x=r.val(A) if A[0]!='i' else None
                    st.append(('n',None if x is None else frozenset({30:w,31:-w,32:int(not w),33:~w}[t] for w in x)))
                elif t in(9,19,20,21,22,70,71,72,73,74): st=st[:-2]
                elif t in(61,62):
                    if t==62: j=v
                    else: j=s.fn.get(v)
                    if j is None: return None
                    na=S[j][3]; args=st[len(st)-na:] if na else []; st=st[:len(st)-na] if na else st; nm=N(j); z=None
                    if nm=='NPC_KNOWSINFO' and args:
                        w=args[-1]; x=r.val(w) if w[0]!='i' else frozenset([w[1]])
                        if w[0]=='v' and S[w[1]][1]==7: x=frozenset([w[1]])
                        if x is not None: z=None if any(e in r.live for e in x) else frozenset([0])
                    elif nm=='NPC_GETTRUEGUILD' and args and args[-1][1] in HEROES: z=r.guilds
                    elif t==61 and depth<2 and na==0: z=r.func(v,depth+1)
                    if S[j][2]&2: st.append(('n',z))
                st=tuple(st)
        return frozenset(out)
# dialogs, and which functions belong to them
cond={}; info={}; ci=s.by['C_INFO']
fc=s.by['C_INFO.CONDITION']; fi=s.by['C_INFO.INFORMATION']
code_of={i:a for a,i in s.fn.items()}
body={i:list(s.ops(a)) for a,i in s.fn.items()}
isinfo=set()
for i,o in body.items():
    if S[i][1]!=7: continue
    for k,(t,v) in enumerate(o):
        if t in(9,72) and k>1 and o[k-1][0]==65 and o[k-1][1] in(fc,fi):
            w=o[k-2][1]; (cond if o[k-1][1]==fc else info)[i]=w; isinfo.add(i)
fbyi={}; 
def calls(i):
    out=set()
    for k,(t,v) in enumerate(body.get(i,())):
        if t==61 and v in s.fn: out.add(s.fn[v])
        elif t in(64,65) and v is not None and 0<=v<len(S) and S[v][1]==5 and v in body: out.add(v)
    return out
CALL={i:calls(i) for i in body}
WR=collections.defaultdict(list)
for i,o in body.items():
    for k,(t,v) in enumerate(o):
        if t in(9,19,20) and k>0 and o[k-1][0]==65 and glob(o[k-1][1]):
            x=None
            if t==9 and k>1:
                u,w=o[k-2]
                if u==64: x=w
                elif u==65 and 0<=w<len(S) and S[w][2]&1 and S[w][1]==2 and S[w][4]: x=S[w][4][0]
            WR[i].append((o[k-1][1],x))
owned=set(info.values())
grow=list(owned)
while grow:
    x=grow.pop()
    for y in CALL.get(x,()):
        if y not in owned and re.match('(DIA|INFO|KM|QA?|SQ|MQ|[A-Z]+_\\d+)',N(y)) : owned.add(y); grow.append(y)
free=[i for i in body if i not in owned and S[i][1]==5 and i not in set(cond.values())]
def solve(guilds,chapter):
    r=Run(guilds,chapter); done=set()
    def enter(i):
        g=[i]; ch=False
        while g:
            x=g.pop()
            if x in done: continue
            done.add(x); ch=True
            for v,c in WR.get(x,()):
                d=r.dom.get(v,frozenset([S[v][4][0] if S[v][4] else 0]))
                r.dom[v]=None if c is None or d is None or len(d)>12 else d|{c}
            g+=CALL.get(x,())
        return ch
    for i in free: enter(i)
    left=set(isinfo); go=True; rounds=0
    while go:
        go=False; rounds+=1
        for i in list(left):
            c=cond.get(i); ok=True
            if c in code_of:
                z=r.func(code_of[c]); ok=z is None or any(z)
            if ok: left.discard(i); r.live.add(i); go=True; enter(info.get(i))
    return r,done,rounds
topic=collections.defaultdict(set)
for i,o in body.items():
    for k,(t,v) in enumerate(o):
        if t==62 and N(v)=='LOG_CREATETOPIC' and k>1:
            st=[w for u,w in o[max(0,k-3):k] if u==65 and 0<=w<len(S) and S[w][1]==3 and S[w][4]]; sec=o[k-1]; sec=sec[1] if sec[0]==64 else (S[sec[1]][4] or [None])[0]
            if st and sec==0: topic[S[st[-1]][4][0]].add(i)
# guilds that the hero can get
got=collections.Counter()
for i,o in body.items():
    inst=None
    for k,(t,v) in enumerate(o):
        if t==80: inst=v
        if t==9 and k>1 and o[k-1]==(65,GUILD) and inst in HEROES or (t==9 and k>2 and o[k-1]==(65,GUILD) and o[k-2][0]==80 and o[k-2][1] in HEROES):
            w=[x for x in o[max(0,k-4):k] if x[0]==65 and x[1]!=GUILD]
            if w: got[N(w[-1][1])]+=1
        if t==62 and N(v)=='NPC_SETTRUEGUILD' and o[k-1][0]==65: got['true '+N(o[k-1][1])]+=1
if __name__=='__main__':
    print('dialogs',len(isinfo),'quests',len(topic),'hero becomes',got.most_common(12))
