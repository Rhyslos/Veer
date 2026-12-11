---------------------------------------------------------------------------------------------
-- Events and links.
--
-- `send` puts an event in a queue. It's heard right after the code that sent it finishes: at
-- the end of the method that sent it, when the task that sent it waits or ends, or (at the top
-- of the file) right after its own line. Hearing it runs every method linked to it, in the
-- order they were linked; a linked `async` method runs alongside.
--
-- A module's last words: when a module is destroyed, the events still waiting that it sent, or
-- that carry it, are heard first, while it's still whole (`V.last_words`, from `V.destroy`).

do
	-- A module's links are in its `__events` (event name → list); game-wide ones in `wide`. Each
	-- link is { target, method, async }: `target` is the module whose method it is (then
	-- `method` is the method's key), or nothing for a method at the top of the file (then
	-- `method` is the method). A link to a destroyed module is skipped, and tidied away.

	local wide = {}
	INSIDE.wide = wide

	local function links(source, name: string, make: boolean)
		local by
		if source == nil then
			by = wide
		else
			by = rawget(source, "__events")
			if by == nil then
				if not make then
					return nil
				end
				by = {}
				rawset(source, "__events", by)
			end
		end
		local list = by[name]
		if list == nil and make then
			list = { tidied = 8 }
			by[name] = list
		end
		return list
	end

	-- Takes out links to destroyed modules, whenever a list has doubled since last time.
	local function tidy(list)
		if #list < 2 * list.tidied then
			return
		end
		local kept = {}
		for i = 1, #list do
			local link = list[i]
			if link.target == nil or not V.gone(link.target) then
				table.insert(kept, link)
			end
		end
		table.clear(list)
		table.move(kept, 1, #kept, 1, list)
		list.tidied = math.max(#list, 8)
	end

	-- `link front.Opened: alarm.ring;`. Linking the same two again changes nothing.
	function V.link(source, name: string, target, method, async: boolean)
		local list = links(source, name, true)
		for i = 1, #list do
			local link = list[i]
			if link.target == target and link.method == method then
				return
			end
		end
		table.insert(list, { target = target, method = method, async = async })
		tidy(list)
	end

	-- `unlink front.Opened: alarm.ring;`. A link that isn't there changes nothing.
	function V.unlink(source, name: string, target, method)
		local list = links(source, name, false)
		if list == nil then
			return
		end
		for i = 1, #list do
			local link = list[i]
			if link.target == target and link.method == method then
				link.cut = true
				table.remove(list, i)
				return
			end
		end
	end

	-- `send Opened();` in a module, or `send Paused();` for a game-wide event (`source` nothing).
	function V.send(source, name: string, ...)
		table.insert(W.queue, { source = source, name = name, values = table.pack(...) })
	end

	-- What's left in the queue where an event was heard early, as a module's last words: the
	-- queue keeps its length, so every mark into it still points where it did.
	local HEARD = table.freeze({})

	-- Everyone linked to an event hears it, in the order they were linked.
	local function hear(event)
		local source = event.source
		if source ~= nil and V.gone(source) then
			return -- its links went with it
		end
		local list = links(source, event.name, false)
		if list == nil then
			return
		end
		local values = event.values
		for _, link in table.move(list, 1, #list, 1, {}) do
			local target = link.target
			if link.cut or (target ~= nil and V.gone(target)) then
				continue
			end
			local scope = if target then W.module_scope(target) else W.game
			if link.async then
				W.go_in(scope, target, link.method, table.unpack(values, 1, values.n))
			elseif target then
				W.piece(target, scope, target[link.method], target, table.unpack(values, 1, values.n))
			else
				W.piece(nil, scope, link.method, table.unpack(values, 1, values.n))
			end
		end
	end

	-- Hears every event sent since `mark`, oldest first. Events sent while they're heard (by
	-- the linked methods) join the end of the same queue, so every event is heard in the order
	-- it was sent.
	local hearing = false
	function W.deliver(mark: number)
		-- Nothing sent since `mark` is the usual case: then there's nothing to do.
		if hearing or #W.queue <= mark then
			return
		end
		hearing = true
		local queue = W.queue
		local ok, err = pcall(function()
			while #queue > mark do
				local event = table.remove(queue, mark + 1)
				if event ~= HEARD then
					hear(event)
				end
			end
		end)
		hearing = false
		if not ok then
			error(err, 0)
		end
	end

	-- Whether a waiting event was sent by one of `going`, or carries one of them as a value.
	local function involves(event, going): boolean
		if event == HEARD then
			return false
		end
		local source = event.source
		if source ~= nil and going[source] then
			return true
		end
		local values = event.values
		for i = 1, values.n do
			local v = values[i]
			if type(v) == "table" and going[v] then
				return true
			end
		end
		return false
	end

	-- A module being destroyed and its parts, and theirs, as a set.
	local function going_with_parts(thing, going)
		going[thing] = true
		local parts = rawget(thing, "__parts")
		if parts then
			for _, part in parts do
				if not V.gone(part) then
					going_with_parts(part, going)
				end
			end
		end
		return going
	end

	-- `thing` is being destroyed: every event still waiting that it (or one of its parts)
	-- sent, or that carries one of them, is heard now, in the order sent, while they're still
	-- whole, so a listener gets the module as it was when the event was sent. With `ending`
	-- (`destroy self;`), every event after that place in the queue is heard too, being sent by
	-- the code that ends here. Other events wait for their usual time. Events the listeners
	-- send that involve them are heard too, being sent before the module went.
	function V.last_words(thing, ending: number?)
		local queue = W.queue
		if #queue == 0 then
			return
		end
		local going = going_with_parts(thing, {})
		local from = ending or math.huge
		local i = 1
		while i <= #queue do
			local event = queue[i]
			if event ~= HEARD and (i > from or involves(event, going)) then
				queue[i] = HEARD
				hear(event)
			end
			i += 1
		end
	end

	-- A method that sends events marks where its own start (`V.mark()`), and has them heard
	-- as it ends (`V.deliver(mark)`).
	function V.mark(): number
		return #W.queue
	end
	V.deliver = W.deliver
end
