// A haptic board with its real program, and its motor, belt and lever as simulated in prototypes/haptic-lever.
// In a file of its own: it calculates 100000 steps a second, too much for a build that checks every access.
#pragma once
#include <memory>
#include <string>

class Motor {
 public:
  /// The board gets its 5 V. `degrees` is where the lever stands, `learned`: the full check was done before.
  Motor(double degrees, bool learned, bool newer);
  ~Motor();

  /// Goes on by `seconds`. The 20 V are there, and `asked` when the desk has just switched them on.
  void run(double seconds, bool powered, bool asked);
  double degrees() const;
  bool output() const;  // of the power board
  void hold(double degrees);
  void letGo();
  void hang();
  void trip();

  bool answers() const;
  void write(const std::string& bytes);
  std::string read(size_t length);
  /// A new firmware that is complete, once. The board does not answer until it is started again.
  std::string takeUpdate();

 private:
  struct State;
  std::unique_ptr<State> s;
};
