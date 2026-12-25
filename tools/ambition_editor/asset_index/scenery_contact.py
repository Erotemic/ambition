"""Offline contact checks for flat scenery cards, in world-space XY.

The anchor of a sprite is not necessarily its visible contact edge. These
helpers use the untrimmed logical raster, with the same alpha threshold as
scene picking. No projection, baked shadows, physics or collision implied.
"""
from dataclasses import dataclass, replace
import numpy as np


@dataclass(frozen=True)
class Profile:
    x: np.ndarray
    top: np.ndarray
    bottom: np.ndarray
    z: float
    dx: float


def profile(card, frame, threshold=128):
    """Per-column opaque top and bottom in world units, honoring flips."""
    if card.plane != 'xy':
        raise ValueError('Contact profiles require XY cards')
    a=np.asarray(frame.image.convert('RGBA'))[...,3]>=threshold
    nx,ny=card.repeat
    if a.size*nx*ny>32_000_000:
        raise ValueError('Repeated contact raster exceeds 32 million pixels')
    lw,lh=frame.logical_size or frame.image.size
    if (nx,ny)!=(1,1): a=np.tile(a,(ny,nx))
    lw*=nx;lh*=ny
    if card.flip:
        a=a[:,::-1]
    h,w=a.shape
    if card.clip_rect is not None:
        x0,y0,x1,y1=card.clip_pixels((w,h));a=a.copy()
        a[:y0]=False;a[y1:]=False;a[:,:x0]=False;a[:,x1:]=False
    left,top,z=card.corners((lw,lh))[0]
    dx=lw*card.scale/w;dy=lh*card.scale/h
    valid=a.any(axis=0)
    if not valid.any():
        raise ValueError('Empty opaque contact profile')
    xs=left+(np.arange(w)+.5)*dx
    upper=top-np.argmax(a,axis=0)*dy
    lower=top-(h-np.argmax(a[::-1],axis=0))*dy
    return Profile(xs[valid],upper[valid],lower[valid],z,dx)


def contact_offsets(child, parent, *, hanging=False, root_band=12., span=None):
    """Parent-edge minus child-edge offsets at visible attachment columns.

    Ignore leaves, tips and other non-root contours above the lowest root
    band (or below the highest hanging attachment). `span` may constrain
    this region to explicit authored world-space contact x coordinates.
    Reject a support on a different physical plane: front-view alignment
    alone is insufficient for an oblique camera.
    """
    if abs(child.z-parent.z)>1e-6:
        raise ValueError('Child and support must share physical depth')
    edge=child.top if hanging else child.bottom
    m=edge>=edge.max()-root_band if hanging else edge<=edge.min()+root_band
    if span is not None:
        m &= (child.x>=span[0]) & (child.x<=span[1])
    if not m.any():
        raise ValueError('Empty attachment region')
    x=child.x[m]; y=edge[m]
    idx=np.searchsorted(parent.x,x).clip(0,len(parent.x)-1)
    prev=np.maximum(idx-1,0)
    idx=np.where(abs(parent.x[prev]-x)<abs(parent.x[idx]-x),prev,idx)
    match=abs(parent.x[idx]-x)<=parent.dx*.51+1e-6
    pe=parent.bottom if hanging else parent.top
    return pe[idx[match]]-y[match],float(match.mean())


def settle(card, support, load, *, hanging=False, overlap=4., root_band=12., span=None):
    """Move card vertically to its support, and return a contact report.

    Align the sampled root region to the supporting opaque contour.
    For ground cards paint in front; for hanging cards hide the root bar
    behind its ceiling. A discontinuous or narrow support is reported,
    never silently treated as a successful contact.
    """
    card=replace(card,pos=(*card.pos[:2],support.pos[2]))
    p=profile(support,load(support));f=load(card)
    offsets,coverage=contact_offsets(profile(card,f),p,hanging=hanging,root_band=root_band,span=span)
    if coverage<.98 or len(offsets)<3:
        raise ValueError(f'{card.id}: insufficient support coverage {coverage:.1%}')
    delta=float(offsets.max() if hanging else offsets.min())+(overlap if hanging else -overlap)
    card=replace(card,pos=(card.pos[0],round(card.pos[1]+delta,3),card.pos[2]),paint=support.paint+(-1 if hanging else 1))
    return card,measure(card,support,load,hanging=hanging,root_band=root_band,span=span)


def measure(card,support,load,*,hanging=False,root_band=12.,span=None):
    offsets,coverage=contact_offsets(profile(card,load(card)),profile(support,load(support)),hanging=hanging,root_band=root_band,span=span)
    if not len(offsets):
        raise ValueError(f'{card.id}: no matched attachment columns')
    penetration=-offsets if hanging else offsets
    return dict(child=card.id,support=support.id,hanging=hanging,root_band=root_band,span=span,
                coverage=round(coverage,4),contact_fraction=round(float(np.mean(penetration>=-.75))*coverage,4),
                median_overlap=round(float(np.median(penetration)),3),max_gap=round(float(max(0,-penetration.min())),3))
