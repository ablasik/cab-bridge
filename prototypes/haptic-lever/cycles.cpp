// Runs bench.cpp, compiled for RV32IMAC, and counts the cycles of one control step on a Hazard3 core.
// Timings: github.com/Wren6991/Hazard3, doc/sections/instruction_timings.adoc. Always the slow case:
// every load is used at once, every taken jump is mispredicted and lands on an unaligned address.
// Assumes code and data in RAM without bus waits.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>

/// A 16 bit instruction as the 32 bit one it stands for, 0 when it is not known.
uint32_t expand(uint32_t c) {
  const uint32_t rd = c >> 7 & 31, rs2 = c >> 2 & 31, p = 8 + (c >> 2 & 7), q = 8 + (c >> 7 & 7);
  const int32_t imm = (int32_t)((c >> 12 & 1 ? ~31u : 0) | rs2);
  const auto I = [](int32_t v, uint32_t rs1, uint32_t f3, uint32_t to, uint32_t op) { return (uint32_t)v << 20 | rs1 << 15 | f3 << 12 | to << 7 | op; };
  const auto R = [](uint32_t f7, uint32_t b, uint32_t a, uint32_t f3, uint32_t to) { return f7 << 25 | b << 20 | a << 15 | f3 << 12 | to << 7 | 0x33; };
  const auto store = [](uint32_t v, uint32_t b, uint32_t a) { return v >> 5 << 25 | b << 20 | a << 15 | 2 << 12 | (v & 31) << 7 | 0x23; };
  const auto jump = [&](uint32_t to) {
    int32_t o = (c >> 12 & 1) << 11 | (c >> 11 & 1) << 4 | (c >> 9 & 3) << 8 | (c >> 8 & 1) << 10 | (c >> 7 & 1) << 6 | (c >> 6 & 1) << 7 | (c >> 3 & 7) << 1 | (c >> 2 & 1) << 5;
    o = o << 20 >> 20;
    return ((uint32_t)o >> 20 & 1) << 31 | ((uint32_t)o >> 1 & 0x3FF) << 21 | ((uint32_t)o >> 11 & 1) << 20 | ((uint32_t)o >> 12 & 0xFF) << 12 | to << 7 | 0x6F;
  };
  const uint32_t word = (c >> 10 & 7) << 3 | (c >> 6 & 1) << 2 | (c >> 5 & 1) << 6;
  switch ((c & 3) << 3 | c >> 13) {
    case 0: return c ? I((c >> 7 & 15) << 6 | (c >> 11 & 3) << 4 | (c >> 5 & 1) << 3 | (c >> 6 & 1) << 2, 2, 0, p, 0x13) : 0;
    case 2: return I(word, q, 2, p, 3);
    case 6: return store(word, p, q);
    case 8: return I(imm, rd, 0, rd, 0x13);
    case 9: return jump(1);
    case 10: return I(imm, 0, 0, rd, 0x13);
    case 11:
      if (rd != 2) return (uint32_t)imm << 12 | rd << 7 | 0x37;
      return I((int32_t)((c >> 12 & 1) << 9 | (c >> 6 & 1) << 4 | (c >> 5 & 1) << 6 | (c >> 3 & 3) << 7 | (c >> 2 & 1) << 5) << 22 >> 22, 2, 0, 2, 0x13);
    case 12:
      switch (c >> 10 & 3) {
        case 0: return I(rs2, q, 5, q, 0x13);
        case 1: return I(0x400 | rs2, q, 5, q, 0x13);
        case 2: return I(imm, q, 7, q, 0x13);
      }
      if (c >> 12 & 1) return 0;
      return R((c >> 5 & 3) == 0 ? 32 : 0, p, q, (const uint32_t[]){0, 4, 6, 7}[c >> 5 & 3], q);
    case 13: return jump(0);
    case 14: case 15: {
      const int32_t o = (int32_t)((c >> 12 & 1) << 8 | (c >> 10 & 3) << 3 | (c >> 5 & 3) << 6 | (c >> 3 & 3) << 1 | (c >> 2 & 1) << 5) << 23 >> 23;
      return ((uint32_t)o >> 12 & 1) << 31 | ((uint32_t)o >> 5 & 63) << 25 | q << 15 | (c >> 13 & 1) << 12 | ((uint32_t)o >> 1 & 15) << 8 | ((uint32_t)o >> 11 & 1) << 7 | 0x63;
    }
    case 16: return I(rs2, rd, 1, rd, 0x13);
    case 18: return I((c >> 12 & 1) << 5 | (c >> 4 & 7) << 2 | (c >> 2 & 3) << 6, 2, 2, rd, 3);
    case 20:
      if (!rs2) return rd ? I(0, rd, 0, c >> 12 & 1, 0x67) : 0;
      return R(0, rs2, c >> 12 & 1 ? rd : 0, 0, rd);
    case 22: return store((c >> 9 & 15) << 2 | (c >> 7 & 3) << 6, rs2, 2);
  }
  return 0;
}

