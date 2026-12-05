"""Migration 004 on a read-only snapshot of a real 0.1.7 database (gate 6). stdlib only.
Usage: python -I mig004-qa.py <real.db> <004.sql> <work_dir>"""
import os, sqlite3, sys
sys.stdout.reconfigure(encoding="utf-8")
src, sql_path, work = sys.argv[1:4]
snap = os.path.join(work, "snap.db"); bak = os.path.join(work, "snap.db.bak-v3")
for p in (snap, bak):
    if os.path.exists(p): os.remove(p)
ro = sqlite3.connect(f"file:{src}?mode=ro", uri=True)
dst = sqlite3.connect(snap); ro.backup(dst); ro.close(); dst.close()
problems = []
def check(c, m):
    print(("  ok  " if c else "  FALHA ") + m)
    if not c: problems.append(m)
def tables(c): return [r[0] for r in c.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")]
def cols(c, t): return [r[1] for r in c.execute(f"PRAGMA table_info({t})")]
def rows(c, t, cs): return sorted(c.execute(f"SELECT {','.join(cs)} FROM {t}").fetchall(), key=repr)
conn = sqlite3.connect(snap, isolation_level=None)
v = conn.execute("PRAGMA user_version").fetchone()[0]
check(v == 3, f"banco real está na versão 3 (é {v})")
before = {t: (cols(conn, t), rows(conn, t, cols(conn, t))) for t in tables(conn)}
print("  tabelas/linhas antes:", {t: len(r) for t, (c, r) in before.items()})
conn.execute("VACUUM INTO ?", (bak,))
conn.execute("PRAGMA foreign_keys = OFF")
conn.execute("BEGIN")
try:
    for stmt in [s for s in open(sql_path, encoding="utf-8").read().split(";\n") if s.strip()]:
        conn.execute(stmt)
    fk = conn.execute("SELECT count(*) FROM pragma_foreign_key_check").fetchone()[0]
    check(fk == 0, f"foreign_key_check vazio ({fk})")
    conn.execute("PRAGMA user_version = 4")
    conn.execute("COMMIT")
except Exception as e:
    conn.execute("ROLLBACK"); check(False, f"migração falhou: {e}")
conn.execute("PRAGMA foreign_keys = ON")
check(conn.execute("PRAGMA user_version").fetchone()[0] == 4, "user_version = 4")
for t, (cs, rs) in before.items():
    check(t in tables(conn), f"tabela {t} existe")
    if t in tables(conn):
        check(rows(conn, t, cs) == rs, f"{t}: {len(rs)} linhas, colunas antigas idênticas")
new = set(tables(conn)) - set(before)
check(new == {"song_jobs", "queue_items"}, f"tabelas novas {sorted(new)}")
check({"source_url", "reference_source_url"} <= set(cols(conn, "songs")), "songs ganhou source_url/reference_source_url")
check(conn.execute("PRAGMA integrity_check").fetchone()[0] == "ok", "integrity_check ok")
b = sqlite3.connect(bak)
check(b.execute("PRAGMA user_version").fetchone()[0] == 3 and all(rows(b, t, cs) == rs for t, (cs, rs) in before.items()), "backup bak-v3 igual ao original")
b.close()
print("RESULTADO:", "OK" if not problems else f"{len(problems)} FALHA(S)")
sys.exit(1 if problems else 0)
