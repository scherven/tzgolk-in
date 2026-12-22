import sys; sys.path.insert(0,"/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from scipy.optimize import brentq
import warnings; warnings.filterwarnings("ignore")
gh_x,gh_w=np.polynomial.hermite_e.hermegauss(61); gh_w=gh_w/gh_w.sum()
sig=lambda x:1/(1+np.exp(-x))
def V_of(sa,sf,dmu=0.0):
    """variance over decks of the field win prob: s_i~N(dmu,sa^2), field N(0,sf^2)"""
    x=dmu+sa*gh_x[:,None]; y=sf*gh_x[None,:]; p=(sig(x-y)*gh_w[None,:]).sum(1); m=(p*gh_w).sum(); return ((p-m)**2*gh_w).sum()
def sigma_of(V,sf=None,dmu=0.0):
    f=lambda s:V_of(s,s if sf is None else sf,dmu)-V
    return brentq(f,1e-4,3.0) if V>1e-8 else 0.0
def ceiling(tau,dmu=0.0):
    """best log-loss gain and AUC when d~N(dmu,tau^2) is known exactly"""
    x=np.linspace(-6,6,4001); w=np.exp(-x*x/2); w/=w.sum(); d=dmu+tau*x; p=sig(d)
    H=-(p*np.log(p)+(1-p)*np.log(1-p)); g=np.log(2)-(H*w).sum()
    # AUC: d is increasing; positives weight p*w, negatives (1-p)*w
    P=p*w/(p*w).sum(); Q=(1-p)*w/((1-p)*w).sum(); c=np.cumsum(Q); a=(P*(c-Q/2)).sum(); acc=(np.maximum(p,1-p)*w).sum()
    return g,a,acc
if __name__=="__main__":
    for V in (0.0105,0.0100,0.0039,0.0028,0.005,0.0098):
        s=sigma_of(V); g,a,acc=ceiling(s*2**.5); print(f"V {V:.4f} sd(p) {V**.5:.4f} sigma_logit {s:.3f} ceiling gain {g:.4f} auc {a:.4f} acc {acc:.4f}   sigma^2/4 {s*s/4:.4f} 4V {4*V:.4f}")
