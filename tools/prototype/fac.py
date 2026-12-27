import sys; g=sys.argv[1]; sys.argv=['reach.py',g]; exec(open('reach.py',encoding='utf8').read().replace("if __name__=='__main__':","if False:"))
P={'g1':{'Old Camp':[0,3,2,1,4],'New Camp':[0,8,7,6],'Sect':[0,12,13]},'g2':{'Militia':[0,2,1],'Mercenaries':[0,7,6],'Monastery':[0,5,4]},'km':{'GIL_MIL':[0,2,3],'GIL_SLD':[0,7,3],'none yet':[0,3]}}[g]
top={'g1':6,'g2':6,'km':7}[g]; res={}
t0=time.time()
for f,gs in P.items():
    first={}
    for c in range(1,top+1):
        r,done,n=solve(gs,c)
        for T,fs in topic.items():
            if T not in first and fs&done: first[T]=c
    res[f]=first; print(f,'reachable',len(first),'by chapter',[sum(v==c for v in first.values()) for c in range(1,top+1)],'%.0f s'%(time.time()-t0),'dialogs dead',len(isinfo)-len(r.live),flush=True)
F=list(res); allq=set(topic)
every=set.intersection(*(set(res[f]) for f in F)); print('in every faction',len(every),'only',{f:len([T for T in res[f] if all(T not in res[h] for h in F if h!=f)]) for f in F},'never',len(allq-set.union(*(set(res[f]) for f in F))))
free_=set(free); print('created outside of dialogs',sum(all(i in free_ for i in fs) for fs in topic.values()))
if g!='km':
    for f in F: print(f,'only:',[T for T in res[f] if all(T not in res[h] for h in F if h!=f)][:30])
    print('never:',list(allq-set.union(*(set(res[f]) for f in F)))[:20])
    print({c:[T for T,k in res[F[0]].items() if k==c][:12] for c in range(1,top+1)})
