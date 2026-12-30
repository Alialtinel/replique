"""Build the English/French lexical model from ManyThings / Tatoeba fra-eng.zip.
Usage: python train.py fra-eng.zip lex.tsv   (requires numpy).
"""
import re, sys, zipfile, time, numpy as np
from collections import Counter
from pathlib import Path
def split(s):
 return re.findall(r"[^\W_]+",s.lower())
def learn(x,y,idx,seg,prior):
 # estimate p(y | x), normalizing over the competing positions in each sentence
 w=prior.copy()
 for itr in range(6):
  denom=np.bincount(seg,w)
  count=np.bincount(idx,w/denom[seg])
  prob=count/np.bincount(x,count)[x]
  w=(prob[idx]*prior).astype('f')
 return prob,count
def build():
 inp,out=sys.argv[1:]
 A,B={},{}
 def tok(s,d):
  return [d.setdefault(w,len(d)) for w in split(s)]
 start=time.time()
 with zipfile.ZipFile(inp) as f:
  table=[]
  for line in f.open("fra.txt"):
   a,b,_=line.decode('utf-8').split('\t',2)
   x,y=tok(a,A),tok(b,B)
   if 0<len(x)<=55 and 0<len(y)<=55:table.append((x,y))
 print(len(table),len(A),len(B),flush=True)
 a,b=zip(*table);la,lb=[np.array(list(map(len,v)),dtype='i') for v in (a,b)]
 X,Y=[np.concatenate(v,dtype='i') for v in (a,b)]
 del a,b,table
 sz=la*lb
 def position(w):
  return np.arange(w.sum(),dtype='i')-np.repeat(w.cumsum(dtype='i')-w,w)
 t=position(sz);l=np.repeat(lb,sz);u=t//l;v=t%l
 prior=np.exp(-2.5*np.abs((u+.5)/np.repeat(la,sz)-(v+.5)/l)).astype('f')
 sx=np.repeat(la.cumsum(dtype='i')-la,sz)+u
 sy=np.repeat(lb.cumsum(dtype='i')-lb,sz)+v
 del t,l,u,v
 keys,inv=np.unique(X[sx].astype(np.int64)*len(B)+Y[sy],return_inverse=True)
 inv=inv.reshape(-1).astype('i')
 x,y=(keys//len(B)).astype('i'),(keys%len(B)).astype('i')
 print(len(keys),len(inv),round(time.time()-start,2),flush=True)
 p,c=learn(x,y,inv,sy,prior);q,e=learn(y,x,inv,sx,prior)
 A,B=list(A),list(B)
 with open(out,'w',encoding='utf8',newline='\n') as f:
  for i in np.where((np.minimum(c,e)>=2.4)&(p*q>=.0003))[0]:
   f.write(f"{A[x[i]]}\t{B[y[i]]}\t{p[i]:.5f}\t{q[i]:.5f}\t{min(c[i],e[i]):.2f}\n")
 print(round(time.time()-start,2))
if __name__=='__main__':build()
