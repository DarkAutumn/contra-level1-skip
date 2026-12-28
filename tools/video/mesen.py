"""Movies for Mesen: writes them, and plays them in Mesen's own core.

    mesen.py write PADS OUT.mmo [--about TEXT] [--sha1 HASH]
                                            an input of ours (a line of two bytes for each frame, from power-on) as a movie. HASH is that of the ROM's file, baserom.nes if not given
    mesen.py play CORE ROM MOVIE TRACE [--frames N] [--lua SCRIPT] [--before MOVIE]
                                            plays the movie, and writes the 2,048 bytes of RAM of each frame like `contra replay --trace`
    mesen.py settings CORE ROM OUT.mmo      has Mesen record a movie of a few frames itself, to see what it writes

movies.py checks a movie with this, test_movies.py tests what needs no Mesen.

CORE is Mesen's library, MesenCore.so. The installed Mesen unpacks it into its home folder; a build of MesenCE has it in InteropDLL/obj.linux-x64. This is all of Mesen but
its windows, and `play` calls just what the menu's Tools > Movies > Play calls. Before that Mesen is as it is without any settings: RAM at random, no pads, region by itself. So
what makes the movie the same each time can only be in the movie. --before plays a second of another movie first, to see that the settings of that one leave nothing behind.

What is in a movie (Core/Shared/Movies/MesenMovie.cpp, MovieRecorder.cpp): a zip with
- GameSettings.txt: the versions, the ROM's name and SHA-1 (Mesen shows neither and compares neither), and all settings that change what a game does (EmuSettings::Serialize).
  They count while the movie plays; a setting that is left out stays as the user has it.
- Input.txt: a line for each time that Mesen asks for the buttons, `|RP|UDLRSsBA|UDLRSsBA`, with a dot for what isn't pressed. RP are the console's reset and power.
- SaveState.mss if the movie begins there. Ours don't: they begin at power-on.
Version 2 of the format (Mesen 2.0 to 2.1.1) begins with the second time that Mesen asks, at the first VBlank. Later ones (format 3) read version 2 like that too, so ours are of version 2.
"""
import ctypes
import os
import shutil
import sys
import tempfile
import time
import zipfile

NAME, SHA1 = "Contra (USA).nes", "c9ea66bb7cb30ad5343f1721b1d4d3219859319b"  # baserom.nes
# All that EmuSettings::Serialize has for the NES, by the names in a movie that Mesen 2.1.1 wrote (`settings`), with the usual values, and no random ones.
SETTINGS = """\
emu.consoleType Nes
video.integerFpsMode false
emulation.runAheadFrames 0
game.dipSwitches 0
nes.consoleType Nes001
nes.ramPowerOnState AllZeros
nes.randomizeMapperPowerOnState false
nes.randomizeCpuPpuAlignment false
nes.disableOamAddrBug false
nes.disablePaletteRead false
nes.disablePpu2004Reads false
nes.disableGameGenieBusConflicts false
nes.disablePpuReset false
nes.enableOamDecay false
nes.enablePpu2000ScrollGlitch false
nes.enablePpu2006ScrollGlitch false
nes.enablePpuOamRowCorruption false
nes.restrictPpuAccessOnFirstFrame false
nes.enableCpuTestMode false
nes.enableDmcSampleDuplicationGlitch false
nes.enablePpuSpriteEvalBug false
nes.ppuExtraScanlinesAfterNmi 0
nes.ppuExtraScanlinesBeforeNmi 0
nes.region Ntsc
nes.lightDetectionRadius 0
nes.port1.type NesController
nes.port1SubPorts[0].type None
nes.port1SubPorts[1].type None
nes.port1SubPorts[2].type None
nes.port1SubPorts[3].type None
nes.port2.type NesController
nes.expPort.type None
nes.expPortSubPorts[0].type None
nes.expPortSubPorts[1].type None
nes.expPortSubPorts[2].type None
nes.expPortSubPorts[3].type None
"""
KEYS = "UDLRSsBA"  # NesController::GetKeyNames; S is Start, s is Select
BITS = [0x10, 0x20, 0x40, 0x80, 0x08, 0x04, 0x02, 0x01]
RAM = 2048


