---------------------------------------------------------------------------------------------
-- Where Veer meets the engine (RULEBOOK section 18): a module's `entity`, and `Input`.
--
-- An engine gives the runtime its calls as a fifth value, `engine`: a table with
-- `exists(id)`, `position(id)` (two numbers) and `set_position(id, x, y)`, `rotation(id)` and
-- `set_rotation(id, radians)` (anticlockwise), `scale(id)` and `set_scale(id, size)`,
-- `flipped(id)` and `set_flipped(id, mirrored)`, and for the game's actions, by name,
-- `pressed(name)`, `held(name)`, `released(name)` and `axis(name)` (two numbers). An entity is
-- known by its number, `id`. Without an engine (`veer run`), no module is on an entity and no
-- action is ever down.
--
-- The engine puts a module on an entity with `V.attach("Walker", id)`: a new Walker is made
-- with `entity` filled in, so its `init` can use it already.

-- An entity, as Veer code sees it: a table standing for the engine's entity, whose parts are
-- read from and written to the engine as they're used. The same entity is always the same
-- table, so `==` asks whether it's the very same one.
local entity_ids = setmetatable({}, { __mode = "k" })
local entity_meta = { __shown = "entity" }
local entity_of = setmetatable({}, { __mode = "v" })

local function gone_message(): string
	return "This module's entity has been removed from the game, so its parts can't be read. Ask first: `is entity != nothing? then { … }`."
end

entity_meta.__index = function(e, key)
	local id = entity_ids[e]
	if key == "__gone" then
		return not engine.exists(id)
	elseif key == "v_position" then
		local x, y = engine.position(id)
		if x == nil then
			stop(gone_message())
		end
		return V.v2(x, y)
	elseif key == "v_turn" then
		local turn = engine.rotation(id)
		if turn == nil then
			stop(gone_message())
		end
		return math.deg(turn)
	elseif key == "v_size" then
		local size = engine.scale(id)
		if size == nil then
			stop(gone_message())
		end
		return size
	elseif key == "v_mirrored" then
		local mirrored = engine.flipped(id)
		if mirrored == nil then
			stop(gone_message())
		end
		return mirrored
	end
	return nil
end

entity_meta.__newindex = function(e, key, value)
	local id = entity_ids[e]
	if key == "v_position" then
		engine.set_position(id, value.x, value.y)
	elseif key == "v_turn" then
		engine.set_rotation(id, math.rad(value))
	elseif key == "v_size" then
		engine.set_scale(id, value)
	elseif key == "v_mirrored" then
		engine.set_flipped(id, value)
	end
end

-- The entity numbered `id`, as Veer code sees it.
function V.entity(id: number)
	local e = entity_of[id]
	if e == nil then
		e = setmetatable({}, entity_meta)
		entity_ids[e] = id
		entity_of[id] = e
	end
	return e
end

-- Puts a new module of the template named `name` on entity `id`: it's made with `entity`
-- filled in, then joins the game like any other.
function V.attach(name: string, id: number)
	local modules = V.modules or {}
	local module = modules[name]
	if module == nil then
		for _, m in modules do
			if m.__shown == name then
				module = m
				break
			end
		end
	end
	if module == nil then
		error(
			"There's no module called `"
				.. name
				.. "` to put on an entity. Check its name, or write it: `module "
				.. name
				.. " { update { entity.position +: [1, 0] * delta; } }`.",
			0
		)
	end
	if rawget(module, "__one") then
		error(
			"`"
				.. name
				.. "` is one of a kind, so it can't be put on an entity: a module put on entities is a template, and a module is one when its code uses `entity` (or something makes one with `new`). Use `entity` in it, like `entity.position +: [1, 0] * delta;`.",
			0
		)
	end
	V.begin(function()
		V.new(module, "v_entity", V.entity(id))
	end)
end

-- `Input.isPressed(Action.Jump)`, `Input.isHeld(…)` and `Input.isReleased(…)`: `how` is
-- "pressed", "held" or "released".
function V.input(how: string, action): boolean
	if engine == nil then
		return false
	end
	return engine[how](action.path) == true
end

-- `Input.axis(Action.Move)`: each part from -1 to 1.
function V.input_axis(action)
	if engine == nil then
		return V.v2(0, 0)
	end
	local x, y = engine.axis(action.path)
	return V.v2(x or 0, y or 0)
end
