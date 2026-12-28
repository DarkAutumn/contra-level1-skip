-- Shows how the recording ends. Load this script in Mesen, then play game4-mesen.mmo or whole-video-mesen.mmo.
-- In the one frame in which the recording glitches it sets the byte $3B to 1, "the boss is defeated". It changes nothing else, in no other frame.

local frames = { [3131] = true, [14903] = true }  -- the frame's number, in each of the movies

emu.addEventCallback(function()
  local read = function(address) return emu.read(address, emu.memType.nesInternalRam) end
  -- Screen 9, pixel $66 of level 1: he is in the air between the two capsules.
  if read(0x64) ~= 9 or read(0x65) ~= 0x66 or read(0x3B) ~= 0 then return end
  if frames[emu.getState()["ppu.frameCount"]] then
    emu.write(0x3B, 1, emu.memType.nesInternalRam)
    emu.displayMessage("Glitch", "$3B = 1")
    emu.log("$3B set in frame " .. emu.getState()["ppu.frameCount"])
  end
end, emu.eventType.inputPolled)
