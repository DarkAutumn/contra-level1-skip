-- Plays pads in Mesen from power-on and writes the RAM of each frame as `ckrun` does: 2,048 bytes, taken as vertical blank begins.
-- scripts/compare.py runs it.

local out = assert(io.open(os.getenv("CONTRA_TRACE"), "wb"))
local pads = assert(io.open(os.getenv("CONTRA_PADS"), "rb")):read("a")  -- two bytes a frame
local frames = #pads // 2

local names = {"a", "b", "select", "start", "up", "down", "left", "right"}
local buttons = {}
for byte = 0, 255 do
  buttons[byte] = {}
  for i, name in ipairs(names) do buttons[byte][name] = byte & (1 << (i - 1)) ~= 0 end
end

-- Where the first instruction is to find the machine, if not where Mesen starts it: "DOT/CPU CYCLE/SAMPLE TIMER". Mesen's own is 25/7/419.
-- For our phases it is 24 + dot offset / 8 - get first / 1016 - get first. That was found by comparing instructions, not from Mesen's source.
-- ratnes/docs/compare-sweep.md has found the same.
local dot, cycle, timer = (os.getenv("CONTRA_START") or ""):match("^(%d+)/(%d+)/(%d+)$")
local first
first = dot and emu.addMemoryCallback(function()
  if not first then return end
  emu.removeMemoryCallback(first, emu.callbackType.exec, 0, 0xFFFF)
  first = nil
  local start = {["ppu.cycle"] = tonumber(dot), ["cpu.cycleCount"] = tonumber(cycle), ["apu.dmc.timer.timer"] = tonumber(timer)}
  emu.setState(start)
  -- A name that Mesen doesn't know would change nothing.
  local now = emu.getState()
  for name, value in pairs(start) do
    if now[name] ~= value then emu.stop(2) end
  end
end, emu.callbackType.exec, 0, 0xFFFF)

-- Mesen asks for the buttons at line 241, dot 0, one dot before the flag for vertical blank is set, and in the middle of a CPU cycle. If the CPU writes in
-- this cycle, the write comes after the question and still belongs to the frame.
local late
local patched = 0  -- how often that happened
local function write(addr, value)
  if not late then return end
  emu.removeMemoryCallback(late, emu.callbackType.write, 0, 0x1FFF)
  late = nil
  local s = emu.getState()
  if s["ppu.scanline"] == 241 and s["ppu.cycle"] == 0 then
    local at = out:seek()
    out:seek("cur", (addr & 0x7FF) - 2048)
    out:write(string.char(value))
    patched = patched + 1
    out:seek("set", at)
  end
end

local frame, words = 0, {}
emu.addEventCallback(function()
  if frame == frames then
    out:close()
    local report = assert(io.open(os.getenv("CONTRA_REPORT"), "w"))
    report:write(patched)
    report:close()
    emu.stop(0)
    return
  end
  for i = 0, 511 do words[i + 1] = string.pack("<I4", emu.read32(i * 4, emu.memType.nesInternalRam)) end
  out:write(table.concat(words))
  late = late or emu.addMemoryCallback(write, emu.callbackType.write, 0, 0x1FFF)
  frame = frame + 1  -- the first poll ends frame 0, whose buttons nobody reads
  emu.setInput(buttons[pads:byte(2 * frame + 1) or 0], 0, 0)
  emu.setInput(buttons[pads:byte(2 * frame + 2) or 0], 0, 1)
end, emu.eventType.inputPolled)
