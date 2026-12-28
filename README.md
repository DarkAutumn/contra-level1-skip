# Can you skip the first boss of Contra?

I have been curious about Contra's Level 1 boss skip glitch ever since I first heard about it in [Summoning Salt's Contra video](https://youtu.be/GgOE64kgjjo?t=2091).  I spent some time digging through Contra's assembly but could never find anything that would explain it.

I reached out to the Contra community and [k1ngk0opa](https://www.speedrun.com/users/k1ngk0opa) provided me with the original recording of DK28's play, and it looks so tantalizingly close to being human-reproducable for a few reasons:

1. DK doesn't reset the game like most speedrunners.  Opting instead to simply die if he messes up and hit End on the game over screen.
2. Hitting End on the game over screen does NOT clear/blank the contents of ram (or randomize it) like a power on/reset would.  Instead quite a bit of memory is left over when doing this.  A lot of that leftover memory is written over before it's read, but not all of it.
3. On the run before the glitch happened, DK was fighting the level 1 boss and died to it!  This has real hallmark of "could be real, we might have a level skip if we can figure it out".

After failing to find anything in the Contra code myself a couple of years ago, I decided to try again with new tools made available recently, and it produced the anwser: **The glitch we see in Summoning Salt's video was definitely the result of hardware, not a human reproducable glitch.**

# The new tools: rattle and ratnes

Within the last couple of weeks, Anthropic released [rattle](https://github.com/anthropics/rattle), a programming language that allows true *verification of correctness* for computer programs, allowing us to prove the correctness of programs and prove statements about the program, such as "this program will never do X or Y when it does A and B."  A few days later Mikola Lysenko released [ratnes](https://github.com/mikolalysenko/ratnes), a rattle based emulator for the NES which he claims is based on the raw silicon chips in the NES themselves.  Setting aside the accuracy of that statement, the combination of these things allows us to build mathetmatically provable theorems about the internal memory state of NES video games and compare it to how the actual console (and emulators) behave.

This includes proving whether statements like "it's impossible to skip the level 1 boss in Contra" is mathematically true or false, with zero ambiguity...at least on this model of the console that ratnes constructs.

# Can hardware failure explain the glitch?

Hardware failure can indeed explain the glitch, but it doesn't prove that's what happened.

DK's video had 4 game played in it: the first three died in level 1, took further deaths to get a game over, pressed End, then started the game from the title screen before the "demo" of the game was played.  Pulling apart the video frame by frame, I generated a script with ai that will brute force search inputs which would lead to the exact video output we see from the NES recording.  This gave us a [Mesen replay](game4-mesen.mmo) which will frame by frame reproduce the video in question, though it does not reproduce the glitch.

Note:  This replay file may not be the exact inputs that DK used, since there are plenty of inputs you could do on the controller that wouldn't cause the rendered frame to change, but MIGHT cause the glitch internally.  So I searched every combination of buttons that produces the same video, and **none** of them produce the glitch.

Since the Mesen replay doesn't reproduce the glitch, I [simulated a hardware failure](glitch.lua) with Mesen.  Flipping a bit in the "boss killed" flag (0x3b) at the exact frame this happened in the game does reproduce the original video perfectly, including the 1 frame stutter.

Here's a video showing this: https://youtu.be/cn5TkLCBpn8

Again, this doesn't prove the glitch is due to hardware, only that a bit-flip or misread of an address COULD be a plausable explanation.

# Proving the first boss cannot be skipped

To actually show that we cannot skip this boss, we have to **prove** it can't happen.  The general theorem we are trying to prove is:  In a one-player game of Contra, no button presses can end stage 1 before the boss door has been destroyed.

I had opus/fable write the ratnes based proof for this theorem.  The full theorem is something like this actually:

*Take ratnes's model of an NTSC NES, running the unmodified Contra ROM. Start at power-on with any contents in RAM, or at a clean title screen (25 bytes of memory hold values we list). Don't press RESET. Let anything be pressed on both controllers at any moment.*

*If memory says that stage 1 has ended, then at least one of these happened earlier:*

1. *The player(s) killed the boss.*
2. *A demo started. (I didn't include this in the proof)*
3. *A two-player game started.*
4. *One of these happened: a) An interrupt began with 67 or more bytes on the stack while the game's busy flag ($1B) was 0, so it started a new round of game logic. b) An interrupt began with 89 or more bytes on the stack, unless the game was just starting a sound ($1B = $81). c) An interrupt began with 100 or more bytes on the stack, whatever the game was doing.*

The first 3 are straight forward.  The fourth is where it got tricky.  It turns out there actually MAY be ways to break Contra's first level and they are all contained in point #4, but I stopped the proof there...it explodes the proof by a lot, and a human can't do it anyway.

The game does all of it work ~60 times per second including enemy movmeent, checking collisions, reading hte controller, etc, and it's usually done LONG before the time is up.  So for a player to trigger something like #4 they have to:

1. **Overload the Game**.  The screen has to be absolutely packed with enemies and bullets, so the work takes nearly all of the time it has available.  This is extremely rare, and not possible to set up by hand.  It's a 1 in 50,000 ish chance of happening and a player can't make it happen.
2. **Hit a frame-perfect moment, which you can't see**.  The window to do this is 13 millionths of a second WITHIN a frame, which is impossible for a human to hit.
3. **Hold the exact right buttons**.  This isn't a fixed set of buttons, like hold up+a every time on that spot, it's a SPECIFIC set of buttons that's based on what's on screen.  No player can calculate what those are.
4. **Hit that window at least 8 times in a row**.

So that's my long way of saying that point #4, if even possible as some kind of skip, would be a TAS only trick and is not possible for humans.

# Conclusion

With all that said it means: there is no way for a speedrunner to skip the level 1 boss in Contra.

# Further info

This document was written by me with no AI/LLM involved.

Yes, AI was used to do the work in this repo.  I have a job and kids, and not enough time to do this by hand.

More details can be found in [details.md](DETAILS.md), which is AI written.
