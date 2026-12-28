// The sound engine of Contra, run from the ROM on a small 6502, to see what it leaves in $011E, $011F, $0148-$014D and $015A-$015F.
//
//     cc -O2 -o engine engine.c
//     ./engine ROM alone               each sound by itself, until it ends or for 30,000 ticks
//     ./engine ROM mixed TICKS SEED    random sounds: cut off, taking each other's slots, with pauses, silence and codes that aren't sounds
//     ./engine ROM title RUNS SEED N   a song cut off anywhere under other sounds, then silence, then tune N (hex) for 1 to 400 ticks:
//                                      what stands in $011E and $011F after that
//
// Prints for each cell its number and the values that were stored. With 1000 added: what stood there after each tick, for $0148-$014D.
// No cycles, no PPU, no interrupts: the engine is over long before the next one.
// Stops with an error on an instruction it doesn't know, an endless loop, or a bank or stack that doesn't come back.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;

enum { TICK = 0x80D5, PLAY_SOUND = 0xC16B, BACK = 0xFFFF, TOP = 0xF0, SILENCE = 1, C = 1, Z = 2, V = 0x40, N = 0x80 };

static u8 file[16 + 131072], ram[2048], A, X, Y, S, P;
static u16 pc;
static int bank;
static u8 seen[2048][256], rest[6][256];

static void die(const char *what) {
    fprintf(stderr, "%s at %d:%04X\n", what, bank, pc);
    exit(1);
}

static u8 rd(u16 a) {
    if (a < 0x2000) return ram[a & 2047];
    if (a < 0x8000) return 0;
    return file[16 + ((a < 0xC000 ? bank : 7) << 14 | (a & 0x3FFF))];
}

static void wr(u16 a, u8 v) {
    if (a < 0x2000) {
        ram[a & 2047] = v;
        seen[a & 2047][v] = 1;
    } else if (a >= 0x8000) {
        bank = v & 7;
    }
}

static void put(int flag, int on) { P = on ? P | flag : P & ~flag; }
static u8 nz(u8 v) { put(N, v & 0x80); put(Z, !v); return v; }
static void push(u8 v) { ram[0x100 + S--] = v; }
static u8 pop(void) { return ram[0x100 + ++S]; }
static u16 word(u16 a) { return rd(a) | rd(a + 1) << 8; }
static u16 zero(u8 a) { return ram[a] | ram[(u8)(a + 1)] << 8; }
static void compare(u8 a, u8 v) { put(C, a >= v); nz(a - v); }

static void add(u8 v) {
    int sum = A + v + (P & C);
    put(C, sum > 255);
    put(V, ~(A ^ v) & (A ^ sum) & 0x80);
    A = nz(sum);
}

static u8 shift(int kind, u8 v) {  // asl rol lsr ror
    int in = kind & 1 ? P & C : 0;
    put(C, kind < 2 ? v >> 7 : v & 1);
    return nz(kind < 2 ? v << 1 | in : v >> 1 | in << 7);
}

static void step(void) {
    u8 op = rd(pc), arg = rd(pc + 1);
    u16 wide = word(pc + 1), a;
    int row = op >> 5, column = op >> 2 & 7, size;

    switch (op) {
    case 0x20: push((pc + 2) >> 8); push(pc + 2); pc = wide; return;
    case 0x60: a = pop(); pc = (a | pop() << 8) + 1; return;
    case 0x4C: pc = wide; return;
    case 0x6C: pc = rd(wide) | rd((wide & 0xFF00) | ((wide + 1) & 0xFF)) << 8; return;
    }
    if ((op & 0x1F) == 0x10) {
        static const u8 flags[] = {N, V, C, Z};
        int taken = !!(P & flags[op >> 6]) == (row & 1);
        pc += 2 + (taken ? (int8_t)arg : 0);
        return;
    }
    size = 1;
    switch (op) {
    case 0x48: push(A); break;
    case 0x68: A = nz(pop()); break;
    case 0x08: push(P | 0x30); break;
    case 0x28: P = pop(); break;
    case 0x18: put(C, 0); break;
    case 0x38: put(C, 1); break;
    case 0xEA: break;
    case 0xAA: X = nz(A); break;
    case 0x8A: A = nz(X); break;
    case 0xA8: Y = nz(A); break;
    case 0x98: A = nz(Y); break;
    case 0xE8: nz(++X); break;
    case 0xCA: nz(--X); break;
    case 0xC8: nz(++Y); break;
    case 0x88: nz(--Y); break;
    case 0x0A: case 0x2A: case 0x4A: case 0x6A: A = shift(row, A); break;
    default: size = 0;
    }
    if (size) { pc += size; return; }

    int group = op & 3;
    u8 by = group == 2 && (row == 4 || row == 5) ? Y : X;
    size = 2;
    a = pc + 1;
    switch (column) {
    case 0: if (group == 1) a = zero(arg + X); break;
    case 1: a = arg; break;
    case 2: if (group != 1) die("unknown instruction"); break;
    case 3: a = wide; size = 3; break;
    case 4: if (group != 1) die("unknown instruction"); a = zero(arg) + Y; break;
    case 5: a = (u8)(arg + by); break;
    case 6: if (group != 1) die("unknown instruction"); a = wide + Y; size = 3; break;
    case 7: a = wide + by; size = 3; break;
    }
    if (group == 1) {
        switch (row) {
        case 0: A = nz(A | rd(a)); break;
        case 1: A = nz(A & rd(a)); break;
        case 2: A = nz(A ^ rd(a)); break;
        case 3: add(rd(a)); break;
        case 4: wr(a, A); break;
        case 5: A = nz(rd(a)); break;
        case 6: compare(A, rd(a)); break;
        case 7: add(~rd(a)); break;
        }
    } else if (group == 2) {
        switch (row) {
        case 4: wr(a, X); break;
        case 5: X = nz(rd(a)); break;
        case 6: wr(a, nz(rd(a) - 1)); break;
        case 7: wr(a, nz(rd(a) + 1)); break;
        default: wr(a, shift(row, rd(a)));
        }
    } else if (group == 0) {
        switch (row) {
        case 1: put(N, rd(a) & N); put(V, rd(a) & V); put(Z, !(A & rd(a))); break;
        case 4: wr(a, Y); break;
        case 5: Y = nz(rd(a)); break;
        case 6: compare(Y, rd(a)); break;
        case 7: compare(X, rd(a)); break;
        default: die("unknown instruction");
        }
    } else {
        die("unknown instruction");
    }
    pc += size;
}

