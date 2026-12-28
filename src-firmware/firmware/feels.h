// The feels S1 to S10 of hardware/platform/LEVERS.md as points: angle in 0.01 degrees, positive away from the driver, and force
// at the grip in 0.01 N, positive towards larger angles, straight lines in between. The points come from commit 84e7d59
// (prototypes/haptic-lever/feels.py), where they were taken from the printed detents.
#pragma once
#include <cstdint>

struct FeelPoint {
  int16_t deg, newton;
};
constexpr int FEEL_POINTS = 40;  // the most a table may have

constexpr FeelPoint FEEL_S1[] = {{-4040, 97}, {-3900, -225}, {-3850, -295}, {-3820, -318}, {-3570, -137}, {-3480, -137}, {-3450, -88}, {-3440, -48}, {-3420, -8}, {-3380, 8}, {-3330, 128}, {-3230, 137}, {-3020, 291}, {-3000, 274}, {-2890, 28}, {-2860, 0}, {-550, 0}, {-520, 48}, {-510, 88}, {-490, 128}, {-480, 137}, {-350, 137}, {-150, 245}, {-80, 181}, {80, -181}, {150, -245}, {350, -137}, {480, -137}, {490, -128}, {510, -88}, {520, -48}, {550, 0}, {3800, 0}, {4040, -552}};
constexpr FeelPoint FEEL_S2[] = {{-4040, 68}, {-3890, -277}, {-3810, -385}, {-3640, -430}, {-3390, -120}, {-3350, -120}, {-3250, 120}, {-3210, 120}, {-3120, 228}, {-1390, 120}, {-130, 120}, {-120, 113}, {-80, 26}, {-60, 0}, {70, -7}, {110, -94}, {130, -120}, {1390, -120}, {3120, -228}, {3210, -120}, {3250, -120}, {3350, 120}, {3390, 120}, {3640, 430}, {3810, 385}, {3890, 277}, {4040, -68}};
constexpr FeelPoint FEEL_S3[] = {{-4040, 112}, {-3870, -209}, {-3130, 212}, {-2870, -212}, {-2130, 212}, {-1870, -212}, {-1130, 212}, {-870, -212}, {-130, 212}, {130, -212}, {870, 212}, {1130, -212}, {1870, 212}, {2130, -212}, {2870, 212}, {3130, -212}, {3870, 209}, {4040, -112}};
constexpr FeelPoint FEEL_S4[] = {{-4040, 104}, {-3910, -194}, {-3840, -264}, {-3520, -122}, {-3380, -120}, {-3330, 0}, {3800, 0}, {4040, -552}};
constexpr FeelPoint FEEL_S5[] = {{-4040, 552}, {-3900, 238}, {-3820, 329}, {-3800, 338}, {-2940, 188}, {-2920, 165}, {-2800, -109}, {-2780, -135}, {-1700, -238}, {-1620, -244}, {-1510, -124}, {-1450, -120}, {-1350, 120}, {-1290, 124}, {-1080, 346}, {-560, 239}, {-540, 233}, {-510, 195}, {-330, -219}, {-300, -259}, {150, -376}, {390, -124}, {450, -120}, {550, 120}, {610, 124}, {740, 261}, {1820, 143}, {1850, 115}, {1950, -115}, {1980, -143}, {3060, -261}, {3190, -124}, {3250, -120}, {3350, 120}, {3410, 124}, {3610, 338}, {3720, 433}, {3760, 417}, {3800, 359}, {4040, -193}};
constexpr FeelPoint FEEL_S6[] = {{-4040, 552}, {-3800, 0}, {-550, 0}, {-480, 145}, {-350, 145}, {-160, 255}, {-80, 181}, {80, -181}, {160, -255}, {350, -145}, {480, -145}, {550, 0}, {3800, 0}, {4040, -552}};
constexpr FeelPoint FEEL_S7[] = {{-4040, 108}, {-3910, -187}, {-3850, -239}, {-3650, -133}, {-3520, -133}, {-3510, -126}, {-3490, -86}, {-3480, -46}, {-3450, 0}, {-2630, 0}, {-2600, 46}, {-2590, 86}, {-2570, 126}, {-2420, 138}, {-2390, 111}, {-2290, -111}, {-2260, -138}, {-2110, -126}, {-2090, -86}, {-2080, -46}, {-2050, 0}, {3800, 0}, {4040, -552}};
constexpr FeelPoint FEEL_S8[] = {{-4040, 184}, {-4020, 138}, {-3940, 179}, {-3880, 128}, {-3710, -248}, {-3640, -308}, {-3380, -132}, {-3270, -126}, {-3130, 126}, {-3020, 132}, {-2840, 253}, {-2700, 0}, {-1630, 0}, {-1570, 126}, {-1310, 188}, {-1260, 136}, {-1130, -152}, {-1080, -190}, {-830, -126}, {-770, 0}, {-330, 0}, {-270, 126}, {-20, 190}, {40, 136}, {170, -152}, {220, -190}, {470, -126}, {530, 0}, {970, 0}, {1030, 126}, {1290, 192}, {1510, -178}, {1730, -131}, {1900, 131}, {2520, 304}, {2610, 231}, {2790, -135}, {3880, -196}, {4040, -552}};
constexpr FeelPoint FEEL_S9[] = {{-4040, 163}, {-3890, -182}, {-3860, -223}, {-3130, -302}, {-2990, -122}, {-2950, -120}, {-2850, 120}, {-2810, 122}, {-2710, 245}, {-1100, 133}, {-1060, 151}, {-720, 120}, {-70, 120}, {-40, 92}, {40, -92}, {70, -120}, {720, -120}, {1060, -151}, {1100, -133}, {2710, -245}, {2810, -122}, {2850, -120}, {2950, 120}, {2990, 122}, {3130, 302}, {3860, 223}, {3890, 182}, {4040, -163}};
constexpr FeelPoint FEEL_S10[] = {{-4040, 390}, {-3950, 369}, {-3910, 321}, {-3650, -277}, {-3620, -315}, {-3190, -394}, {-2990, -129}, {-2950, -120}, {-2850, 120}, {-2810, 129}, {-2600, 416}, {-2270, 349}, {-2200, 228}, {-990, 120}, {-590, 120}, {-570, 103}, {-470, -117}, {220, -186}, {280, -159}, {1440, -260}, {1550, -128}, {1600, -120}, {1700, 120}, {1750, 128}, {1930, 337}, {2280, 281}, {2310, 238}, {2510, -222}, {2550, -267}, {2950, -314}, {3100, -128}, {3150, -120}, {3250, 120}, {3300, 128}, {3400, 250}, {3870, 213}, {3920, 156}, {4040, -120}};

