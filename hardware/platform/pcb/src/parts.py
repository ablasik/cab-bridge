# The parts catalogue of JLCPCB on this computer, renewed when it is older than a week (p/jlc-db/, 0.5 GB, not in git). Plain python3; save.sh runs the check
# parts.py          every part of the order files: does it cost the feeder fee, is there a free one of the same value
# The copy leaves some parts out and counts pieces that JLCPCB must order first, so whether a part is in stock is read on its page or in the order, not here
# parts.py WORDS    search, parts without fee first: parts.py 0805 22uF 25V
import csv, glob, os, re, sqlite3, sys, time, urllib.request
from boards import B

URL, DB, FEE = 'https://cdfer.github.io/jlcpcb-parts-database/jlcpcb-components.sqlite3', 'p/jlc-db/parts.sqlite3', 3.09
LOAD = 1.55  # Standard PCBA, the boards with inner layers: for every kind the machine places, from the free list too. Both prices from the quote of 2026-12-27
MACHINE = {'C7471742'}  # placed by machine by its page at JLCPCB, by hand in the copy
if not os.path.exists(DB) or time.time() - os.path.getmtime(DB) > 7 * 86400:
    print('fetching the catalogue, 0.5 GB')
    os.makedirs(os.path.dirname(DB), exist_ok=True)
    try:
        urllib.request.urlretrieve(URL, DB + '.new')
        os.replace(DB + '.new', DB)
    except OSError as e:
        if not os.path.exists(DB):
            sys.exit(f'no catalogue: {e}')
        print(f'not renewed, the old one is used: {e}')
db = sqlite3.connect(f'file:{DB}?mode=ro', uri=True)
db.row_factory = sqlite3.Row
free = lambda r: r['library_type'] == 'base' or r['preferred']
price = lambda r: float(re.match(r'[^:]*:([\d.]+)', r['price'])[1]) if ':' in r['price'] else 0.0
text = lambda r: f'C{r["lcsc"]:<10} {r["mfr"]:<22} {r["manufacturer"][:22]:<22} {r["package"]:<14} {"free" if free(r) else "fee ":<5} {r["stock"]:>8} pcs {price(r):8.4f} USD  {r["description"][:90]}'


def find(words, n=20):  # every word in the name, package or description. The index inside the file is empty, so the table is read
    w = ' AND '.join(["(mfr || ' ' || package || ' ' || description || ' C' || lcsc) LIKE ?"] * len(words))
    r = db.execute(f'SELECT * FROM jlc_components WHERE {w}', [f'%{x}%' for x in words]).fetchall()
    return sorted(r, key=lambda r: (not free(r), -r['stock']))[:n]


def check():
    lost, total = [], 0
    for f in sorted(glob.glob('../assembly/desk-*-parts.csv')):
        board, fee = f.split('desk-')[1][: -len('-parts.csv')], []
        standard = bool(B[board].inner)
        for p in csv.DictReader(open(f)):
            r = db.execute('SELECT * FROM jlc_components WHERE lcsc = ?', (int(p['JLCPCB Part #'][1:]),)).fetchone()
            if not r:
                fee.append(p['Comment'])
                lost.append(f'{board} {p["Comment"]} https://jlcpcb.com/parts/componentSearch?searchTxt={p["JLCPCB Part #"]}')
            elif standard:
                if r['assembly_process'] != 'THT' or p['JLCPCB Part #'] in MACHINE:
                    fee.append(p['Comment'])
            elif not free(r) and (r['assembly_process'] == 'SMT' or p['JLCPCB Part #'] in MACHINE):  # legs through the board are soldered by hand, without a feeder
                fee.append(p['Comment'])
                v = re.search(r'(?<![\d.])[\d.]+(?:uF|nF|pF|k?Ω|MΩ)', r['description'])
                same = [a for a in find([r['package'], v[0]], 5) if free(a)] if v and r['package'] in ('0402', '0603', '0805', '1206', '1210') else []
                if same:
                    print(f'  {board}: {p["Comment"]} costs the fee, without it: ' + ', '.join(f'C{a["lcsc"]} {a["mfr"]}' for a in same[:3]))
        cost = len(fee) * (LOAD if standard else FEE)
        total += cost
        print(f'{board:<7} {len(fee):>2} kinds with fee, {cost:6.2f} USD: {"every kind placed by machine" if standard else ", ".join(fee)}')
    print(f'fees of all boards {total:.2f} USD')
    print('\n  '.join(['not in the copy, counted with the fee, look at the page:', *lost]) if lost else 'all parts are in the copy')


if __name__ == '__main__':
    print('\n'.join(map(text, find(sys.argv[1:]))) or 'nothing found') if sys.argv[1:] else check()