static void call(u16 routine, u8 a) {
    int before = bank, left = 200000;
    A = a;
    S = TOP;
    push((BACK - 1) >> 8);
    push((BACK - 1) & 0xFF);
    ram[0x1B] = 1;
    for (pc = routine; pc != BACK; step())
        if (!--left) die("endless");
    ram[0x1B] = 0;
    if (S != TOP || bank != before) die("stack or bank lost");
}

static void tick(void) {
    bank = 1;
    call(TICK, 0);
    for (int slot = 0; slot < 6; slot++) rest[slot][ram[0x148 + slot]] = 1;
}
static void play(u8 sound) { X = rand(); Y = rand(); bank = rand() & 7; call(PLAY_SOUND, sound); }
static void clear(void) { memset(ram, 0, 0x7E0); }  // as RESET does

static void print(int cell, const u8 *values) {
    printf("%04X:", cell);
    for (int v = 0; v < 256; v++)
        if (values[v]) printf(" %02X", v);
    printf("\n");
}

static void show(int cell) { print(cell, seen[cell]); }

static void alone(void) {
    for (int sound = 1; sound < 0x5A; sound++) {
        int playing = 1;
        clear();
        play(SILENCE);
        play(sound);
        for (int t = 0; t < 30000 && playing; t++) {
            tick();
            playing = 0;
            for (int slot = 0; slot < 6; slot++) playing |= ram[0x106 + slot];
        }
    }
}

static void mixed(long ticks) {
    static const int spans[] = {2, 20, 200, 3000};
    while (ticks > 0) {
        int what = rand() % 100;
        if (rand() % 2000 == 0) clear();
        ram[0x194] = rand() % 3;  // players alive at a level's end, which the end of sound 57 looks at
        if (what < 3) play(SILENCE);
        else if (what < 50) play(1 + rand() % 0x5D);
        else if (what < 55) ram[0x25] ^= 1;  // pause
        else if (what < 57) play(rand());
        for (int t = rand() % 4 ? 1 + rand() % spans[rand() & 3] : 0; t > 0; t--, ticks--) {
            if (rand() % 50 == 0) play(1 + rand() % 0x5D);
            tick();
        }
    }
}

static void title(long runs, int tune) {
    static const u8 songs[] = {0x2A, 0x2E, 0x32, 0x36, 0x3A, 0x3E, 0x42, 0x46, 0x4A, 0x4E, 0x26};
    static u8 last[2][256];
    for (long run = 0; run < runs; run++) {
        if (run % 3000 == 0) clear();
        play(SILENCE);
        play(songs[rand() % sizeof songs]);
        for (int t = rand() % 2500; t > 0; t--) {
            if (rand() % 15 == 0) play(1 + rand() % 0x25);
            tick();
        }
        // As the game does: when the last life is lost it ends in 7:CF22, `jmp init_APU_channels`, which runs the same 1:8712 as sound 1, and
        // the tune comes only some frames later, at 7:CF86.
        play(SILENCE);
        play(tune);
        for (int t = 1 + (rand() % 3 ? rand() % 400 : 0); t > 0; t--) tick();
        if (rand() & 1) play(SILENCE);
        last[0][ram[0x11E]] = last[1][ram[0x11F]] = 1;
    }
    memcpy(seen[0x11E], last, sizeof last);
}

int main(int count, char **args) {
    FILE *rom = count > 2 ? fopen(args[1], "rb") : NULL;
    if (!rom || fread(file, 1, sizeof file, rom) != sizeof file) {
        fprintf(stderr, "usage: engine ROM alone | mixed TICKS SEED | title RUNS SEED TUNE\n");
        return 2;
    }
    if (count > 4) srand(atoi(args[4]));
    if (!strcmp(args[2], "alone")) alone();
    else if (!strcmp(args[2], "mixed") && count == 5) mixed(atol(args[3]));
    else if (!strcmp(args[2], "title") && count == 6) title(atol(args[3]), strtol(args[5], NULL, 16));
    else return 2;
    show(0x11E);
    show(0x11F);
    if (args[2][0] == 't') return 0;
    for (int cell = 0x15A; cell < 0x160; cell++) show(cell);
    for (int slot = 0; slot < 6; slot++) {
        show(0x148 + slot);
        print(0x1148 + slot, rest[slot]);
    }
    return 0;
}
