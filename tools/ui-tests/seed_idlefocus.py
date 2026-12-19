import sqlite3, sys, datetime as dt
# Seed for idlecpu.ps1 -Focus: one task and a 60-minute focus session that started now.
c = sqlite3.connect(sys.argv[1])
now = dt.datetime.now(dt.UTC).replace(tzinfo=None)
def iso(d): return d.strftime('%Y-%m-%dT%H:%M:%S.0000000Z')
c.execute("insert into Tasks(ListId,Title,Priority,IsCompleted,CreatedAt,UpdatedAt,SortOrder) values(1,'Focus me',1,0,?,?,0)", (iso(now), iso(now)))
tid = c.execute("select Id from Tasks where Title='Focus me'").fetchone()[0]
state = 'focus1|%d|%s|%s|-|60' % (tid, iso(now), iso(now + dt.timedelta(minutes=60)))
c.execute("insert or replace into Settings(SettingKey,SettingValue) values('FocusState',?)", (state,))
c.commit()
