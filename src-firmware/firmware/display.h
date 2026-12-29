// Diagnostics and settings on the 3.5 inch screen of the platform layout. Core 0.
#pragma once

namespace Display {
void begin();
void loop();
/// Take the data of DragonBridge. Part of loop(), and all that a desk without a screen needs.
void listen();
/// Show a picture that makes faults of the cable visible, for a minute or until a knob is used.
void testPicture();
/// Whether a game runs, as far as DragonBridge says.
bool gameRuns();
/// Whitelist only vehicle commands. The status screen can show private settings.
struct VehicleRows {
  struct Row { const char* label; const char* value; };
  Row rows[7] = {};
  int count = 0, selected = -1;
  bool choosing = false, confirming = false;
};
VehicleRows vehicleRows();
}
