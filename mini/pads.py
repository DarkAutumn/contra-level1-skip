#!/usr/bin/env python3
"""Writes the inputs in mini/pads again: one line a frame, both pads, as traces/*.pads."""
import os
import random

A, B, SELECT, START, UP, DOWN, LEFT, RIGHT = (1 << bit for bit in range(8))
FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "pads")


def tapping_b(buttons):
    return lambda frame: buttons | B * (frame % 4 == 0)


def play(*parts):
    """Parts are (frames, buttons of player 1, and of player 2 if he plays). Buttons may be a function of the frame within the part."""
    pressed = lambda buttons, frame: buttons(frame) if callable(buttons) else buttons
    return [(pressed(one, frame), pressed(two[0], frame) if two else 0) for frames, one, *two in parts for frame in range(frames)]


def at_random(seed, frames):
    """A clumsy pair: they walk both ways, seldom shoot, press Start and Select now and then. It begins with the first demo."""
    chance, pads = random.Random(seed), [(0, 0)] * 700
    while len(pads) < frames:
        length, way = chance.randint(4, 40), chance.random()
        one = RIGHT if way < .45 else LEFT if way < .75 else 0
        if chance.random() < .12:
            one |= DOWN
        if chance.random() < .08:
            one |= chance.choice([START, START, SELECT, UP, A])
        one_shoots, way = chance.random() < .12, chance.random()
        two = RIGHT if way < .45 else LEFT if way < .7 else 0
        two_shoots = chance.random() < .1
        pads += [(one | B * (one_shoots and frame % 3 == 0), two | B * (two_shoots and frame % 5 == 0)) for frame in range(length)]
    return pads[:frames]


NEW_GAME = (30, 0), (4, START), (40, 0)
TWO_PLAYERS = (10, 0), (4, SELECT), (16, 0), (4, START), (40, 0)
SECOND_GAME = *NEW_GAME, (460, RIGHT), (88, 0), (4, START), (40, 0), (5, RIGHT)
WIN = (740, tapping_b(RIGHT)), (300, tapping_b(0))

INPUTS = {
    "win": play(*NEW_GAME, *WIN),
    "random-1": at_random(44, 12000),
    "random-2": at_random(42, 12000),
    # The first turret is left alive, and a pause lets its shot leave the screen before the door comes. Then two soldiers live long enough.
    "bug": play(*NEW_GAME, (20, 0), (100, tapping_b(RIGHT)), (520, RIGHT | DOWN), (54, DOWN), (450, RIGHT | DOWN)),
    # Both scroll, and after the pauses the turret draws in a frame with two columns: no room in the draw list.
    "guard": play(*TWO_PLAYERS, (260, RIGHT | DOWN, RIGHT | DOWN), (1, DOWN, RIGHT | DOWN), (3, DOWN, DOWN), (36, RIGHT | DOWN, RIGHT | DOWN), (100, 0)),
    # For mini-nest. In the second, handlers go on nesting until the stack has run into the soldiers' counters, and the CPU jams.
    "nest": play(*NEW_GAME, (157, SELECT), *WIN),
    "nest-deep": play(*NEW_GAME, (200, SELECT)),
    # Here a lag handler comes to a command that starts another sound.
    "nest-lag": play(*NEW_GAME, (500, SELECT | RIGHT)),
    # For the blind test. A first game gets to the second screen. In the next one a soldier in slot 3 is shot in the one frame in which it stands at 0.
    # The player lies down to let it pass, or stands, loses a life to it and is invincible.
    "blind": play(*SECOND_GAME, (179, DOWN), (1, DOWN | B), (400, DOWN)),
    "blind-stand": play(*SECOND_GAME, (179, 0), (1, B), (400, 0)),
    # For the toy.
    "toy-600": play((600, A)),
    "toy-100": play((100, A), (50, 0)),
    "toy-30": play((30, A), (50, 0)),
}

if __name__ == "__main__":
    os.makedirs(FOLDER, exist_ok=True)
    for name, pads in INPUTS.items():
        with open(os.path.join(FOLDER, name + ".pads"), "w") as out:
            out.writelines("%02X %02X\n" % pair for pair in pads)
