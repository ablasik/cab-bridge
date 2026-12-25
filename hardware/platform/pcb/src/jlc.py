# Files for the assembly by JLCPCB: ../assembly/desk-NAME-parts.csv (parts list) and desk-NAME-placement.csv (places, same origin as the Gerber files). Everything but the switches (SW...). save.sh runs it
import csv, json, math, os
from boards import B

# order number or footprint and value: number at jlcpcb.com/parts, name there. The name may be the same part on another reel or under the former name of its maker (AS5600: ams), where JLCPCB has that one in stock
PART = {
    'Microchip MCP23017-E/SO': ('C47023', 'MCP23017-E/SO'),
    'Microchip MCP23017-E/SO, address 0x27': ('C47023', 'MCP23017-E/SO'),
    'Toshiba TBD62083AFWG': ('C165895', 'TBD62083AFWG,EL'),
    'Infineon AS5600-ASOT-SOIC8, magnet 6 x 2.5 diametric': ('C79815', 'AS5600-ASOM'),
    'Microchip 24AA025E48-I/SN': ('C2060925', '24AA025E48T-I/SN'),
    'Nexperia NX3020NAK': ('C551603', 'NX3020NAK,215'),
    'Vishay SS24-E3/52T': ('C163209', 'SS24-E3/52T'),
    'Amphenol T821110A1S100CEU': ('C7500615', 'T821110A1S100CEU'),
    'JST B10B-PH-K-S': ('C158038', 'B10B-PH-K-S(LF)(SN)'),
    'JST B8B-PH-K-S': ('C157974', 'B8B-PH-K-S(LF)(SN)'),
    'JST B7B-PH-K-S': ('C157981', 'B7B-PH-K-S(LF)(SN)'),
    'JST B4B-PH-K-S': ('C131334', 'B4B-PH-K-S(LF)(SN)'),
    'JST S8B-PH-K-S': ('C157915', 'S8B-PH-K-S(LF)(SN)'),
    'JST S7B-PH-K-S': ('C157917', 'S7B-PH-K-S(LF)(SN)'),
    'JST S4B-PH-K-S': ('C157926', 'S4B-PH-K-S(LF)(SN)'),
    '2 x socket 1x20 2.54': ('C7509519', 'DS1023-1x20SF11'),
    'STMicroelectronics STUSB4500QTR': ('C2678061', 'STUSB4500QTR'),
    'GCT USB4105-GF-A': ('C3020560', 'USB4105-GF-A'),
    'Bel Fuse 0ZCF0300BF2C': ('C6063387', '0ZCF0300BF2C'),
    'Littelfuse SMBJ20A': ('C151257', 'SMBJ20A'),
    'Littelfuse SMBJ24A': ('C224017', 'SMBJ24A'),
    'STMicroelectronics ESDA25L': ('C95343', 'ESDA25L'),
    'STMicroelectronics USBLC6-2SC6Y': ('C2969755', 'USBLC6-2SC6Y'),
    'Vishay SI4435DDY-T1-GE3': ('C10491', 'SI4435DDY-T1-GE3'),
    'Vishay SI2309CDS-T1-GE3': ('C10493', 'SI2309CDS-T1-GE3'),
    'Nexperia BSS138P': ('C75547', 'BSS138P,215'),
    'Vishay SS14-E3/61T': ('C47460', 'SS14-E3/61T'),
    'Texas Instruments LMR33630ADDAR': ('C841384', 'LMR33630ADDAR'),
    'Texas Instruments TPS1H200AQDGNRQ1': ('C2653785', 'TPS1H200AQDGNRQ1'),
    'Texas Instruments TCA9534APWR': ('C206010', 'TCA9534APWR'),
    'onsemi LM317D2TR4G': ('C12848', 'LM317D2TR4G'),
    'UNI-ROYAL 25121WF560KT4E': ('C620886', '25121WF560KT4E'),
    'Molex 43650-0200': ('C192562', '436500200'),
    'Bourns SRP1265A-100M': ('C840531', 'SRP1265A-100M'),
    'Bourns SRP1265A-150M': ('C189912', 'SRP1265A-150M'),
    'Murata GRM32ER71H106KA12L': ('C77102', 'GRM32ER71H106KA12L'),
    'Murata GRM32ER71E226KE15L': ('C21397', 'GRM32ER71E226KE15L'),
    'Molex 43650-0215': ('C293740', '436500215'),
    'Molex 43650-0415': ('C293547', '436500415'),
    'JST BM06B-GHS-TBT': ('C189892', 'BM06B-GHS-TBT(LF)(SN)'),
    'JST SM06B-GHS-TB': ('C133065', 'SM06B-GHS-TB(LF)(SN)'),
    'Samtec SSW-108-01-G-S': ('C6501387', 'SSW-108-01-G-S'),
    'Raspberry Pi RP2350A': ('C42411118', 'RP2350A'),
    'Winbond W25Q128JVSIQ': ('C97521', 'W25Q128JVSIQ'),
    'Abracon ABM8-272-T3': ('C20625731', 'ABM8-272-T3'),
    'Abracon AOTA-B201610S3R3-101-T': ('C42411119', 'AOTA-B201610S3R3-101-T'),
    'MPS MA600AGQE-0000-Z': ('C49240579', 'MA600AGQE-0000-Z'),
    'Nexperia 74HC123D': ('C5597', '74HC123D,653'),
    'Texas Instruments TLV803SDBZR': ('C132016', 'TLV803SDBZR'),
    'Texas Instruments TLV75533PDBVR': ('C404027', 'TLV75533PDBVR'),
    'Nexperia PMEG3010EH': ('C426864', 'PMEG3010EH,115'),
    'Omron B3U-1000P': ('C231329', 'B3U-1000P'),
    'Bel Fuse 0ZCJ0035AF2E': ('C6378052', '0ZCJ0035AF2E'),
    'Lite-On LTST-C191KGKT': ('C125098', 'LTST-C191KGKT'),
    'Yageo RL1206FR-070R33L': ('C22393', 'RL1206FR-070R33L'),
    'Nexperia PMEG4010EH': ('C282566', 'PMEG4010EH,115'),
    'onsemi 1SMA5918BT3G': ('C59797', '1SMA5918BT3G'),
    'UNI-ROYAL 0402WGF270JTCE': ('C25100', '0402WGF270JTCE'),
    'UNI-ROYAL 0402WGF330JTCE': ('C25105', '0402WGF330JTCE'),
    'UNI-ROYAL 0402WGF2000TCE': ('C25087', '0402WGF2000TCE'),
    'UNI-ROYAL 0402WGF1001TCE': ('C11702', '0402WGF1001TCE'),
    'UNI-ROYAL 0402WGF2201TCE': ('C25879', '0402WGF2201TCE'),
    'UNI-ROYAL 0402WGF5101TCE': ('C25905', '0402WGF5101TCE'),
    'UNI-ROYAL 0402WGF1002TCE': ('C25744', '0402WGF1002TCE'),
    'UNI-ROYAL 0402WGF4702TCE': ('C25792', '0402WGF4702TCE'),
    'UNI-ROYAL 0402WGF8202TCE': ('C4142', '0402WGF8202TCE'),
    'UNI-ROYAL 0402WGF1003TCE': ('C25741', '0402WGF1003TCE'),
    'Samsung CL05C100JB5NNNC': ('C32949', 'CL05C100JB5NNNC'),
    'Samsung CL05C150JB5NNNC': ('C86285', 'CL05C150JB5NNNC'),
    'Murata GRM155R71H102KA01D': ('C77018', 'GRM155R71H102KA01D'),
    'Murata GRM155R71H103KA88D': ('C77019', 'GRM155R71H103KA88D'),
    'Samsung CL05B473KO5NNNC': ('C307434', 'CL05B473KO5NNNC'),
    'Samsung CL05B104KB54PNC': ('C307331', 'CL05B104KB54PNC'),
    'Samsung CL05A105KA5NQNC': ('C52923', 'CL05A105KA5NQNC'),
    'Samsung CL05A475MQ5NRNC': ('C307423', 'CL05A475MQ5NRNC'),
    'R_0805 150': ('C17471', '0805W8F1500T5E'),
    'R_0805 330': ('C17630', '0805W8F3300T5E'),
    'R_0805 1k5': ('C4310', '0805W8F1501T5E'),
    'R_0805 3k3': ('C26010', '0805W8F3301T5E'),
    'R_0805 4k7': ('C17673', '0805W8F4701T5E'),
    'R_0805 10k': ('C17414', '0805W8F1002T5E'),
    'R_0805 100k': ('C149504', '0805W8F1003T5E'),
    'R_0805 470': ('C17710', '0805W8F4700T5E'),
    'R_0805 1k': ('C17513', '0805W8F1001T5E'),
    'R_0805 5k1 1%': ('C27834', '0805W8F5101T5E'),
    'R_0805 9k09 1%': ('C17854', '0805W8F9091T5E'),
    'R_0805 10k 1%': ('C17414', '0805W8F1002T5E'),
    'R_0805 22k': ('C17560', '0805W8F2202T5E'),
    'R_0805 24k9 1%': ('C17571', '0805W8F2492T5E'),
    'R_0805 47k 1%': ('C17713', '0805W8F4702T5E'),
    'R_0805 43k 1%': ('C17695', '0805W8F4302T5E'),
    'R_0805 68k 1%': ('C17801', '0805W8F6802T5E'),
    'R_0805 100k 1%': ('C149504', '0805W8F1003T5E'),
    'R_0805 130k 1%': ('C17450', '0805W8F1303T5E'),
    'C_0805 10n': ('C1710', 'CL21B103KBANNNC'),
    'C_0805 220n': ('C5378', 'CL21B224KBFNNNE'),
    'C_0805 1u 50V': ('C28323', 'CL21B105KBFNNNE'),
    'C_0805 2u2 25V': ('C19110', 'CL21B225KAFNNNE'),
    'C_0805 100n': ('C49678', 'CC0805KRX7R9BB104'),
    'C_0805 10u': ('C15850', 'CL21A106KAYNNNE'),
    'C_0805 10u 25V': ('C15850', 'CL21A106KAYNNNE'),
}
# Pins of the footprint that JLCPCB places at 0 degrees, as directions from its middle, y up, seen from the side of the part. Read from the footprint viewer of the part pages
# (jlcpcb.com/user-center/lcsvg/svg.html?code=NUMBER&detail=1), so the key is the order number: JLCPCB turns two parts of one package differently, S8B one way and S7B and S4B the other
SO = lambda a, b, c: {a: (-1, -1), b: (1, -1), c: (1, 1)}  # pin 1 lower left, last pin of the row lower right
ROW = lambda n, side: {'1': (side, 0), n: (-side, 0)}
SOT = {'1': (1, -1), '2': (1, 1), '3': (-1, 0)}
DIODE = {'K': (-1, 0), 'A': (1, 0)}  # by name: our own footprints count from either end
EVEN = 'R_', 'C_', 'PTC_', 'SRP1265A', 'B3U'  # two equal ends, pin 1 at the left
ZERO = {
    'C47023': SO('1', '14', '15'),
    'C165895': SO('1', '9', '10'),
    'C2060925': SO('1', '4', '5'),
    'C79815': SO('1', '4', '5'),
    'C2678061': {'1': (-1.25, -2), '7': (2, -1.25), '13': (1.25, 2)},
    'C551603': SOT,
    'C163209': DIODE,
    'C158038': ROW('10', 1),
    'C157974': ROW('8', 1),
    'C157981': ROW('7', 1),
    'C131334': ROW('4', 1),
    'C157915': ROW('8', 1),
    'C157917': ROW('7', -1),
    'C157926': ROW('4', -1),
    'C7509519': ROW('20', -1),
    'C7500615': {'1': (-1, 4), '2': (1, 4), '10': (1, -4)},  # JLCPCB shows no footprint for it, taken as in the KiCad library: their engineers go by the printed dot
    'C841384': {'1': (-2.7, 1.9), '4': (-2.7, -1.9), '5': (2.7, -1.9)},
    'C10491': SO('1', '4', '5'),
    'C2653785': SO('1', '4', '5'),
    'C206010': SO('1', '8', '9'),
    'C2969755': SO('1', '3', '4'),
    'C42411118': {'1': (-3.5, 2.8), '60': (-2.8, 3.5)},
    'C49240579': {'1': (-0.75, -1.4), '16': (-1.4, -0.75)},
    'C97521': SO('1', '4', '5'),
    'C42411119': {'1': (1, 0), '2': (-1, 0)},  # its dot stands at their pad 2 and at our pad 1, the 1.1 V
    'C5597': SO('1', '8', '9'),
    'C6501387': ROW('8', -1),
    'C293740': ROW('2', 1),
    'C293547': ROW('4', 1),
    'C189892': {'1': (3.1, 1.7), '6': (-3.1, 1.7)},
    'C133065': {'1': (-3.1, 1.7), '6': (3.1, 1.7)},
    'C132016': SOT,
    'C404027': {'1': (1.3, -0.95), '3': (1.3, 0.95), '5': (-1.3, -0.95)},
    'C20625731': {'1': (-1.1, -0.85), '2': (1.1, -0.85)},
    'C10493': SOT,
    'C75547': SOT,
    'C95343': SOT,
    'C151257': DIODE,
    'C224017': DIODE,
    'C47460': DIODE,
    'C426864': DIODE,
    'C282566': DIODE,
    'C59797': DIODE,
    'C125098': DIODE,
    'C12848': {'1': (-2.54, -4.76), '3': (2.54, -4.76), '4': (0, 4.76)},
    'C192562': ROW('2', 1),
    'C3020560': {'A1': (-3.35, 2.37), 'B1': (3.05, 2.37), 'S3': (-4.32, -2.37), 'S4': (4.32, -2.37)},
}


