# old numbering to new: python3 convert.py old.bin H newcount out.bin
import sys,numpy as np
src,H,out=sys.argv[1],int(sys.argv[2]),sys.argv[3]
pc=lambda x:bin(x).count('1')
reach=[[[0]*64 for _ in range(5)] for _ in range(2)]
for s in range(64):
  for t in range(64):
    df=t%8-s%8;dr=t//8-s//8;af,ar=abs(df),abs(dr)
    st=(af==0)!=(ar==0);di=af==ar and af;pw=af==1 and 8<=s<56
    for o in range(2):
      for k,h in enumerate([pw and dr==(1,-1)[o],af*ar==2,di,st,st or di]):
        if h: reach[o][k][s]|=1<<t
first=[[[0]*64 for _ in range(5)] for _ in range(2)];c=0
for o in range(2):
  for k in range(5):
    for s in range(64): first[o][k][s]=c;c+=pc(reach[o][k][s])
def old(o,k,s,v,w,t): return (v*5+w)*c+first[o][k][s]+pc(reach[o][k][s]&((1<<t)-1))
used=[[1,1,0,1,0],[1]*5,[1,1,1,1,0],[1,1,1,1,0],[1]*5]
new={};n=0;rows=[]
for o in range(2):
  for k in range(5):
    for v in range(2):
      for w in range(5):
        if not used[k][w]: continue
        mut=k==w and (k or o!=v)
        if mut and o>v: continue
        for s in range(64):
          for t in range(64):
            if reach[o][k][s]>>t&1 and not(mut and o==v and t<s):
              new[(o,k,s,v,w,t)]=n;n+=1;rows.append([old(o,k,s,v,w,t)])
for o in range(2):
  for k in range(5):
    for v in range(2):
      for w in range(5):
        if used[k][w]: continue
        for s in range(64):
          for t in range(64):
            if reach[o][k][s]>>t&1: rows[new[(v,w,t,o,k,s)]].append(old(o,k,s,v,w,t))
d=np.fromfile(src,np.uint8);P=10*c
r=d[:P*H].reshape(P,-1,32).copy();lo=(r[:,:,0::2]^0x80).view(np.int8);hi=r[:,:,1::2].view(np.int8)
w=np.concatenate([lo,hi],2).reshape(P,H).astype(np.int16)
N=w[[x[0] for x in rows]].copy()
for i,x in enumerate(rows):
  for y in x[1:]: N[i]+=w[y]
print(n,'pairs; clamped',int((abs(N)>127).sum()))
N=np.clip(N,-127,127).astype(np.int8)
def pack(N,H):
  q=N.reshape(len(N),-1,32).view(np.uint8);z=np.empty_like(q);z[:,:,0::2]=q[:,:,:16]^0x80;z[:,:,1::2]=q[:,:,16:];return z.tobytes()
rest=d[P*H:]
if len(sys.argv)>4: # narrower: keep the first T of each half
  T=int(sys.argv[4])//2;idx=np.r_[0:T,H//2:H//2+T];N=N[:,idx]
  a=(768*4+1)*H*2;i16=rest[:a].view(np.int16).reshape(-1,H)[:,idx]
  b=8*H*16;l=rest[a:a+b].reshape(8,H//4,16,4)[:,[j for j in range(H//4) if (j*4)%(H//2)<T]]
  rest=b''.join([i16.tobytes(),l.tobytes(),rest[a+b:].tobytes()])
else: rest=rest.tobytes()
f=pack(N,0)+rest
f+=b'\0'*(-len(f)%64);open(out,'wb').write(f);print(len(f))