def settings(sha1):
    return "MesenVersion 2.1.1\nMovieFormatVersion 2\nGameFile %s\nSHA1 %s\n" % (NAME, sha1) + SETTINGS


def write(pads, out, sha1=SHA1, about=""):
    with open(pads) as file:
        frames = [[int(byte, 16) for byte in line.split()] for line in file]
    for number, frame in enumerate(frames):
        if any(held & 0x30 == 0x30 or held & 0xC0 == 0xC0 for held in frame):
            sys.exit("frame %d has opposite directions, which Mesen drops unless the user has allowed them; no movie can say so" % number)
    if not frames:
        sys.exit("there are no frames")
    if any(frames[0]):
        sys.exit("nobody asks for the buttons of frame 0")
    keys = lambda held: "".join(key if held & bit else "." for key, bit in zip(KEYS, BITS))
    text = "".join("|..|%s|%s\n" % tuple(map(keys, frame)) for frame in frames[1:])
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as file:
        # The same input gives the same file.
        for name, content in (("Input.txt", text), ("GameSettings.txt", settings(sha1)), ("MovieInfo.txt", "Author \nDescription\n" + about)):
            file.writestr(zipfile.ZipInfo(name, (2026, 12, 27, 0, 0, 0)), content, zipfile.ZIP_DEFLATED)


def read(movie):
    """The buttons of a movie, a pair for each frame, as in PADS."""
    with zipfile.ZipFile(movie) as file:
        lines = file.read("Input.txt").decode().splitlines()
    held = lambda text: sum(bit for key, bit in zip(text, BITS) if key != ".")
    frames = [(0, 0)]
    for line in lines:
        _, console, one, two = line.split("|")
        if console != "..":
            raise ValueError("somebody presses reset or power")
        frames.append((held(one), held(two)))
    return frames


# scripts/mesen.lua without its buttons: RAM as Mesen asks for the pads, with the write that comes in the same cycle put right.
LUA = """
local out = assert(io.open(%r, "wb"))
local frames, frame, words, late = %d, 0, {}, nil
local function write(addr, value)
  if not late then return end
  emu.removeMemoryCallback(late, emu.callbackType.write, 0, 0x1FFF)
  late = nil
  local s = emu.getState()
  if s["ppu.scanline"] == 241 and s["ppu.cycle"] == 0 then
    local at = out:seek()
    out:seek("cur", (addr & 0x7FF) - 2048)
    out:write(string.char(value))
    out:seek("set", at)
  end
end
emu.addEventCallback(function()
  if emu.getState()["ppu.scanline"] ~= 241 then return end
  if frame == frames then
    out:close()
    frame = frame + 1
    assert(io.open(%r, "w")):close()
  elseif frame < frames then
    for i = 0, 511 do words[i + 1] = string.pack("<I4", emu.read32(i * 4, emu.memType.nesInternalRam)) end
    out:write(table.concat(words))
    late = late or emu.addMemoryCallback(write, emu.callbackType.write, 0, 0x1FFF)
    frame = frame + 1
  end
end, emu.eventType.inputPolled)
"""


class DebugConfig(ctypes.Structure):
    """Core/Shared/SettingTypes.h: 46 switches, how the GBA's code is shown, a switch, may scripts use files, may they use the network, how many seconds one may take."""
    _fields_ = [("switches", ctypes.c_bool * 46), ("gba", ctypes.c_uint8), ("ws", ctypes.c_bool), ("files", ctypes.c_bool), ("network", ctypes.c_bool), ("timeout", ctypes.c_uint32)]


class RecordOptions(ctypes.Structure):
    _fields_ = [("file", ctypes.c_char * 2000), ("author", ctypes.c_char * 250), ("description", ctypes.c_char * 10000), ("start", ctypes.c_int)]


MAXIMUM_SPEED, CONSOLE_MODE = 0x04, 0x10


