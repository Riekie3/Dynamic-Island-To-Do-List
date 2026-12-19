import sqlite3, sys, datetime as dt
# Seed for focus.ps1: usage seed_focus.py <db> [due_in_seconds]. Replaces all tasks with a small set (list 1 = Personal).
# With due_in_seconds, "Plan holiday" is due that many seconds from now (with a time), so a reminder fires while a focus session runs.
db = sys.argv[1]
c = sqlite3.connect(db)
now = dt.datetime.now(dt.UTC).replace(tzinfo=None)
def iso(d): return d.strftime('%Y-%m-%dT%H:%M:%S.0000000Z')
c.execute('delete from Tasks'); c.execute('delete from Steps')
rows = [(1, 'Buy milk'), (1, 'Pay rent'), (1, 'Plan holiday'), (1, 'Call supplier')]
for i, (lst, title) in enumerate(rows):
    created = now - dt.timedelta(hours=10 - i)
    c.execute("insert into Tasks(ListId,Title,Priority,IsCompleted,CreatedAt,UpdatedAt,SortOrder) values(?,?,1,0,?,?,?)",
              (lst, title, iso(created), iso(created), i))
if len(sys.argv) > 2:
    due = dt.datetime.now() + dt.timedelta(seconds=int(sys.argv[2]))
    c.execute("update Tasks set DueDate=?, DueHasTime=1 where Title='Plan holiday'", (due.strftime('%Y-%m-%dT%H:%M:%S'),))
c.commit()
print('seeded')
