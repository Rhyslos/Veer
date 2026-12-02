-- Veer's runtime: the helpers every translated program uses.
--
-- Loaded once, before the program. It's given one function, `write`, which shows a piece of
-- text (veer run sends it to the screen; an engine can send it anywhere), and gives back the
-- table of helpers that the program receives as `V`.

local write = ...
local V = {}

-- An int as text: every digit, never an exponent.
function V.int_text(n: number): string
	return string.format("%.0f", n)
end

-- A float as text: up to 15 digits, and always with its point, so it can't be taken for an int
-- (3.0, 0.333333333333333). Very big or very small ones use an exponent: 1.0e+20.
function V.float_text(x: number): string
	local s = string.format("%.15g", x)
	if string.find(s, ".", 1, true) or string.find(s, "n", 1, true) then
		return s -- already has a point, or is inf or nan
	end
	local e = string.find(s, "e", 1, true)
	if e then
		return string.sub(s, 1, e - 1) .. ".0" .. string.sub(s, e)
	end
	return s .. ".0"
end

-- print(…): its values, already text, on one line, split by spaces.
function V.print(...: string)
	write(table.concat({ ... }, " ") .. "\n")
end

return V
