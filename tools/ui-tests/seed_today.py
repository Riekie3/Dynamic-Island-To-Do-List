import sqlite3, sys, datetime as dt
# Seed for today_search.ps1: usage seed_today.py <db> [count]. Replaces all tasks. Lists 1 = Personal, 2 = Office Work.
# With a count it only adds that many filler tasks (for timing the search); otherwise the small set the script checks.
db = sys.argv[1]
c = sqlite3.connect(db)
now = dt.datetime.now(dt.UTC).replace(tzinfo=None)
loc = dt.datetime.now()
def iso(d): return d.strftime('%Y-%m-%dT%H:%M:%S.0000000Z')
def day(n): return (loc + dt.timedelta(days=n)).strftime('%Y-%m-%dT00:00:00')
c.execute('delete from Tasks')
rows = [
  # list, title, notes, due, done
  (2, 'Late report', None, day(-2), 0),
  (1, 'Pay rent', None, day(0), 0),
  (1, 'Buy milk', None, day(1), 0),
  (2, 'Plan holiday', None, day(10), 0),
  (2, 'Call supplier about contract', 'March paperwork and the old invoice', None, 0),
  (1, 'Invoice customer', None, None, 0),
  (1, 'Finished today', None, day(0), 1),
]
for i, (lst, title, notes, d, done) in enumerate(rows):
    created = now - dt.timedelta(hours=10 - i)
    c.execute("""insert into Tasks(ListId,Title,Description,Priority,IsCompleted,CreatedAt,UpdatedAt,CompletedAt,DueDate,DueHasTime,SortOrder)
                 values(?,?,?,1,?,?,?,?,?,0,?)""",
              (lst, title, notes, done, iso(created), iso(created), iso(now) if done else None, d, i))
if len(sys.argv) > 2:
    n = int(sys.argv[2]); vocab = ['invoice','supplier','call','pay','rent','report','slides','plants','water','car','insurance','lorry']
    import random; r = random.Random(7)
    def sentence(k):
        s = ''
        while len(s) < k: s += r.choice(vocab) + ' '
        return s[:k]
    for i in range(n):
        c.execute("""insert into Tasks(ListId,Title,Description,Priority,IsCompleted,CreatedAt,UpdatedAt,SortOrder)
                     values(?,?,?,1,0,?,?,?)""", (1 + i % 2, sentence(30), sentence(100), iso(now), iso(now), 100 + i))
c.commit()
print('seeded')
