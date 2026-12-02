---------------------------------------------------------------------------------------------
-- What a host uses (RULEBOOK section 18). A host, such as a game engine, gives a program its
-- library (a Veer file, read like any other) and fields every module gets (`entity`, say).
--
-- Before running the program, the host may set `V.hosted`: modules of its library by name,
-- each a table of methods by name, which take the place of the methods written in the library
-- (often just stand-ins, for running outside the host). Each is called with the module and
-- the values given, as Veer gives them: a state's option is a table whose `path` names it
-- ("Jump"), a vector a table with `x` and `y` (made with `V.v2(x, y)`).
--
-- It puts a module on one of its things with `V.attach(name, fields)`: a new module of the
-- template `name`, its host's fields given in `fields` ({ entity = … }) before its `init`
-- runs.

function V.fill_hosted(modules)
	local hosted = V.hosted
	if hosted == nil then
		return
	end
	for name, methods in hosted do
		local module = modules[name]
		if module == nil then
			for _, m in modules do
				if m.__shown == name then
					module = m
					break
				end
			end
		end
		if module ~= nil then
			for method, f in methods do
				module["v_" .. method] = f
			end
		end
	end
end

-- The template called `name`: by its inside name or as written.
local function template(name: string)
	local modules = V.modules or {}
	local module = modules[name]
	if module == nil then
		for _, m in modules do
			if m.__shown == name then
				return m
			end
		end
	end
	return module
end

function V.attach(name: string, fields)
	local module = template(name)
	if module == nil then
		error("There's no module called `" .. name .. "` to put on this.", 0)
	end
	if rawget(module, "__one") then
		error(
			"`"
				.. name
				.. "` is one of a kind, so it can't be put on this: a module the host puts on its things is a template, and a module is one when its own code uses a field the host gives it (or something makes one with `new`).",
			0
		)
	end
	local given = {}
	for field, value in fields or {} do
		table.insert(given, "v_" .. field)
		table.insert(given, value)
	end
	local made = nil
	V.begin(function()
		made = V.new(module, table.unpack(given))
	end)
	return made
end
