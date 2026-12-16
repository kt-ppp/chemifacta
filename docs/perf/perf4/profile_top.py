import re,sys
L=open(sys.argv[1],errors='ignore').read().split('\n')
frames=[];cur=None;last=None
for l in L:
    if l.startswith('FRAME: total:'):
        cur={'t':float(l.split()[2]),'f':[]};frames.append(cur)
    elif l.startswith('PROBE'):
        if cur is not None: cur['after']=l
    elif l.startswith('ACCUM'): cur=None
    elif cur is not None:
        m=re.match(r'\d+:(.*)',l)
        if m: last=m.group(1);continue
        m=re.match(r'\ttotal: ([\d.e-]+)/.*self: ([\d.e-]+)/.*tcalls: (\d+)',l)
        if m: cur['f'].append((last,float(m[1]),float(m[2]),int(m[3])))
for f in frames:
    if f['t']<0.08: continue
    print('=== %.0f ms'%(f['t']*1000))
    for n,t,s,c in sorted(f['f'],key=lambda x:-x[2])[:int(sys.argv[2])]:
        print('  self %6.0f total %6.0f calls %5d  %s'%(s*1000,t*1000,c,n.replace('res://scripts/','')))
