import sqlite3, sys
# Seed for steps.ps1: usage seed_steps.py <db>. Gives "Pay rent" three steps (the first one done).
c = sqlite3.connect(sys.argv[1])
t = c.execute("select Id from Tasks where Title='Pay rent'").fetchone()[0]
for i, (name, done) in enumerate([('Step a', 1), ('Step b', 0), ('Step c', 0)]):
    c.execute('insert into Steps(TaskId,Title,IsDone,SortOrder) values(?,?,?,?)', (t, name, done, i))
c.commit()
