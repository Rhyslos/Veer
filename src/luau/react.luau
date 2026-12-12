---------------------------------------------------------------------------------------------
-- Modules reacting over time: `update`, `enter` and `exit`, a module's state changing, links
-- written in a module, and what a module made or destroyed starts and stops.
--
-- A module's blocks are kept with its methods, by name: `M["update:Battle.Melee"]`,
-- `M["update:"]` for `update { }`, `M["enter:Fighting"]` and `M["exit:Fighting"]`, so a
-- module built on another with `like` finds the other's after its own. `M.__linking(self)`
-- makes the links written in the module.
--
-- `__path` on a module is the list of options it has entered, outermost first, so `exit`
-- runs only for options whose `enter` ran. `__since` is the game's clock when its state last
-- changed (or when it was made), for `stateTime`, and `v_stateOrigin` the option it was in
-- before (`stateOrigin`), set as the state changes, before any `exit` or `enter` runs. Each option it's in has a scope (`__in`), which
-- holds what was started in that option's code, stopped when the module leaves it.

do
	-- The options `option` is in, outermost first, ending with itself.
	-- Worked out once for each option, as an option's place never changes; only read.
	local chains = setmetatable({}, { __mode = "k" })
	local NO_OPTION = {}
	local function options(option)
		local out = chains[option or NO_OPTION]
		if out ~= nil then
			return out
		end
		out = {}
		local at = option
		while at ~= nil do
			table.insert(out, 1, at)
			at = at.outer
		end
		chains[option or NO_OPTION] = out
		return out
	end

	-- The scope of an option the module is in.
	@native local function option_scope(m, path: string)
		local inside = rawget(m, "__in")
		if inside == nil then
			inside = {}
			rawset(m, "__in", inside)
		end
		local s = inside[path]
		if s == nil then
			s = W.scope()
			inside[path] = s
			W.adopt(W.module_scope(m), s)
		end
		return s
	end
	W.option_scope = option_scope

	-- Whether a module has any `update` blocks, its own or from the modules it's built on.
	local function updates(module): boolean
		local found = rawget(module, "__updates")
		if found == nil then
			found = false
			local at = module
			while at ~= nil do
				for key in at do
					if type(key) == "string" and string.sub(key, 1, 7) == "update:" then
						found = true
					end
				end
				at = rawget(at, "__parent")
			end
			rawset(module, "__updates", found)
		end
		return found
	end
	INSIDE.has_updates = updates

	-- The `update` that runs for a module now, and the option it's written for: the most
	-- precise one for its state's option, or `update { }`.
	local NONE = {}
	W.no_option = NONE -- the key `__found` keeps `update { }` under, for the frame loop
	@native function W.update_for(m)
		local module = getmetatable(m)
		local option = rawget(m, "v_state")
		local cache = rawget(module, "__found")
		if cache == nil then
			cache = {}
			rawset(module, "__found", cache)
		end
		local found = cache[option or NONE]
		if found == nil then
			found = { false }
			local at = option
			while at ~= nil do
				local f = module["update:" .. at.path]
				if f then
					found = { f, at.path }
					break
				end
				at = at.outer
			end
			if not found[1] and module["update:"] then
				found = { module["update:"] }
			end
			cache[option or NONE] = found
		end
		return found[1], found[2]
	end

	-- Where an `update` for `path` (or `update { }`) belongs.
	function W.update_scope(m, path: string?)
		if path then
			return option_scope(m, path)
		end
		return W.module_scope(m)
	end

	-- Brings the options a module has entered in line with its state: `exit` for each option
	-- it leaves, innermost first, then `enter` for each it comes into, outermost first. Each
	-- runs alongside, as a task of its own. If one of them changes the state again, that change
	-- takes over from here.
	@native local function move(m)
		local changes = (rawget(m, "__changes") or 0) + 1
		rawset(m, "__changes", changes)
		local module = getmetatable(m)
		local entered = rawget(m, "__path")
		if entered == nil then
			entered = {}
			rawset(m, "__path", entered)
		end
		local target = options(rawget(m, "v_state"))
		local keep = 0
		while entered[keep + 1] ~= nil and entered[keep + 1] == target[keep + 1] do
			keep += 1
		end
		for i = #entered, keep + 1, -1 do
			local option = entered[i]
			entered[i] = nil
			local inside = rawget(m, "__in")
			local s = inside and inside[option.path]
			if s then
				inside[option.path] = nil
				W.stop(s)
			end
			local exit = module["exit:" .. option.path]
			if exit then
				local outer = if i > 1 then option_scope(m, entered[i - 1].path) else W.module_scope(m)
				W.start(outer, m, exit, m)
			end
			if V.gone(m) or rawget(m, "__changes") ~= changes then
				return
			end
		end
		for i = keep + 1, #target do
			local option = target[i]
			entered[i] = option
			local enter = module["enter:" .. option.path]
			if enter then
				W.start(option_scope(m, option.path), m, enter, m)
			end
			if V.gone(m) or rawget(m, "__changes") ~= changes then
				return
			end
		end
	end
	INSIDE.move = move

	-- `state: Phase.Fighting;` inside one of the module's own methods. While a module is being
	-- destroyed (its `exit` blocks running), its state doesn't change: it's leaving for good.
	@native function V.set_state(m, option)
		if rawget(m, "v_state") == option or rawget(m, "__destroying") then
			return
		end
		-- In `init`, before it has joined the game: it starts in that option instead, which
		-- isn't a change, so it has no `stateOrigin` yet.
		if not rawget(m, "__made") then
			rawset(m, "v_state", option)
			return
		end
		rawset(m, "v_stateOrigin", rawget(m, "v_state"))
		rawset(m, "v_state", option)
		rawset(m, "__since", W.now)
		move(m)
		W.check()
	end

	-- A module has just been made, its fields set: the links written in it are made, it joins
	-- the frame loop if it has `update` blocks, and `enter` runs for the option it starts in.
	-- `quiet` when it's read from a save (saves.luau): it's put in the option it's in without
	-- `enter` running, as `V.load_state` does.
	function V.made(m, quiet)
		rawset(m, "__made", true)
		rawset(m, "__since", W.now)
		local module = getmetatable(m)
		local function linking(at)
			local parent = rawget(at, "__parent")
			if parent then
				linking(parent)
			end
			local f = rawget(at, "__linking")
			if f then
				f(m)
			end
		end
		linking(module)
		if updates(module) then
			table.insert(W.updaters, m)
		end
		if rawget(m, "v_state") ~= nil then
			if quiet then
				V.load_state(m, rawget(m, "v_state"))
			else
				move(m)
			end
		end
	end

	-- A host loading a save (host.luau): the module is put in `option` quietly, as if it had
	-- been in it all along, so no `exit` or `enter` runs. What the options it leaves had started
	-- stops, as when it leaves them any other way; `stateTime` counts from now, and
	-- `stateOrigin` stays as it was.
	function V.load_state(m, option)
		rawset(m, "__changes", (rawget(m, "__changes") or 0) + 1)
		local entered = rawget(m, "__path")
		if entered == nil then
			entered = {}
			rawset(m, "__path", entered)
		end
		local target = options(option)
		local keep = 0
		while entered[keep + 1] ~= nil and entered[keep + 1] == target[keep + 1] do
			keep += 1
		end
		for i = #entered, keep + 1, -1 do
			local inside = rawget(m, "__in")
			local s = inside and inside[entered[i].path]
			if s then
				inside[entered[i].path] = nil
				W.stop(s)
			end
			entered[i] = nil
		end
		for i = keep + 1, #target do
			entered[i] = target[i]
		end
		rawset(m, "v_state", option)
		rawset(m, "__since", W.now)
	end

	-- `stateTime`: how many seconds a module has been in its option, by the game's clock.
	function V.state_time(m): number
		return W.now - (rawget(m, "__since") or W.now)
	end

	-- A module is being destroyed: `exit` runs for each option it's in, the innermost first,
	-- each up to its first wait (its waiting code stops when the module is gone).
	function V.leave_all(m)
		local entered = rawget(m, "__path")
		if entered == nil then
			return
		end
		local module = getmetatable(m)
		for i = #entered, 1, -1 do
			local option = entered[i]
			entered[i] = nil
			local inside = rawget(m, "__in")
			local s = inside and inside[option.path]
			if s then
				inside[option.path] = nil
				W.stop(s)
			end
			local exit = module["exit:" .. option.path]
			if exit then
				local outer = if i > 1 then option_scope(m, entered[i - 1].path) else W.module_scope(m)
				W.start(outer, m, exit, m)
			end
			if V.gone(m) then
				return
			end
		end
	end

	-- A module is being destroyed, after its `exit` blocks: all its work stops (what it
	-- started, its timers and tweens, what was started in its options, and its `exit` blocks'
	-- waiting code).
	function V.unmade(m)
		local s = rawget(m, "__scope")
		if s then
			W.stop(s)
		end
	end
end
