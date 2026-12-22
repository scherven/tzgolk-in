from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()


def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


rep('''  joint   both
''', '''  joint   both
  adv     which legal move does better than c08's average choice, from the
          games' outcomes: the size of the next policy step (net_study_adv.py)
''')
rep('''    y_t = tr.y_t
    if cfg["lam"]:  # the''', '''    y_t, adv = tr.y_t, None
    if cfg["task"] == "adv":
        from net_study_adv import Adv, summary
        adv = Adv(st, cfg)
        adv.prepare(tr, "train")
        adv.prepare(tu, "tune")
    elif cfg["lam"]:  # the''')
rep('''    key = "ll" if cfg["task"] == "value" else "kl"
''', '''    key = {"value": "ll", "joint": "ll", "distil": "kl", "adv": "mse"}[cfg["task"]]
''')
rep('''        o = predict(model, cfg, tu, teacher=T_tu)
        row = {"step"''', '''        o = predict(model, cfg, tu, teacher=T_tu) if not adv else {}
        row = {"step"''')
rep('''        m = row[key] if cfg["task"] != "joint" else row["ll"]
''', '''        if adv:
            e = adv.evaluate(model, tu, T_tu, False)
            row["mse"], row["mse0"] = float(e["se"].mean() / adv.sd ** 2), float(e["se0"].mean() / adv.sd ** 2)
        m = row[key]
''')
rep('''        if cfg["task"] != "distil":
            o, y = win_logit''', '''        if adv:
            loss = adv.loss(model, tr, rows, r, z, T_tr)
        elif cfg["task"] != "distil":
            o, y = win_logit''')
rep('''        elif pol:
            loss = loss + kl_of''', '''        elif pol and not adv:
            loss = loss + kl_of''')
rep('''    o = predict(model, cfg, te, teacher=T_te)
    secs =''', '''    if adv:
        adv.prepare(te, "test")
        test, o = summary(adv.evaluate(model, te, T_te, True), te)
    else:
        test, o = {}, predict(model, cfg, te, teacher=T_te)
    secs =''')
rep('''    best = min(state["curve"], key=lambda r: r["ll"] if key == "ll" or cfg["task"] == "joint" else r["kl"])
''', '''    best = min(state["curve"], key=lambda r: r[key])
''')
rep('''"tune": {k: best[k] for k in ("ll", "ev", "kl", "agree") if k in best}, "test": {}}
''', '''"tune": {k: best[k] for k in ("ll", "ev", "kl", "agree", "mse", "mse0") if k in best}, "test": test}
''')
rep('''    if "kl" in o:
        row["test"]["kl"], row["test"]["agree"] = float(o["kl"].mean()), float(o["agree"].mean())
''', '''    if "agree" in o:
        row["test"]["kl"], row["test"]["agree"] = float(o["kl"].mean()), float(o["agree"].mean())
''')
rep('''    np.savez(tmp, **{k: v.astype(np.float16) if k == "kl" else v for k, v in o.items()})
''', '''    np.savez(tmp, **{k: v.astype(np.float16) if k == "kl" and not adv else v for k, v in o.items()})
''')
p.write_text(s)
