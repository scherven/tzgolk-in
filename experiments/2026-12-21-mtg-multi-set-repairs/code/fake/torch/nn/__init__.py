class Module: pass
def __getattr__(k):
    if k.startswith("__"): raise AttributeError(k)
    return object