def turn(q, pads, c):
    """Degrees counter-clockwise from the footprint of JLCPCB to ours, seen from the side of the part."""
    m = -1 if q['side'] == 'B' else 1
    x, y = middle(pads)
    P = {str(i + 1): (m * (p[3] - x), p[4] - y) for i, p in enumerate(pads)} if q['fp'] == 'PICO_SOCKET' else {p[0]: (m * (p[3] - x), p[4] - y) for p in pads}  # each socket of the Pico counts its own 20 pins
    P |= {p[1]: P[p[0]] for p in pads if p[1] in ('K', 'A') and len(pads) == 2}
    assert c in ZERO or q['fp'].startswith(EVEN), f'{q["ref"]}: {c} has no entry in ZERO, look its footprint up'
    assert len(pads) > 2 or 'K' not in P or 'K' in ZERO[c], f'{q["ref"]}: the entry of a diode names K and A'
    Z, fit = ZERO.get(c) or ROW('2', -1), []
    ref = {k: math.degrees(math.atan2(P[k][1], P[k][0]) - math.atan2(v[1], v[0])) for k, v in Z.items()}
    for a in (0, 90, 180, 270):
        if all(abs((r - a + 180) % 360 - 180) < 45 for r in ref.values()):
            fit.append(a)
    assert len(fit) == 1, f'{q["ref"]}: pins do not meet the pads at one angle: {ref}'
    return fit[0]


