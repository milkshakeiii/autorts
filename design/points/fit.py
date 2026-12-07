"""Fits the combat formula in data/points.toml to random unit designs from the lab.

lab-random.csv: 600 random designs, from
  cargo run --release -p autorts-tools --example lab -- random 600 SEED
Run: python3 design/points/fit.py design/points/lab-random.csv
The "base" fit is the one draft 4 uses (R^2 0.91, typical error x1.37).
"""
import sys, numpy as np
rows=[]
for line in open(sys.argv[1]):
    if not line.startswith('csv,'): continue
    f=line.strip().split(',')
    if len(f) < 18: continue
    try:
        r=dict(hp=float(f[1]),dmg=float(f[2]),cd=float(f[3]),rng=float(f[4]),kind=f[5],tg=f[6],splash=float(f[7]),minr=float(f[8]),spd=float(f[9]),dm=float(f[10]),dr=float(f[11]),ds=float(f[12]),fly=int(f[13]),size=int(f[14]),sight=float(f[15]),regen=float(f[16]),v=float(f[17]))
    except ValueError: continue
    if r['v']>0: rows.append(r)
def run(featfn, label):
    names=list(featfn(rows[0]).keys())
    X=np.array([[featfn(r)[n] for n in names] for r in rows]); y=np.log([r['v'] for r in rows])
    coef=np.linalg.lstsq(X,y,rcond=None)[0]; res=y-X@coef
    print("%-40s R^2 %.3f  err x%.2f"%(label,1-res.var()/y.var(),np.exp(res.std())))
    return names,coef,res
def base(r, opts):
    melee=r['rng']<=1.0; dps=r['dmg']/r['cd']
    x={}
    g='m' if melee else 'r'
    for gg in 'mr':
        on = (gg==g)
        x['c_'+gg]=1.0 if on else 0
        if opts.get('sepdef'):
            x['hp_'+gg]=np.log(r['hp']) if on else 0
            for t in ('dm','dr','ds'): x[t+'_'+gg]=-np.log(1-r[t]/100) if on else 0
        else:
            ehp=r['hp']/(1-(r['dm']+r['dr']+r['ds'])/300)
            x['ehp_'+gg]=np.log(ehp) if on else 0
        x['dps_'+gg]=np.log(dps) if on else 0
        x['spd_'+gg]=np.log(r['spd']) if on else 0
        if opts.get('flyg'): x['fly_'+gg]=r['fly'] if on else 0
    if not opts.get('flyg'): x['fly']=r['fly']
    x['rng']=0 if melee else np.log(r['rng'])
    x['g_only']=1.0 if r['tg']=='Ground' else 0
    x['a_only']=1.0 if r['tg']=='Air' else 0
    if opts.get('logsplash'): x['splash']=np.log1p(2*r['splash'])
    else: x['splash']=r['splash']
    x['minr']=r['minr']; x['special']=1.0 if r['kind']=='Special' else 0
    x['size']=r['size']-1; x['sight']=r['sight']-7; x['regen']=r['regen']
    if opts.get('kite'): x['kite']=0 if melee else np.log(r['spd'])*np.log(r['rng'])
    return x
run(lambda r: base(r,{}), 'base')
run(lambda r: base(r,{'sepdef':1}), 'separate defenses')
run(lambda r: base(r,{'flyg':1}), 'fly by melee/ranged')
run(lambda r: base(r,{'logsplash':1}), 'log splash')
run(lambda r: base(r,{'kite':1}), 'kite term')
names,coef,res=run(lambda r: base(r,{'sepdef':1,'flyg':1,'logsplash':1,'kite':1}), 'all')
for n,c in zip(names,coef): print("  %-10s %+.3f"%(n,c))
# worst residuals
idx=np.argsort(-np.abs(res))[:12]
for i in idx:
    r=rows[i]; print("  resid x%.2f  hp%.0f dmg%.1f cd%.2f rng%.1f %s %s spl%.2f spd%.1f def%d/%d/%d fly%d v%.4f"%(np.exp(res[i]),r['hp'],r['dmg'],r['cd'],r['rng'],r['kind'][0],r['tg'][0],r['splash'],r['spd'],r['dm'],r['dr'],r['ds'],r['fly'],r['v']))
