# Lists how far the Rust pictures are from the C# ones, away from edges (guide R2.7: within 3 of 255).
import struct, sys, zlib


def read(p):
    d = open(p, 'rb').read(); i = 8; idat = b''
    while i < len(d):
        n = struct.unpack('>I', d[i:i + 4])[0]; t = d[i + 4:i + 8]
        if t == b'IHDR': w, h, _, ct = struct.unpack('>IIBB', d[i + 8:i + 18])
        if t == b'IDAT': idat += d[i + 8:i + 8 + n]
        i += 12 + n
    raw = zlib.decompress(idat); c = 4 if ct == 6 else 3; s = w * c; rows = []; prev = bytearray(s); k = 0
    for _ in range(h):
        f = raw[k]; line = bytearray(raw[k + 1:k + 1 + s]); k += s + 1
        for x in range(s):
            a = line[x - c] if x >= c else 0; b = prev[x]; e = prev[x - c] if x >= c else 0
            if f == 1: add = a
            elif f == 2: add = b
            elif f == 3: add = (a + b) // 2
            elif f == 4:
                q = a + b - e; pa, pb, pc = abs(q - a), abs(q - b), abs(q - e)
                add = a if pa <= pb and pa <= pc else b if pb <= pc else e
            else: add = 0
            line[x] = (line[x] + add) & 255
        rows.append(line); prev = line
    return w, h, c, rows


def main(folder, names):
    for name in names:
        w, h, c, a = read(f'{folder}/{name}-csharp.png'); _, _, d, b = read(f'{folder}/{name}-rust.png')

        def px(rows, n, x, y): return rows[y][x * n:x * n + 3]

        def flat(x, y):
            p = px(a, c, x, y)
            return all(max(abs(i - j) for i, j in zip(p, px(a, c, x + u, y + v))) <= 6
                       for u in (-1, 0, 1) for v in (-1, 0, 1))

        off = []; total = 0; worst = 0
        for y in range(1, h - 1):
            for x in range(1, w - 1):
                if not flat(x, y): continue
                total += 1
                m = max(abs(i - j) for i, j in zip(px(a, c, x, y), px(b, d, x, y)))
                worst = max(worst, m)
                if m > 3: off.append((x, y))
        box = (min(p[0] for p in off), min(p[1] for p in off), max(p[0] for p in off), max(p[1] for p in off)) if off else None
        print(f'{name:20} flat pixels {total}, over 3: {len(off)}, worst {worst}, box {box}')


main(sys.argv[1], sys.argv[2:])
