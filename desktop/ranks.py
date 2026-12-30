"""Convert the two word2word resources in the current folder to a compact reciprocal-rank table."""
import pickle,sys
class DataOnly(pickle.Unpickler):
 def find_class(self,*args):raise ValueError("Only plain dictionaries accepted")
def pairs(path):
 with open(path,"rb") as f:a,b,c=DataOnly(f).load()
 ret={}
 for w,i in a.items():
  if not w.isalpha():continue
  for k,j in enumerate(c.get(i,[])):
   if b[j].isalpha():
    key=(w.lower(),b[j].lower())
    ret[key]=max(ret.get(key,0),10-k)
 return ret
if __name__=="__main__":
 e,f=pairs(sys.argv[1]),pairs(sys.argv[2])
 with open("ranks.tsv","w",encoding="utf-8",newline="\n") as out:
  for x,y in sorted(e.keys()|{(y,x) for x,y in f}):
   a,b=e.get((x,y),0),f.get((y,x),0)
   if (a*b>0 or max(a,b)>=10) and (len(x)>1 and len(y)>1):
    out.write(f"{x}\t{y}\t{a}\t{b}\n")