class Mesen:
    def __init__(self, core, rom):
        self.home = tempfile.TemporaryDirectory()
        games = os.path.join(os.path.dirname(os.path.abspath(core)), "MesenNesDB.txt")
        if os.path.exists(games):
            shutil.copy(games, self.home.name)
        self.core = ctypes.CDLL(os.path.abspath(core))
        self.core.InitDll()
        self.core.InitializeEmu(self.home.name.encode(), None, None, True, True, True, True)
        config = DebugConfig(files=True, timeout=60)
        self.core.SetDebugConfig(config)
        self.core.SetEmulationFlag(CONSOLE_MODE, True)
        self.core.SetEmulationFlag(MAXIMUM_SPEED, True)
        self.core.Pause()
        self.core.LoadRom.restype = ctypes.c_bool
        self.core.MoviePlaying.restype = ctypes.c_bool
        if not self.core.LoadRom(os.path.abspath(rom).encode(), None):
            raise RuntimeError("Mesen doesn't load " + rom)

    def log(self):
        text = ctypes.create_string_buffer(100_000)
        self.core.GetLog(text, len(text))
        return text.value.decode()

    def script(self, text):
        return self.core.LoadScript(b"script", b"/tmp/", text.encode(), -1)

    def script_log(self, number):
        text = ctypes.create_string_buffer(100_000)
        self.core.GetScriptLog(number, text, len(text))
        return text.value.decode()


def play(mesen, movie, trace, frames=None, lua=None, before=None):
    if before:
        mesen.core.MoviePlay(os.path.abspath(before).encode())
        mesen.core.Resume(); time.sleep(1); mesen.core.Pause()
        mesen.core.MovieStop()
    mesen.core.MoviePlay(os.path.abspath(movie).encode())
    if not mesen.core.MoviePlaying():
        raise RuntimeError("Mesen doesn't play the movie\n" + mesen.log())
    done = os.path.join(mesen.home.name, "done")
    if os.path.exists(trace):
        os.remove(trace)
    if frames is None:
        frames = len(read(movie))
    # As text in Lua.
    numbers = [mesen.script((LUA.replace("%r", '"%s"') % (os.path.abspath(trace), frames, done)))]
    if lua:
        with open(lua) as file:
            numbers.append(mesen.script(file.read()))
    mesen.core.Resume()
    limit = time.monotonic() + 60 + frames / 20
    while not os.path.exists(done):
        time.sleep(.5)
        # Once in a while Mesen stays stopped where the power cycle left it.
        if not os.path.exists(trace) or not os.path.getsize(trace):
            mesen.core.Resume()
        if time.monotonic() > limit:
            raise RuntimeError("Mesen isn't done\n" + mesen.log() + "".join(map(mesen.script_log, numbers)))
    print("".join(line + "\n" for number in numbers for line in mesen.script_log(number).splitlines() if not line.startswith("Registered memory")), end="")
    mesen.core.Stop()
    mesen.core.Release()
    return frames


def main():
    words, options = sys.argv[1:], {}
    for name in ("--frames", "--lua", "--before", "--about", "--sha1"):
        if name in words:
            at = words.index(name)
            options[name[2:]] = words[at + 1]
            del words[at:at + 2]
    mine = {"write": (3, {"about", "sha1"}), "play": (5, {"frames", "lua", "before"}), "settings": (4, set())}
    if not words or words[0] not in mine or len(words) != mine[words[0]][0] or not options.keys() <= mine[words[0]][1]:
        sys.exit(__doc__)
    if words[0] == "write":
        write(words[1], words[2], **options)
        return
    if "frames" in options:
        options["frames"] = int(options["frames"])
    mesen, status = Mesen(*words[1:3]), 0
    try:
        if words[0] == "play":
            print("%d frames" % play(mesen, *words[3:5], **options))
        else:
            mesen.core.MovieRecord(RecordOptions(file=os.path.abspath(words[3]).encode(), start=0))
            mesen.core.Resume(); time.sleep(.5); mesen.core.MovieStop()
            print(mesen.log())
    except Exception as why:
        print(why, file=sys.stderr)
        status = 1
    # The library's threads would keep the program from ending, so it leaves without the usual cleaning up.
    mesen.home.cleanup()
    sys.stdout.flush()
    os._exit(status)


if __name__ == "__main__":
    main()
