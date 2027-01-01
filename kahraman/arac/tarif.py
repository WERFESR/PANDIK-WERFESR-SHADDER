# The recipe of the hero for other people: what came from the game's own body is written only as how far it was moved.
#   tarif.py <kaynak.bin of `ped own --sources`> <out>
import sys,json,pickle,struct,zlib,collections,numpy as np
SRC,OUT=sys.argv[1:3]; d=open(SRC,'rb').read(); o=0; M=[]
while o<len(d):
    n,t=struct.unpack_from('<II',d,o); o+=8
    a=np.frombuffer(d,np.dtype([('p','<f4',3),('n','<f4',3),('u','<f4',2),('b','<u4',(8,2))]),n,o); o+=n*96
    I=np.frombuffer(d,'<u4',t*3,o).reshape(-1,3); o+=t*12; M.append((a,I))
def joaat(s):
    h=0
    for c in s.lower().encode(): h=(h+c)&0xffffffff; h=(h+(h<<10))&0xffffffff; h^=h>>6
    h=(h+(h<<3))&0xffffffff; h^=h>>11; return (h+(h<<15))&0xffffffff
k=json.load(open('is/kahraman.json')); V=np.array(k['vertices']); T=np.array(k['triangles']); W=k['bones']; P=pickle.load(open('is/parca.pkl','rb'))
assert sum(len(p['P']) for p in P)==len(V) and sum(len(p['I']) for p in P)==len(T)
names=sorted({b for l in W for b,_ in l}); nid={n:i for i,n in enumerate(names)}; S=1024
import re; R=eval(re.search(r'^R=(\{.*?\})',open('blender/doku.py',encoding='utf-8').read(),re.M).group(1))
def table(name):
    x,y,w,h=R[name]; m=3; f=lambda a,b,v:(a+m+v*(b-2*m))/S; u=[(0,0),(1,1)]; v=[(0,0),(1,1)]
    if name=='bas': u=[(0,0),(.3,.15),(.7,.85),(1,1)]; v=[(0,0),(.2,.12),(.62,.83),(.92,1)]
    if name=='govde': v=[(.415,0),(1,1)]
    if name=='kol': v=[(0,0),(.415,1)]
    if name=='bacak': v=[(0,0),(.90,1)]
    return [(a,f(x,w,b)) for a,b in u],[(a,f(y,h,b)) for a,b in v]
def along(t,x): return np.interp(x,[a for a,_ in t],[b for _,b in t])
FROM={'govde':0,'kol':0,'bacak':1,'bas':2,'goz':3,'cizme':1}
# which bone of the game's the hero's bone is, where a corner only took the game's own
vote=collections.defaultdict(collections.Counter); plan=[]; vo=to=0
for p in P:
    n,t=len(p['P']),len(p['I']); m=FROM.get(p['name']); s=None
    if m is not None:
        a,I=M[m]; ap=a['p'].astype(float)
        if p['name']=='cizme': s=np.array([np.argmin(((ap-q)**2).sum(1)) for q in p['P']])
        else:
            by=collections.defaultdict(list)
            for i,u in enumerate(a['u']): by[u.tobytes()].append(i)
            q=p['extra'].get('dur',p['P']); s=[]; last=-1
            for i,(u,x) in enumerate(zip(p['UV'].astype('<f4'),q)):
                c=by.get(u.tobytes()); assert c,(p['name'],i); dd=((ap[c]-x)**2).sum(1); ok=[j for j,e in zip(c,dd) if e<=dd.min()+1e-7]; later=[j for j in ok if j>last]; s.append((later or ok)[0]); last=s[-1]
            s=np.array(s); assert (np.diff(s)>0).all(),p['name']
            for i,j in enumerate(s):
                l=[(h,w) for h,w in a["b"][j].astype(int) if w]
                if len(l)==len(W[vo+i]): 
                    for (h,_),(b,_) in zip(sorted(l,key=lambda x:-x[1]),W[vo+i]): vote[int(h)][b]+=1
    plan.append((p,m,s,vo,to)); vo+=n; to+=t
follow={}
for h,c in vote.items():
    same=[n for n in names if joaat(n)==h]; follow[h]=same[0] if same else c.most_common(1)[0][0]
for h in {int(x) for a,_ in M for x in a['b'][...,0].ravel() if x}:
    if h not in follow: follow[h]=next((n for n in names if joaat(n)==h),'SKEL_Head')
def theirs(j,a):
    d_={}
    for h,w in a['b'][j]:
        if w: d_[follow[int(h)]]=d_.get(follow[int(h)],0)+float(w)
    s=sum(d_.values()); return {n:w/s for n,w in d_.items() if w/s>.004}
b=bytearray(); b+=struct.pack('<H',len(names))+b''.join(struct.pack('<I',joaat(n)) for n in names); b+=struct.pack('<H',len(follow))+b''.join(struct.pack('<IH',h,nid[n]) for h,n in follow.items()); b+=struct.pack('<H',len(plan)); st=collections.Counter()
for p,m,s,vo,to in plan:
    n,t=len(p['P']),len(p['I']); lay=m is not None and p['name']!='cizme'; b+=struct.pack('<BB',255 if m is None else m,int(lay))
    if lay:
        L=table(p['name'])
        for x in L: b+=struct.pack('<B',len(x))+b''.join(struct.pack('<dd',*q) for q in x)
        u=M[m][0]['u'][s].astype(float); e=np.abs(np.stack([along(L[0],u[:,0]),along(L[1],u[:,1])],1)-V[vo:vo+n,6:8]).max(); assert e<2e-6,(p['name'],e)
    b+=struct.pack('<II',n,t); v=V[vo:vo+n]; X=np.hstack([v[:,:6],v[:,8:12]])*1e6
    if m is not None:
        a=M[m][0]; base=np.round(np.hstack([a['p'][s],a['n'][s]]).astype(float)*1e6); X[:,:6]-=base; X[:,6:9]-=base[:,3:6]
    X=np.round(X).astype('<i4'); U=np.round(v[:,6:8]*1e6).astype('<i4')
    for i in range(n):
        if m is not None: b+=struct.pack('<I',s[i])
        b+=X[i].tobytes()
        if not lay: b+=U[i].tobytes()
        l=W[vo+i]; q=theirs(s[i],a) if lay else None
        if q and set(q)=={x for x,_ in l} and all(abs(q[x]-w)<1.5e-4 for x,w in l): b.append(255); st[p['name'],'same']+=1
        else: st[p['name'],'own']+=1; b.append(len(l)); b+=b''.join(struct.pack('<HH',nid[x],round(w*1e4)) for x,w in l)
    tri=T[to:to+t]-vo
    if m is None: b+=tri.astype('<u4').tobytes()
    else:
        look={tuple(x):i for i,x in enumerate(M[m][1].tolist())}; has=set(s.tolist()) if p['name']!='cizme' else ()
        for x in tri:
            j=look.get(tuple(s[x].tolist())) if has else None
            if j is None: b+=struct.pack('<IIII',0xffffffff,*x.tolist()); st[p['name'],'tri own']+=1
            else: b+=struct.pack('<I',j); st[p['name'],'tri']+=1
open(OUT,'wb').write(b'KARATRF1'+zlib.compress(bytes(b),9)); print(dict(st)); print(len(names),'bones',len(b),'bytes',len(zlib.compress(bytes(b),9)),'packed')
