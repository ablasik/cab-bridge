// The feels S1 to S10 of hardware/platform/LEVERS.md as points: angle in 0.01 degrees, positive away from the driver, and force
// at the grip in 0.01 N, positive towards larger angles, straight lines in between. The points come from commit 84e7d59
// (prototypes/haptic-lever/feels.py), where they were taken from the printed detents, with the angles stretched by 1.1 from 40 to
// 44 degrees of travel to each side.
#pragma once
#include <cstdint>

struct FeelPoint {
  int16_t deg, newton;
};
constexpr int FEEL_POINTS = 40;  // the most a table may have

constexpr FeelPoint FEEL_S1[] = {{-4444, 97}, {-4290, -225}, {-4235, -295}, {-4202, -318}, {-3927, -137}, {-3828, -137}, {-3795, -88}, {-3784, -48}, {-3762, -8}, {-3718, 8}, {-3663, 128}, {-3553, 137}, {-3322, 291}, {-3300, 274}, {-3179, 28}, {-3146, 0}, {-605, 0}, {-572, 48}, {-561, 88}, {-539, 128}, {-528, 137}, {-385, 137}, {-165, 245}, {-88, 181}, {88, -181}, {165, -245}, {385, -137}, {528, -137}, {539, -128}, {561, -88}, {572, -48}, {605, 0}, {4180, 0}, {4444, -552}};
constexpr FeelPoint FEEL_S2[] = {{-4444, 68}, {-4279, -277}, {-4191, -385}, {-4004, -430}, {-3729, -120}, {-3685, -120}, {-3575, 120}, {-3531, 120}, {-3432, 228}, {-1529, 120}, {-143, 120}, {-132, 113}, {-88, 26}, {-66, 0}, {77, -7}, {121, -94}, {143, -120}, {1529, -120}, {3432, -228}, {3531, -120}, {3575, -120}, {3685, 120}, {3729, 120}, {4004, 430}, {4191, 385}, {4279, 277}, {4444, -68}};
constexpr FeelPoint FEEL_S3[] = {{-4444, 112}, {-4257, -209}, {-3443, 212}, {-3157, -212}, {-2343, 212}, {-2057, -212}, {-1243, 212}, {-957, -212}, {-143, 212}, {143, -212}, {957, 212}, {1243, -212}, {2057, 212}, {2343, -212}, {3157, 212}, {3443, -212}, {4257, 209}, {4444, -112}};
constexpr FeelPoint FEEL_S4[] = {{-4444, 104}, {-4301, -194}, {-4224, -264}, {-3872, -122}, {-3718, -120}, {-3663, 0}, {4180, 0}, {4444, -552}};
constexpr FeelPoint FEEL_S5[] = {{-4444, 552}, {-4290, 238}, {-4202, 329}, {-4180, 338}, {-3234, 188}, {-3212, 165}, {-3080, -109}, {-3058, -135}, {-1870, -238}, {-1782, -244}, {-1661, -124}, {-1595, -120}, {-1485, 120}, {-1419, 124}, {-1188, 346}, {-616, 239}, {-594, 233}, {-561, 195}, {-363, -219}, {-330, -259}, {165, -376}, {429, -124}, {495, -120}, {605, 120}, {671, 124}, {814, 261}, {2002, 143}, {2035, 115}, {2145, -115}, {2178, -143}, {3366, -261}, {3509, -124}, {3575, -120}, {3685, 120}, {3751, 124}, {3971, 338}, {4092, 433}, {4136, 417}, {4180, 359}, {4444, -193}};
constexpr FeelPoint FEEL_S6[] = {{-4444, 552}, {-4180, 0}, {-605, 0}, {-528, 145}, {-385, 145}, {-176, 255}, {-88, 181}, {88, -181}, {176, -255}, {385, -145}, {528, -145}, {605, 0}, {4180, 0}, {4444, -552}};
constexpr FeelPoint FEEL_S7[] = {{-4444, 108}, {-4301, -187}, {-4235, -239}, {-4015, -133}, {-3872, -133}, {-3861, -126}, {-3839, -86}, {-3828, -46}, {-3795, 0}, {-2893, 0}, {-2860, 46}, {-2849, 86}, {-2827, 126}, {-2662, 138}, {-2629, 111}, {-2519, -111}, {-2486, -138}, {-2321, -126}, {-2299, -86}, {-2288, -46}, {-2255, 0}, {4180, 0}, {4444, -552}};
constexpr FeelPoint FEEL_S8[] = {{-4444, 184}, {-4422, 138}, {-4334, 179}, {-4268, 128}, {-4081, -248}, {-4004, -308}, {-3718, -132}, {-3597, -126}, {-3443, 126}, {-3322, 132}, {-3124, 253}, {-2970, 0}, {-1793, 0}, {-1727, 126}, {-1441, 188}, {-1386, 136}, {-1243, -152}, {-1188, -190}, {-913, -126}, {-847, 0}, {-363, 0}, {-297, 126}, {-22, 190}, {44, 136}, {187, -152}, {242, -190}, {517, -126}, {583, 0}, {1067, 0}, {1133, 126}, {1419, 192}, {1661, -178}, {1903, -131}, {2090, 131}, {2772, 304}, {2871, 231}, {3069, -135}, {4268, -196}, {4444, -552}};
constexpr FeelPoint FEEL_S9[] = {{-4444, 163}, {-4279, -182}, {-4246, -223}, {-3443, -302}, {-3289, -122}, {-3245, -120}, {-3135, 120}, {-3091, 122}, {-2981, 245}, {-1210, 133}, {-1166, 151}, {-792, 120}, {-77, 120}, {-44, 92}, {44, -92}, {77, -120}, {792, -120}, {1166, -151}, {1210, -133}, {2981, -245}, {3091, -122}, {3135, -120}, {3245, 120}, {3289, 122}, {3443, 302}, {4246, 223}, {4279, 182}, {4444, -163}};
constexpr FeelPoint FEEL_S10[] = {{-4444, 390}, {-4345, 369}, {-4301, 321}, {-4015, -277}, {-3982, -315}, {-3509, -394}, {-3289, -129}, {-3245, -120}, {-3135, 120}, {-3091, 129}, {-2860, 416}, {-2497, 349}, {-2420, 228}, {-1089, 120}, {-649, 120}, {-627, 103}, {-517, -117}, {242, -186}, {308, -159}, {1584, -260}, {1705, -128}, {1760, -120}, {1870, 120}, {1925, 128}, {2123, 337}, {2508, 281}, {2541, 238}, {2761, -222}, {2805, -267}, {3245, -314}, {3410, -128}, {3465, -120}, {3575, 120}, {3630, 128}, {3740, 250}, {4257, 213}, {4312, 156}, {4444, -120}};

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