int main(int argc, char** argv) {
  std::vector<uint8_t> file(1 << 20), mem(1 << 20);
  FILE* f = argc > 1 ? std::fopen(argv[1], "rb") : nullptr;
  if (!f || std::fread(file.data(), 1, file.size(), f) < 52) return std::puts("no program"), 2;
  std::fclose(f);
  const auto word = [&](uint32_t at) { uint32_t v; std::memcpy(&v, &file.at(at + 3) - 3, 4); return v; };
  for (uint32_t n = 0, at = word(28); n < (word(44) & 0xFFFF); n++, at += 32) {  // ELF program headers
    const uint32_t from = word(at + 4), to = word(at + 8), size = word(at + 16);
    if (word(at) == 1 && from + size <= file.size() && to + size <= mem.size()) std::memcpy(&mem[to], &file[from], size);
  }
  uint32_t x[32] = {}, pc = word(24);
  uint64_t cycles = 0, from = 0, sum = 0, most = 0, count = 0;
  const auto bad = [&](const char* why) { std::printf("%s at %x\n", why, pc); return 2; };
  for (;;) {
    if (pc > mem.size() - 4) return bad("jump out of memory");
    uint32_t i;
    std::memcpy(&i, &mem[pc], 4);
    const uint32_t size = (i & 3) == 3 ? 4 : 2;
    if (size == 2) i = expand(i & 0xFFFF);
    const uint32_t rd = i >> 7 & 31, f3 = i >> 12 & 7, f7 = i >> 25, a = x[i >> 15 & 31], b = x[i >> 20 & 31];
    const int32_t immI = (int32_t)i >> 20, immS = ((int32_t)i >> 25 << 5) | rd;
    uint32_t next = pc + size, r = 0;
    bool write = true;
    cycles++;
    switch (i & 127) {
      case 0x37: r = i & ~4095u; break;
      case 0x17: r = pc + (i & ~4095u); break;
      case 0x6F:
        r = next;
        next = pc + (((int32_t)i >> 31 << 20) | (i & 0xFF000) | (i >> 9 & 0x800) | (i >> 20 & 0x7FE));
        cycles += 2;
        break;
      case 0x67: r = next; next = (a + immI) & ~1u; cycles += 2; break;
      case 0x63: {
        write = false;
        const bool lt = f3 & 2 ? a < b : (int32_t)a < (int32_t)b, take = (f3 & 4 ? lt : a == b) != (f3 & 1);
        if (take) next = pc + (((int32_t)i >> 31 << 12) | (i << 4 & 0x800) | (i >> 20 & 0x7E0) | (i >> 7 & 0x1E)), cycles += 2;
        break;
      }
      case 0x03: {
        const uint32_t at = a + immI;
        if (at > mem.size() - 4) return bad("load out of memory");
        std::memcpy(&r, &mem[at], 4);
        if (f3 == 0) r = (int8_t)r;
        else if (f3 == 1) r = (int16_t)r;
        else if (f3 == 4) r &= 0xFF;
        else if (f3 == 5) r &= 0xFFFF;
        cycles++;
        break;
      }
      case 0x23: {
        const uint32_t at = a + immS;
        if (at > mem.size() - 4) return bad("store out of memory");
        std::memcpy(&mem[at], &b, 1 << f3);
        write = false;
        break;
      }
      case 0x13: case 0x33: {
        const bool reg = i & 32;
        const uint32_t v = reg ? b : (uint32_t)immI;
        if (reg && f7 == 1) {
          const int64_t sa = (int32_t)a, sb = (int32_t)b;
          switch (f3) {
            case 0: r = a * b; break;
            case 1: r = (uint64_t)(sa * sb) >> 32; break;
            case 2: r = (uint64_t)(sa * (int64_t)(uint64_t)b) >> 32; break;
            case 3: r = (uint64_t)a * b >> 32; break;
            case 4: r = b ? (uint32_t)(sa / sb) : ~0u; break;
            case 5: r = b ? a / b : ~0u; break;
            case 6: r = b ? (uint32_t)(sa % sb) : a; break;
            case 7: r = b ? a % b : a; break;
          }
          if (f3 & 4) cycles += 18;
          break;
        }
        switch (f3) {
          case 0: r = reg && f7 == 32 ? a - b : a + v; break;
          case 1: r = a << (v & 31); break;
          case 2: r = (int32_t)a < (int32_t)v; break;
          case 3: r = a < v; break;
          case 4: r = a ^ v; break;
          case 5: r = f7 == 32 ? (uint32_t)((int32_t)a >> (v & 31)) : a >> (v & 31); break;
          case 6: r = a | v; break;
          case 7: r = a & v; break;
        }
        break;
      }
      case 0x0F: write = false; break;
      case 0x73:
        write = false;
        if (x[10] == 1) from = cycles;
        else if (x[10] == 2) sum += cycles - from, most = std::max(most, cycles - from), count++;
        else {
          float result;
          std::memcpy(&result, &x[11], 4);
          const double us = most / 150.0;
          if (x[10]) std::printf("ended with code %u\n", x[10]);
          std::printf("sum %.3f, mean %llu, worst %llu cycles = %.1f us at 150 MHz\n", result, (unsigned long long)(sum / count), (unsigned long long)most, us);
          return x[10] || us > 115;  // the simulation allows 140 us from reading the sensors to the new voltage, 25 of them for the hardware
        }
        break;
      default: return bad("unknown instruction");
    }
    if (write && rd) x[rd] = r;
    pc = next;
  }
}
