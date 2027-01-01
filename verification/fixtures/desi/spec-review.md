# DESI-001 independent specification review · 2027-01-01

**Accept the coordinate and frame mapping for exposure 83540.** I derived it from
[DESI DR1, night 20210405](https://data.desi.lbl.gov/public/dr1/spectro/data/20210405/00083540/)
and checked it with Gaussian-weighted moments before inspecting any finder outputs.

For each exact image extension name, pair zero-based FITS cube plane
`i` with JSON `frames[str(i+1)]`. Each corresponding T table contains
121 chronologically ordered records. Use numeric frame order. JSON
`x_expected,y_expected` match PMGSTARS **ROW,COL** and their integer
parts match header `ROI` in that order. Each ROIWIDTH is 25,25 for
a 50 × 50 image. The empirical pixel convention places the ROI center
between indices 24 and 25. With integer pixel centers, the conversion is

```text
column = y_centroid − ROI[1] + 24.5
row    = x_centroid − ROI[0] + 24.5
```

For GUIDE0_0 frame 1, ROI (295,1374), this gives (24.718520,22.787913)
pixels. Interpreting JSON x as the column gives (22.787913,24.718520).
For a transposed image or a finder reporting half-integer pixel centers,
transform the reported coordinates into this same convention first.

All 1,304 enabled and aligned references count toward the comparison,
including those without FWHM. Per-frame counts match `nstars`. The other
148 entries have both flags false and repeat the preceding coordinates
exactly. Keep their images for replay and account for them separately.
They cannot establish false detections or position errors.

## Independent check

I subtracted the median of each stamp and iterated a Gaussian window
of sigma 3 pixels from the geometric center. This gives the stellar core
more weight than distant background fluctuations and uses no JSON position
to initialize the measurement. Median radial discrepancies in pixels were

| Hypothesis | Median |
|---|---:|
| Mapping above | 0.0706 |
| Exchange axes | 1.2878 |
| Reflect both axes | 2.6165 |
| Add 0.5 on both axes | 0.7011 |
| Subtract 0.5 on both axes | 0.7204 |
| Next image vs same image on matched valid subset | 1.1519 vs 0.0686 |
| Previous image vs same image on matched valid subset | 1.1522 vs 0.0691 |

The correct mapping gave a 95th percentile of 0.2424 and maximum of
1.2151 pixels. These figures distinguish conventions. They do not set
a finder tolerance. Count misses against all valid references and report
radial errors for detections, with a common subset for paired comparisons.
If a single fraction is desired, report the fraction of all valid references
recovered within one pixel as a pixel-scale diagnostic. A tolerance for
guiding performance would require a separate error budget. DESI measured
the same images, so agreement cannot establish absolute astrometric accuracy.
One exposure with repeated observations of 12 stars also cannot establish
generalization to other cameras or closed-loop performance.

## Reproduction

Run in the directory with the original files using Python with Astropy
8.0.3 and NumPy 2.6.0. The SHA-256 checks identify the reviewed inputs.

```sh
sha256sum -c <<'HASH'
dd1d4759b30ec0ad52ebec560718cb6afaebb858ee2498b94f046c7ee9eb8fd2  centroids-00083540.json
c60f115bf0b70c8d00b33c1622b96dd20a69fa8a273f03c2c0f3bbd956864350  guide-rois-00083540.fits.fz
HASH
python3 - <<'PY'
import json
import numpy as np
from astropy.io import fits

f=fits.open('guide-rois-00083540.fits.fz')
j=json.load(open('centroids-00083540.json'))
names=sorted(h.name for h in f if isinstance(h,fits.CompImageHDU))
frames=[j["frames"][str(i)] for i in range(1,122)]
ref=np.array([[[fr[n][a+"_centroid"] for a in "xy"] for fr in frames] for n in names])
ok=np.array([[fr[n]["enabled"] and fr[n]["aligned"] for fr in frames] for n in names])
origin=np.array([np.fromstring(f[n].header["ROI"],sep=",") for n in names])[:,None,:]-25
data=np.stack([f[n].data for n in names])
r,c=np.indices((50,50))
for n, good, start, points in zip(names,ok,origin,ref):
    t=f[n+"T"].data
    assert len(t)==121 and np.all(np.diff(t["MJD-OBS"])>0)
    assert f[n].header["ROIWIDTH"]=="25,25"
    assert np.all(points[1:][~good[1:]]==points[:-1][~good[1:]])
    for fr,p in zip(frames,points):
        s=fr[n]
        assert s["enabled"] == s["aligned"]
        exp=np.array([s["x_expected"],s["y_expected"]])
        assert np.all(np.floor(exp)==start+25)
        assert np.all(exp+[s["x_error"],s["y_error"]]==p)
    assert any(star["GFA_LOC"]==n.split("_")[0] and np.all(exp==[star["ROW"],star["COL"]]) for star in f["PMGSTARS"].data)
assert np.all(ok.sum(axis=0)==[fr["nstars"] for fr in frames])
assert ok.sum()==1304 and ok[:,0].all()

a=data-np.median(data,axis=(-2,-1),keepdims=True)
u,v=24.5,24.5
for _ in range(10):
    w=a*np.exp(-((r-u)**2+(c-v)**2)/18)
    u,v=[(w*b).sum((-2,-1),keepdims=True)/w.sum((-2,-1),keepdims=True) for b in (r,c)]
pos=np.stack([u.squeeze(),v.squeeze()],axis=-1)
d=ref-origin-0.5
def test(x,mask=ok):
    print(np.round(np.percentile(np.linalg.norm((x-d)[mask],axis=-1),[50,95,100]),4))
for t in (pos,pos[...,::-1],49-pos,pos+0.5,pos-0.5):
    test(t)
for lag in (-1,1):
    valid=ok & np.roll(ok,lag,axis=1)
    valid[:,0 if lag==1 else -1]=False
    test(np.roll(pos,lag,axis=1),valid)
    test(pos,valid)
PY
```
