---------------------------------------------------------------------------------------------
-- Saving and loading: Save.write, Save.read, Save.has and Save.delete.
--
-- A save is kept as JSON text, by its name, in a store the runtime is given when it starts:
-- `veer run` keeps each in a file in the project's saves folder, `veer test` keeps them in
-- memory, and an engine can give its own. The store has read, write, has and delete, each
-- taking a save's name in small letters (so "Slot1" and "slot1" are one save on every
-- computer).
--
-- What's written and read is said by a kind the writer gives: a word ("int", "Vector3",
-- "key"), { state = … } for a state's option, { data = shape } for a data block, and
-- { array = kind, tag = … } or { grid = kind, tag = … }. Reading checks every value against
-- its kind, and gives nothing if anything doesn't fit: never half a value.
--
-- The file: {"veer": 1, "value": …}. Ints are numbers, floats numbers with a point, bigInts
-- text, options their path ("ActiveGame.Combat"), vectors and rotations lists of numbers
-- (rotations in degrees), colours [r, g, b, a], data blocks objects by their values' names,
-- arrays lists (or {"keys": […], "items": […]} when their keys aren't just 0, 1, 2…), grids
-- {"width": …, "height": …, "squares": […]}, and nothing is null.

local saves_store = store

do
	local MOST_LETTERS = 64

	local function check_name(name: string): string
		if #name == 0 then
			stop('A save needs a name, so it can be found again: give it one, like "slot1".')
		end
		if #name > MOST_LETTERS or string.find(name, "[^%w_%-]") then
			stop(
				'A save\'s name is at most 64 letters a to z, digits, `_` and `-`, so it works as a file\'s name on every computer, and "'
					.. name
					.. '" isn\'t. Use a name like "slot1".'
			)
		end
		return string.lower(name)
	end

	local function the_store()
		if saves_store == nil then
			stop("Saving isn't set up where this program runs, so nothing can be saved or loaded here.")
		end
		return saves_store
	end

	-------------------------------------------------------------------------------------------
	-- Writing JSON

	local function json_text(s: string): string
		local out = string.gsub(s, '[%c"\\]', function(c)
			if c == '"' then
				return '\\"'
			elseif c == "\\" then
				return "\\\\"
			elseif c == "\n" then
				return "\\n"
			elseif c == "\t" then
				return "\\t"
			elseif c == "\r" then
				return "\\r"
			end
			return string.format("\\u%04x", string.byte(c))
		end)
		return '"' .. out .. '"'
	end

	local function number_text(x: number, float: boolean): string
		if x ~= x or x == math.huge or x == -math.huge then
			stop("A number too big to write down (" .. tostring(x) .. ") can't be saved. Keep numbers within reach, like with `Maths.clamp`.")
		end
		if not float then
			return V.int_text(x)
		end
		if x == 0 then
			return "0.0"
		end
		local s = string.format("%.17g", x)
		if not string.find(s, "[%.e]") then
			s ..= ".0"
		end
		return s
	end

	local function shape_kinds(shape)
		local kinds = rawget(shape, "kind_list")
		if kinds == nil then
			kinds = shape.kinds()
			rawset(shape, "kind_list", kinds)
		end
		return kinds
	end

	local encode

	local function key_text(k): string
		if type(k) == "number" then
			return number_text(k, false)
		elseif type(k) == "string" then
			return json_text(k)
		end
		-- An option: its state's name and its path.
		return '{"state": ' .. json_text(k.state) .. ', "option": ' .. json_text(k.path) .. "}"
	end

	function encode(x, kind, out)
		if x == nil or x == V.NONE or V.gone(x) then
			table.insert(out, "null")
			return
		end
		if type(kind) == "string" then
			if kind == "int" then
				table.insert(out, number_text(x, false))
			elseif kind == "float" then
				table.insert(out, number_text(x, true))
			elseif kind == "bigInt" then
				table.insert(out, json_text(V.big_text(x)))
			elseif kind == "bool" then
				table.insert(out, tostring(x))
			elseif kind == "string" then
				table.insert(out, json_text(x))
			elseif kind == "key" then
				table.insert(out, key_text(x))
			elseif kind == "Vector2" then
				table.insert(out, "[" .. number_text(x.x, true) .. ", " .. number_text(x.y, true) .. "]")
			elseif kind == "Vector3" or kind == "Rotation" then
				table.insert(
					out,
					"["
						.. number_text(x.x, true)
						.. ", "
						.. number_text(x.y, true)
						.. ", "
						.. number_text(x.z, true)
						.. "]"
				)
			elseif kind == "Colour" then
				table.insert(
					out,
					"["
						.. number_text(x.r, true)
						.. ", "
						.. number_text(x.g, true)
						.. ", "
						.. number_text(x.b, true)
						.. ", "
						.. number_text(x.a, true)
						.. "]"
				)
			else
				stop("This value can't be saved: only numbers, text, true and false, vectors, rotations, colours, options, data blocks, and arrays and grids of them can.")
			end
		elseif kind.state then
			table.insert(out, json_text(x.path))
		elseif kind.data then
			local shape = getmetatable(x)
			local kinds = shape_kinds(shape)
			table.insert(out, "{")
			for i, k in shape.keys do
				if i > 1 then
					table.insert(out, ", ")
				end
				table.insert(out, json_text(shape.names[i]) .. ": ")
				encode(x[k], kinds[i], out)
			end
			table.insert(out, "}")
		elseif kind.array then
			local keys, items = {}, {}
			local in_order = true
			local count = 0
			for k, v in V.each(x) do
				count += 1
				keys[count] = k
				items[count] = v
				if k ~= count - 1 then
					in_order = false
				end
			end
			if not in_order then
				table.insert(out, '{"keys": [')
				for i, k in keys do
					if i > 1 then
						table.insert(out, ", ")
					end
					table.insert(out, key_text(k))
				end
				table.insert(out, '], "items": ')
			end
			table.insert(out, "[")
			for i = 1, count do
				if i > 1 then
					table.insert(out, ", ")
				end
				encode(items[i], kind.array, out)
			end
			table.insert(out, "]")
			if not in_order then
				table.insert(out, "}")
			end
		elseif kind.grid then
			table.insert(out, '{"width": ' .. x.w .. ', "height": ' .. x.h .. ', "squares": [')
			for i = 1, x.w * x.h do
				if i > 1 then
					table.insert(out, ", ")
				end
				encode(x.cells[i], kind.grid, out)
			end
			table.insert(out, "]}")
		else
			stop("Veer doesn't know how to save this value, which is a bug in Veer.")
		end
	end

	-------------------------------------------------------------------------------------------
	-- Reading JSON. Anything that isn't JSON gives nothing back, never a stop: a save file
	-- can be changed or broken outside the game.

	local JNULL = {}
	local LIST = {}
	local OBJECT = {}

	local function parse(text: string)
		local at = 1
		local function space()
			at = string.find(text, "[^ \t\r\n]", at) or (#text + 1)
		end
		local value
		local function str(): string?
			-- `at` is on the opening quote.
			local parts = {}
			local i = at + 1
			while true do
				local c = string.sub(text, i, i)
				if c == "" then
					return nil
				elseif c == '"' then
					at = i + 1
					return table.concat(parts)
				elseif c == "\\" then
					local e = string.sub(text, i + 1, i + 1)
					local plain = ({ ['"'] = '"', ["\\"] = "\\", ["/"] = "/", b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" })[e]
					if plain then
						table.insert(parts, plain)
						i += 2
					elseif e == "u" then
						local hex = string.sub(text, i + 2, i + 5)
						local code = if string.match(hex, "^%x%x%x%x$") then tonumber(hex, 16) else nil
						if code == nil or (code >= 0xD800 and code <= 0xDFFF) then
							return nil
						end
						table.insert(parts, utf8.char(code))
						i += 6
					else
						return nil
					end
				elseif string.byte(c) < 32 then
					return nil
				else
					table.insert(parts, c)
					i += 1
				end
			end
		end
		function value()
			space()
			local c = string.sub(text, at, at)
			if c == "{" then
				at += 1
				local map = {}
				space()
				if string.sub(text, at, at) == "}" then
					at += 1
					return setmetatable({ map = map }, OBJECT)
				end
				while true do
					space()
					if string.sub(text, at, at) ~= '"' then
						return nil
					end
					local k = str()
					if k == nil or map[k] ~= nil then
						return nil
					end
					space()
					if string.sub(text, at, at) ~= ":" then
						return nil
					end
					at += 1
					local v = value()
					if v == nil then
						return nil
					end
					map[k] = v
					space()
					local next = string.sub(text, at, at)
					at += 1
					if next == "}" then
						return setmetatable({ map = map }, OBJECT)
					elseif next ~= "," then
						return nil
					end
				end
			elseif c == "[" then
				at += 1
				local list = {}
				space()
				if string.sub(text, at, at) == "]" then
					at += 1
					return setmetatable(list, LIST)
				end
				while true do
					local v = value()
					if v == nil then
						return nil
					end
					table.insert(list, v)
					space()
					local next = string.sub(text, at, at)
					at += 1
					if next == "]" then
						return setmetatable(list, LIST)
					elseif next ~= "," then
						return nil
					end
				end
			elseif c == '"' then
				return str()
			elseif string.sub(text, at, at + 3) == "true" then
				at += 4
				return true
			elseif string.sub(text, at, at + 4) == "false" then
				at += 5
				return false
			elseif string.sub(text, at, at + 3) == "null" then
				at += 4
				return JNULL
			end
			local number = string.match(text, "^-?%d+%.?%d*[eE]?[-+]?%d*", at)
			if number == nil then
				return nil
			end
			at += #number
			return tonumber(number)
		end
		local v = value()
		space()
		if at <= #text then
			return nil
		end
		return v
	end

	-------------------------------------------------------------------------------------------
	-- Fitting what was read to the kind it's read as. Each gives false when it doesn't fit.

	local MOST = 9007199254740991

	local function whole(j): boolean
		return type(j) == "number" and j == math.floor(j) and math.abs(j) <= MOST
	end

	local function numbers(j, count: number): boolean
		if getmetatable(j) ~= LIST or #j ~= count then
			return false
		end
		for _, n in j do
			if type(n) ~= "number" then
				return false
			end
		end
		return true
	end

	local function read_key(j)
		if whole(j) or type(j) == "string" then
			return true, j
		end
		if getmetatable(j) == OBJECT then
			local state = V.states[j.map.state]
			local path = j.map.option
			if state and type(path) == "string" and type(state[path]) == "table" and not state[path].group then
				return true, state[path]
			end
		end
		return false
	end

	local fit

	function fit(j, kind)
		if j == JNULL then
			return true, nil
		end
		if type(kind) == "string" then
			if kind == "int" then
				return whole(j), j
			elseif kind == "float" then
				return type(j) == "number", j
			elseif kind == "bigInt" then
				if type(j) ~= "string" then
					return false
				end
				local minus, digits = string.match(j, "^(%-?)(%d+)$")
				if digits == nil then
					return false
				end
				local big = V.big_written(digits)
				if minus == "-" then
					big = V.big_negative(big)
				end
				return true, big
			elseif kind == "bool" then
				return type(j) == "boolean", j
			elseif kind == "string" then
				return type(j) == "string", j
			elseif kind == "key" then
				return read_key(j)
			elseif kind == "Vector2" then
				if not numbers(j, 2) then
					return false
				end
				return true, V.v2(j[1], j[2])
			elseif kind == "Vector3" or kind == "Rotation" then
				if not numbers(j, 3) then
					return false
				end
				if kind == "Rotation" then
					return true, V.rot(j[1], j[2], j[3])
				end
				return true, V.v3(j[1], j[2], j[3])
			elseif kind == "Colour" then
				if not numbers(j, 4) then
					return false
				end
				for _, n in j do
					if n < 0 or n > 1 then
						return false
					end
				end
				return true, V.colour(j[1], j[2], j[3], j[4])
			end
			return false
		elseif kind.state then
			if type(j) ~= "string" then
				return false
			end
			local option = kind.state[j]
			return type(option) == "table" and not option.group, option
		elseif kind.data then
			if getmetatable(j) ~= OBJECT then
				return false
			end
			local shape = kind.data
			local kinds = shape_kinds(shape)
			local made = {}
			local seen = 0
			for i, k in shape.keys do
				local part = j.map[shape.names[i]]
				if part == nil then
					return false
				end
				seen += 1
				local ok, v = fit(part, kinds[i])
				if not ok then
					return false
				end
				made[k] = v
			end
			for _ in j.map do
				seen -= 1
			end
			if seen ~= 0 then
				return false -- values this data block doesn't have
			end
			return true, setmetatable(made, shape)
		elseif kind.array then
			local keys, items = nil, j
			if getmetatable(j) == OBJECT then
				local count = 0
				for _ in j.map do
					count += 1
				end
				keys, items = j.map.keys, j.map.items
				if count ~= 2 or getmetatable(keys) ~= LIST or getmetatable(items) ~= LIST or #keys ~= #items then
					return false
				end
			elseif getmetatable(j) ~= LIST then
				return false
			end
			local pairs = table.create(#items * 2)
			local used = {}
			for i, item in items do
				local k = i - 1
				if keys then
					local ok, key = read_key(keys[i])
					if not ok or used[key] then
						return false
					end
					used[key] = true
					k = key
				end
				local ok, v = fit(item, kind.array)
				if not ok then
					return false
				end
				pairs[#pairs + 1] = k
				pairs[#pairs + 1] = V.keep(v)
			end
			return true, V.map(pairs, kind.tag)
		elseif kind.grid then
			if getmetatable(j) ~= OBJECT then
				return false
			end
			local w, h, squares = j.map.width, j.map.height, j.map.squares
			if not (whole(w) and whole(h) and w >= 0 and h >= 0) or getmetatable(squares) ~= LIST or #squares ~= w * h then
				return false
			end
			local g = V.grid(w, h, nil, kind.tag)
			for i, square in squares do
				local ok, v = fit(square, kind.grid)
				if not ok then
					return false
				end
				g.cells[i] = V.keep(v)
			end
			return true, g
		end
		return false
	end

	-------------------------------------------------------------------------------------------
	-- Save.write, Save.read, Save.has, Save.delete

	function V.save_write(name: string, value, kind)
		local file = check_name(name)
		local out = { '{"veer": 1, "value": ' }
		encode(value, kind, out)
		table.insert(out, "}\n")
		local problem = the_store().write(file, table.concat(out))
		if problem then
			stop('The save "' .. name .. '" couldn\'t be written: ' .. problem)
		end
	end

	function V.save_read(name: string, kind)
		local file = check_name(name)
		local text = the_store().read(file)
		if text == nil then
			return nil
		end
		-- A broken file (even one nested too deep to read) is no save at all.
		local read, j = pcall(parse, text)
		if not read or getmetatable(j) ~= OBJECT or j.map.veer ~= 1 or j.map.value == nil then
			return nil
		end
		local ok, value = fit(j.map.value, kind)
		if not ok then
			return nil
		end
		return value
	end

	function V.save_has(name: string): boolean
		return the_store().has(check_name(name))
	end

	function V.save_delete(name: string)
		local file = check_name(name)
		local problem = the_store().delete(file)
		if problem then
			stop('The save "' .. name .. '" couldn\'t be deleted: ' .. problem)
		end
	end
end
