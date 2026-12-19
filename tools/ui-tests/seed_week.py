import sqlite3, sys, datetime as dt
# Seed for week.ps1: usage seed_week.py <db>. Fills DoneLog and FocusLog for this week and the weeks before (local days).
# This week (Monday to today): 1, 2, 0, 3, 2 ... on the days that have already begun; last week 14 ticks, two weeks back 6.
db = sys.argv[1]
c = sqlite3.connect(db)
loc = dt.datetime.now()
monday = (loc - dt.timedelta(days=loc.weekday())).replace(hour=12, minute=0, second=0, microsecond=0)
def utc_text(local):
    u = local.astimezone(dt.timezone.utc).replace(tzinfo=None)
    return u.strftime('%Y-%m-%dT%H:%M:%S.0000000Z')
def add(local, n=1):
    for i in range(n):
        c.execute('insert into DoneLog(TaskId,DoneAt) values(?,?)', (1000 + i, utc_text(local.replace(minute=i))))
c.execute('delete from DoneLog'); c.execute('delete from FocusLog')
this_week = [3, 1, 4, 2, 5, 0, 0]
for d, n in enumerate(this_week):
    day = monday + dt.timedelta(days=d)
    if day.date() <= loc.date(): add(day, n)
for d, n in enumerate([2, 3, 1, 4, 2, 1, 1]): add(monday - dt.timedelta(days=7) + dt.timedelta(days=d), n)
for d, n in enumerate([1, 2, 0, 1, 2, 0, 0]): add(monday - dt.timedelta(days=14) + dt.timedelta(days=d), n)
c.execute('insert into FocusLog(TaskId,StartedAt,Minutes) values(?,?,?)', (1, utc_text(monday), 25))
c.execute('insert into FocusLog(TaskId,StartedAt,Minutes) values(?,?,?)', (2, utc_text(monday + dt.timedelta(hours=1)), 50))
c.execute('insert into FocusLog(TaskId,StartedAt,Minutes) values(?,?,?)', (2, utc_text(monday + dt.timedelta(hours=2)), 60))
c.commit()
print('seeded')
