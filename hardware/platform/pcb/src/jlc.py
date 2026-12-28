# Files for the assembly by JLCPCB: ../assembly/desk-NAME-parts.csv (parts list) and desk-NAME-placement.csv (places, same origin as the Gerber files). Everything but the switches (SW...). save.sh runs it
import csv, json, math, os
from boards import B

# order number or footprint and value: number at jlcpcb.com/parts, name there.
PART = {
    'Microchip MCP23017-E/SO': ('C47023', 'MCP23017-E/SO'),
    'Microchip MCP23017-E/SO, address 0x27': ('C47023', 'MCP23017-E/SO'),
    'Toshiba TBD62083AFWG': ('C165895', 'TBD62083AFWG,EL'),
    'ams AS5600-ASOM, magnet 6 x 2.5 diametric': ('C79815', 'AS5600-ASOM'),
    'Nexperia NX3020NAK': ('C551603', 'NX3020NAK,215'),
    'hongjiacheng SS34B': ('C7420366', 'SS34B'),
    'Amphenol T821110A1S100CEU': ('C7500615', 'T821110A1S100CEU'),
    'JST B10B-PH-K-S': ('C158038', 'B10B-PH-K-S(LF)(SN)'),
    'JST B8B-PH-K-S': ('C157974', 'B8B-PH-K-S(LF)(SN)'),
    'JST B7B-PH-K-S': ('C157981', 'B7B-PH-K-S(LF)(SN)'),
    'JST B4B-PH-K-S': ('C131334', 'B4B-PH-K-S(LF)(SN)'),
    'JST S8B-PH-K-S': ('C157915', 'S8B-PH-K-S(LF)(SN)'),
    'JST S9B-PH-K-S': ('C157912', 'S9B-PH-K-S(LF)(SN)'),
    'JST S7B-PH-K-S': ('C157917', 'S7B-PH-K-S(LF)(SN)'),
    'JST S4B-PH-K-S': ('C157926', 'S4B-PH-K-S(LF)(SN)'),
    '2 x socket 1x20 2.54': ('C7509519', 'DS1023-1x20SF11'),
    'STMicroelectronics STUSB4500QTR': ('C2678061', 'STUSB4500QTR'),
    'GCT USB4105-GF-A-060': ('C3025063', 'USB4105-GF-A-060'),
    'Hirose DM3AT-SF-PEJM5': ('C114218', 'DM3AT-SF-PEJM5'),
    'UNI-ROYAL 4D03WGJ0103T5E': ('C29718', '4D03WGJ0103T5E'),
    'Bel Fuse 0ZCF0300BF2C': ('C6063387', '0ZCF0300BF2C'),
    'Littelfuse SMBJ20A': ('C151257', 'SMBJ20A'),
    'STMicroelectronics ESDA25L': ('C95343', 'ESDA25L'),
    'ProTek SRV05-4-P-T7': ('C85364', 'SRV05-4-P-T7'),
    'Vishay SI4435DDY-T1-GE3': ('C10491', 'SI4435DDY-T1-GE3'),
    'Texas Instruments TPSM33615RDNR': ('C19273364', 'TPSM33615RDNR'),
    'Texas Instruments TPS1H200AQDGNRQ1': ('C2653785', 'TPS1H200AQDGNRQ1'),
    'Texas Instruments TPS2553DBVR': ('C55266', 'TPS2553DBVR'),
    'Jiangsu Changjing 2N7002': ('C8545', '2N7002'),
    'Texas Instruments TCA9534APWR': ('C206010', 'TCA9534APWR'),
    'Murata GRM32ER71H106KA12L': ('C77102', 'GRM32ER71H106KA12L'),
    'Murata GRM32ER71E226KE15L': ('C21397', 'GRM32ER71E226KE15L'),
    'Amphenol T821116A1S100CEU': ('C7500633', 'T821116A1S100CEU'),
    'JST B9B-PH-K-S': ('C157968', 'B9B-PH-K-S(LF)(SN)'),
    'JST B8B-XH-A': ('C157972', 'B8B-XH-A(LF)(SN)'),
    'JST B4B-XH-A': ('C144395', 'B4B-XH-A(LF)(SN)'),
    'Xinyangze YZP0662-20138-01': ('C7471742', 'YZP0662-20138-01'),
    'Texas Instruments TLC59108FIPWR': ('C2678527', 'TLC59108FIPWR'),
    'Texas Instruments SN74LVC2G17DBVR': ('C10429', 'SN74LVC2G17DBVR'),
    'Texas Instruments SN65HVD75DR': ('C57928', 'SN65HVD75DR'),
    'Texas Instruments AM26LV32EIPWR': ('C404024', 'AM26LV32EIPWR'),
    'Texas Instruments TPS26625DRCR': ('C2862873', 'TPS26625DRCR'),
    'Analog Devices TMC9660ATB+T': ('C46628628', 'TMC9660ATB+T'),
    'Alpha Omega AO4882': ('C477943', 'AO4882'),
    'YXC X322516MLB4SI': ('C13738', 'X322516MLB4SI'),
    'STMicroelectronics M24C64-RMN6TP': ('C79988', 'M24C64-RMN6TP'),
    'Infineon IRLML0060TRPBF': ('C67274', 'IRLML0060TRPBF'),
    'Vishay SI2356DS-T1-GE3': ('C74127', 'SI2356DS-T1-GE3'),
    'JSCJ B5819W SL': ('C8598', 'B5819W SL'),
    'YAGEO RC2512FK-7W33RL': ('C723367', 'RC2512FK-7W33RL'),
    'hongjiacheng SMBJ5.0A': ('C19077558', 'SMBJ5.0A'),
    'JST B2B-PH-K-S': ('C131337', 'B2B-PH-K-S(LF)(SN)'),
    'AMS AMS1117-3.3': ('C6186', 'AMS1117-3.3'),
    'Bourns SRN6045TA-330M': ('C2044311', 'SRN6045TA-330M'),
    'TA-I RLM12FTCMR050': ('C912768', 'RLM12FTCMR050'),
    'KNSCHA RVE100UF35V67RV0072': ('C2836437', 'RVE100UF35V67RV0072'),
    'Kyocera AVX TAJA226K010RNJ': ('C11366', 'TAJA226K010RNJ'),
    'Littelfuse 1812L110/33MR': ('C142747', '1812L110/33MR'),
    'Kento KT-0805G': ('C2297', 'KT-0805G'),
    'NationStar NCD0805R1': ('C84256', 'NCD0805R1'),
    'Kento KT-0805Y': ('C2296', 'KT-0805Y'),
    'R_0805 120': ('C17437', '0805W8F1200T5E'),
    'R_0603 47': ('C23182', '0603WAF470JT5E'),
    'R_0603 10k 1%': ('C25804', '0603WAF1002T5E'),
    'R_0603 13k 1%': ('C22797', '0603WAF1302T5E'),
    'R_0603 130k 1%': ('C22795', '0603WAF1303T5E'),
    'R_0603 330': ('C23138', '0603WAF3300T5E'),
    'R_0603 750 1%': ('C23241', '0603WAF7500T5E'),
    'R_0603 1k 1%': ('C21190', '0603WAF1001T5E'),
    'R_0603 1k5 1%': ('C22843', '0603WAF1501T5E'),
    'R_0603 2k2 1%': ('C4190', '0603WAF2201T5E'),
    'R_0603 3k3 1%': ('C22978', '0603WAF3301T5E'),
    'R_0603 47k 1%': ('C25819', '0603WAF4702T5E'),
    'C_0603 12p': ('C38523', 'CL10C120JB8NNNC'),
    'C_0603 10n': ('C57112', '0603B103K500NT'),
    'C_0603 220n': ('C21120', 'CL10B224KA8NNNC'),
    'C_0603 10u': ('C19702', 'CL10A106KP8NNNC'),
    'C_0603 100n': ('C14663', 'CC0603KRX7R9BB104'),
    'C_0603 1u': ('C15849', 'CL10A105KB8NNNC'),
    'C_0603 4u7': ('C19666', 'CL10A475KO8NNNC'),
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
    'R_0805 9k1 1%': ('C17855', '0805W8F9101T5E'),
    'R_0805 10k 1%': ('C17414', '0805W8F1002T5E'),
    'R_0805 22k': ('C17560', '0805W8F2202T5E'),
    'R_0805 7k5 1%': ('C17807', '0805W8F7501T5E'),
    'R_0805 47k 1%': ('C17713', '0805W8F4702T5E'),
    'R_0805 68k 1%': ('C17801', '0805W8F6802T5E'),
    'R_0805 100k 1%': ('C149504', '0805W8F1003T5E'),
    'R_0805 4k3 1%': ('C17667', '0805W8F4301T5E'),
    'R_0805 16k 1%': ('C17490', '0805W8F1602T5E'),
    'R_0805 150k': ('C17470', '0805W8F1503T5E'),
    'R_0805 30k 1%': ('C17621', '0805W8F3002T5E'),
    'R_0805 56k 1%': ('C17756', '0805W8F5602T5E'),
    'C_0805 10n': ('C1710', 'CL21B103KBANNNC'),
    'C_0805 220n': ('C5378', 'CL21B224KBFNNNE'),
    'C_0805 1u 50V': ('C28323', 'CL21B105KBFNNNE'),
    'C_0805 2u2 50V': ('C377773', 'CL21A225KBQNNNE'),
    'C_0805 100n': ('C49678', 'CC0805KRX7R9BB104'),
    'C_0805 10u': ('C15850', 'CL21A106KAYNNNE'),
    'C_0805 10u 25V': ('C15850', 'CL21A106KAYNNNE'),
}
# Pins of the footprint that JLCPCB places at 0 degrees, as directions from its middle, y up, seen from the side of the part. Read from the footprint viewer of the part pages
# (jlcpcb.com/user-center/lcsvg/svg.html?code=NUMBER&detail=1), so the key is the order number: JLCPCB turns two parts of one package differently, S8B one way and S7B, S9B and S4B the other
SO = lambda a, b, c: {a: (-1, -1), b: (1, -1), c: (1, 1)}  # pin 1 lower left, last pin of the row lower right
ROW = lambda n, side: {'1': (side, 0), n: (-side, 0)}
SOT = {'1': (1, -1), '2': (1, 1), '3': (-1, 0)}
DIODE = {'K': (-1, 0), 'A': (1, 0)}  # by name: our own footprints count from either end
EVEN = 'R_', 'C_', 'PTC_', 'SRP1265A'  # two equal ends, pin 1 at the left
ZERO = {
    'C47023': SO('1', '14', '15'),
    'C165895': SO('1', '9', '10'),
    'C79815': SO('1', '4', '5'),
    'C2678061': {'1': (-1.25, -2), '7': (2, -1.25), '13': (1.25, 2)},
    'C551603': SOT,
    'C7420366': DIODE,
    'C158038': ROW('10', 1),
    'C157974': ROW('8', 1),
    'C157981': ROW('7', 1),
    'C131334': ROW('4', 1),
    'C157915': ROW('8', 1),
    'C157912': ROW('9', -1),
    'C157917': ROW('7', -1),
    'C157926': ROW('4', -1),
    'C7509519': ROW('20', -1),
    'C7500615': {'1': (-1, 4), '2': (1, 4), '10': (1, -4)},  # JLCPCB shows no footprint for it, taken as in the KiCad library: their engineers go by the printed dot
    'C19273364': {'1': (-1.5, 1.95), '8': (1.5, 1.95), '4': (-1.2, -1.0), '5': (1.2, -1.0)},
    'C114218': {'1': (2.8, 7.7), '8': (-4.9, 7.7), '9': (-5.9, 7.7)},
    'C29718': SO('1', '4', '5'),
    'C10491': SO('1', '4', '5'),
    'C2653785': SO('1', '4', '5'),
    'C206010': SO('1', '8', '9'),
    'C85364': {'1': (1, -1), '3': (1, 1), '4': (-1, 1)},  # a quarter turn from the other SOT23-6
    'C55266': {'1': (1, -1), '3': (1, 1), '4': (-1, 1)},
    'C8545': SOT,
    'C95343': SOT,
    'C151257': DIODE,
    'C19077558': DIODE,
    'C8598': DIODE,
    'C2297': DIODE,
    'C2296': DIODE,
    'C84256': DIODE,
    'C2836437': ROW('2', -1),  # pad 1 is the plus; the viewer does not name it: look at the preview
    'C2044311': ROW('2', -1),
    'C11366': ROW('2', -1),  # pad 1 is the plus
    'C157968': ROW('9', -1),
    'C157972': ROW('8', 1),
    'C144395': ROW('4', 1),
    'C131337': ROW('2', 1),
    'C2678527': SO('1', '10', '11'),
    'C404024': SO('1', '8', '9'),
    'C57928': SO('1', '4', '5'),
    'C79988': SO('1', '4', '5'),
    'C477943': SO('1', '4', '5'),
    'C10429': SO('1', '3', '4'),
    'C13738': SO('1', '2', '3'),
    'C67274': SOT,
    'C74127': SOT,
    'C6186': {'1': (3, -2.3), '3': (3, 2.3), '4': (-3, 0)},
    'C2862873': {'1': (-1.5, 1), '5': (-1.5, -1), '6': (1.5, -1)},
    'C7471742': {'1': (0, 0)},  # one round pin, no direction
    'C7500633': {'1': (-1, 7), '2': (1, 7), '16': (1, -7)},  # no footprint at JLCPCB, as in the KiCad library, like C7500615
    'C46628628': {'1': (-4.4, 3.75), '17': (-3.75, -4.4), '33': (4.4, -3.75)},  # the same
    'C3025063': {'A1': (-3.35, 2.37), 'B1': (3.05, 2.37), 'S3': (-4.32, -2.37), 'S4': (4.32, -2.37)},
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


if __name__ == '__main__':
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
                    assert p[5][0] == 't' or gap > 0.2 or (p[1] == 'EP' and (round(x, 3), round(y, 3)) in b.heat), f'{n}: hole at {x:.2f}, {y:.2f} in or beside {q["ref"]}.{p[0]}'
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