struct Feel {
  const char *polish, *english;
  const FeelPoint* points;
  int count;
  uint8_t emergency = 0;      // travel past full service, 0.1 %, that this lever has for the emergency brake
  bool releasedAway = false;  // the stored low end of this lever is the one away from the driver: a brake that is pulled
};
/// In the order of the numbers: feel 1 is S1. 0 in the settings is a lever without force.
constexpr Feel FEELS[] = {
    {"S1 Impuls, jazda", "S1 Impuls, drive", FEEL_S1, sizeof(FEEL_S1) / sizeof(FeelPoint), 145},
    {"S2 hamulec lokalny", "S2 local brake", FEEL_S2, sizeof(FEEL_S2) / sizeof(FeelPoint), 0, true},
    {"S3 zawór EU07", "S3 EU07 brake valve", FEEL_S3, sizeof(FEEL_S3) / sizeof(FeelPoint), 0, true},
    {"S4 Dragon, tempomat", "S4 Dragon, cruise", FEEL_S4, sizeof(FEEL_S4) / sizeof(FeelPoint)},
    {"S5 Traxx, jazda", "S5 Traxx, drive", FEEL_S5, sizeof(FEEL_S5) / sizeof(FeelPoint)},
    {"S6 Dragon 2, jazda", "S6 Dragon 2, drive", FEEL_S6, sizeof(FEEL_S6) / sizeof(FeelPoint)},
    {"S7 Pendolino, jazda", "S7 Pendolino, drive", FEEL_S7, sizeof(FEEL_S7) / sizeof(FeelPoint)},
    {"S8 Elf, jazda", "S8 Elf, drive", FEEL_S8, sizeof(FEEL_S8) / sizeof(FeelPoint), 145},
    {"S9 Traxx, tempomat", "S9 Traxx, cruise", FEEL_S9, sizeof(FEEL_S9) / sizeof(FeelPoint)},
    {"S10 Impuls 2, hamulec", "S10 Impuls 2, brake", FEEL_S10, sizeof(FEEL_S10) / sizeof(FeelPoint), 0, true},
};
constexpr int FEEL_COUNT = sizeof(FEELS) / sizeof(Feel);
constexpr uint8_t FEEL_DRIVE = 1, FEEL_BRAKE = 10;  // the levers of the Impuls, as in hardware/platform/DESIGN.md