def middle(pads):
    return tuple((min(p[i] for p in pads) + max(p[i] for p in pads)) / 2 for i in (3, 4))


os.makedirs('../assembly', exist_ok=True)
total = {}
for n, b in B.items():
    fit = [q for q in b.parts if not q['ref'].startswith('SW')]
    # paste of a machine-soldered pad would run into an open hole: none closer than 0.2 mm to its pads
    H = [(p[3], p[4], *(p[5][3][:2] if len(p[5]) > 3 else p[5][1:2] * 2)) for q in b.parts for p in q['pads'] if p[5][0] == 't']  # slots: width, length
    H += [(*a[1:], b.drill, b.drill) for sg in json.load(open(f'route_{n}.json'))['routes'].values() for a in sg if a[0] == 'v']
    bom, cpl = {}, []
    for q in fit:
        for p in q['pads']:
            for x, y, w, h in H:
                d = min(w, h)
                gap = math.hypot(max(abs(x - p[3]) - (p[5][1] + w - d) / 2, 0), max(abs(y - p[4]) - (p[5][2] + h - d) / 2, 0)) - d / 2
                assert p[5][0] == 't' or gap > 0.2, f'{n}: hole at {x:.2f}, {y:.2f} in or beside {q["ref"]}.{p[0]}'
        c, name = PART[q['mpn'] or f'{q["fp"]} {q["val"]}']
        two = q['fp'] == 'PICO_SOCKET'  # two sockets of 20 pins
        for ref, pads in ((q['ref'] + 'A', q['pads'][:20]), (q['ref'] + 'B', q['pads'][20:])) if two else ((q['ref'], q['pads']),):
            r = turn(q, pads, c)
            x, y = middle(pads)
            bom.setdefault((name, q['fp'], c), []).append(ref)
            cpl.append((ref, f'{100 + x - b.box[0]:.2f}mm', f'{y - b.box[3] - 100:.2f}mm', {'F': 'Top', 'B': 'Bottom'}[q['side']], r))

    def put(k, rows):
        csv.writer(open(f'../assembly/desk-{n}-{k}.csv', 'w', newline=''), lineterminator='\n').writerows(rows)

    put('parts', [('Comment', 'Designator', 'Footprint', 'JLCPCB Part #')] + [(m, ','.join(r), f, c) for (m, f, c), r in bom.items()])
    put('placement', [('Designator', 'Mid X', 'Mid Y', 'Layer', 'Rotation'), *cpl])
    print(n, len(cpl), 'parts of', len(bom), 'kinds; by hand:', ' '.join(q['ref'] for q in b.parts if q not in fit))
