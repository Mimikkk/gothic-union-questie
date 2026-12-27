import sys,re,collections; sys.path.insert(0,'.'); from dat import *; sys.stdout.reconfigure(encoding='utf-8')
for g in sys.argv[1:]:
    s=load(g); S=s.sym; N=lambda v:S[v][0].upper() if 0<=v<len(S) else ''
    fnof={N(i):a for a,i in s.fn.items()}
    # who is put into the world, and where; daily routines; guild compares
    ins={}; guild=collections.Counter(); gfun=collections.Counter(); wp=collections.defaultdict(collections.Counter)
    npcof={}
    npcvar=s.by.get('C_INFO.NPC',-1)
    for a,i in s.fn.items():
        o=list(s.ops(a)); nm=N(i)
        for k,(t,v) in enumerate(o):
            f=N(v) if t==62 else N(s.fn[v]) if t==61 and v in s.fn else ''
            if f=='WLD_INSERTNPC' and k>1:
                n=o[k-2][1]; w=o[k-1][1]
                if o[k-1][0]==65 and S[w][1]==3 and S[w][4]: ins.setdefault(N(n) if o[k-2][0] in(64,65,67) else '',S[w][4][0])
            if f.startswith('TA_') or f=='TA_MIN':
                w=o[k-1][1]
                if o[k-1][0]==65 and 0<=w<len(S) and S[w][1]==3 and S[w][4]: wp[nm][S[w][4][0]]+=1
            if t==9 and k>1 and o[k-1][0]==65 and o[k-1][1]==npcvar: npcof[nm]=N(o[k-2][1])
            if t in(16,17) and k>1:
                for x,y in((o[k-1],o[k-2]),(o[k-2],o[k-1])):
                    if x[0]==65 and N(x[1])=='C_NPC.GUILD': guild[N(y[1]) if y[0]==65 else y[1]]+=1; gfun[nm]+=1
    print('=====',g,'inserted',len(ins),'routines',len(wp),'dialogs with a person',len(npcof)); print('guild compares',guild.most_common(16))
    # topics -> person -> waypoint
    made={}
    for a,i in s.fn.items():
        o=list(s.ops(a))
        for k,(t,v) in enumerate(o):
            if t==62 and N(v)=='LOG_CREATETOPIC':
                st=[w for u,w in o[max(0,k-3):k] if u==65 and 0<=w<len(S) and S[w][1]==3 and S[w][4]]
                sec=o[k-1]; sec=sec[1] if sec[0]==64 else (S[sec[1]][4] or [None])[0]
                if st and sec==0: made.setdefault(S[st[-1]][4][0],[]).append(N(i))
    dl=sorted(npcof,key=len,reverse=True); 
    def person(f):
        b=re.sub('_(INFO|CONDITION)$','',f)
        while b:
            if b in npcof: return npcof[b]
            b=b.rpartition('_')[0]
    area=collections.Counter(); miss=0; ok=0; pre=lambda w:re.sub(r'\d+','#',w)
    ex=[]
    for T,fs in made.items():
        w=None
        for f in fs:
            p=person(f)
            if not p: continue
            num=re.search(r'_(\d+)_',p+'_'); r=[x for x in wp if num and x.endswith('_'+num[1])]; r.sort(key=lambda x:('START' not in x,'PRESTART' in x))
            c=wp[r[0]].most_common(1)[0][0] if r else ins.get(p)
            if c: w=c; break
        if w: ok+=1; area['_'.join(re.split(r'[_ ]',w)[:2])]+=1; ex.append((T,w))
        else: miss+=1
    print('quests',len(made),'with a place',ok,'without',miss,'started by dialog',sum(any(person(f) for f in fs) for fs in made.values()))
    print(area.most_common(40)); 
    if g!='km': print(ex[:25])
