class _Any:
    def __getattr__(self, k): return _Any()
    def __call__(self, *a, **k): return _Any()
def __getattr__(k):
    if k.startswith("__"): raise AttributeError(k)
    return _Any()
