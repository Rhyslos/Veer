---------------------------------------------------------------------------------------------
-- Game maths: vectors, rotations, colours, Maths and Random.
--
-- Vectors, rotations and colours are values, like numbers: none is ever changed once made.
-- `at.y: 0;` makes a new vector with that part changed, and gives it to `at`.

local vector2_meta = { __veer = "Vector2", word = "Vector2" }
local vector3_meta = { __veer = "Vector3", word = "Vector3" }
local rotation_meta = { __veer = "Rotation", word = "Rotation" }
local colour_meta = { __veer = "Colour", word = "Colour" }

function V.v2(x: number, y: number)
	return setmetatable({ x = x, y = y }, vector2_meta)
end

function V.v3(x: number, y: number, z: number)
	return setmetatable({ x = x, y = y, z = z }, vector3_meta)
end

local function is3(v): boolean
	return getmetatable(v) == vector3_meta
end

local function make(like, x: number, y: number, z: number?)
	if is3(like) then
		return V.v3(x, y, z :: number)
	end
	return V.v2(x, y)
end

function V.vadd(a, b)
	return make(a, a.x + b.x, a.y + b.y, if is3(a) then a.z + b.z else nil)
end

function V.vsub(a, b)
	return make(a, a.x - b.x, a.y - b.y, if is3(a) then a.z - b.z else nil)
end

function V.vmul(v, n: number)
	return make(v, v.x * n, v.y * n, if is3(v) then v.z * n else nil)
end

function V.vdiv(v, n: number, message: string)
	if n == 0 then
		stop(message)
	end
	return V.vmul(v, 1 / n)
end

function V.vneg(v)
	return V.vmul(v, -1)
end

-- at.y: 0; gives a new vector with part `part` changed. The writer has made sure `v` isn't
-- nothing.
function V.with(v, part: string, value: number)
	local x, y, z = v.x, v.y, v.z
	if part == "x" then
		x = value
	elseif part == "y" then
		y = value
	else
		z = value
	end
	return make(v, x, y, z)
end

function V.dot(a, b): number
	return a.x * b.x + a.y * b.y + (if is3(a) then a.z * b.z else 0)
end

function V.length(v): number
	return math.sqrt(V.dot(v, v))
end

-- The same direction, length 1. A vector of length 0 has no direction, and stays as it is.
function V.normalized(v)
	local length = V.length(v)
	if length == 0 then
		return v
	end
	return V.vmul(v, 1 / length)
end

function V.distance(a, b): number
	return V.length(V.vsub(a, b))
end

function V.cross(a, b)
	return V.v3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
end

function V.vlerp(a, b, t: number)
	return V.vadd(a, V.vmul(V.vsub(b, a), t))
end

-- `at` moved towards `target` by at most `step`, never past it.
function V.vmove(at, target, step: number)
	local gap = V.vsub(target, at)
	local length = V.length(gap)
	if length <= step or length == 0 then
		return target
	end
	return V.vadd(at, V.vmul(gap, step / length))
end

-- The angle between two directions, in degrees: 0 when either has no length.
function V.angle(a, b): number
	local lengths = V.length(a) * V.length(b)
	if lengths == 0 then
		return 0
	end
	return math.deg(math.acos(math.clamp(V.dot(a, b) / lengths, -1, 1)))
end

---------------------------------------------------------------------------------------------
-- Rotations, written in degrees around x, y and z, and turned in the order z, x, then y, as
-- game engines usually do. Each also keeps itself as a quaternion, the safer form that never
-- gets stuck, for the engine and for sliding between rotations later.

function V.rot(x: number, y: number, z: number)
	local hx, hy, hz = math.rad(x) / 2, math.rad(y) / 2, math.rad(z) / 2
	local cx, sx = math.cos(hx), math.sin(hx)
	local cy, sy = math.cos(hy), math.sin(hy)
	local cz, sz = math.cos(hz), math.sin(hz)
	-- y, then x, then z, read from the outside in: z is turned first.
	return setmetatable({
		x = x,
		y = y,
		z = z,
		qw = cy * cx * cz + sy * sx * sz,
		qx = cy * sx * cz + sy * cx * sz,
		qy = sy * cx * cz - cy * sx * sz,
		qz = cy * cx * sz - sy * sx * cz,
	}, rotation_meta)
end

-- The rotation a quaternion turns by, in degrees (z, then x, then y, as V.rot makes them).
local function from_quaternion(w: number, x: number, y: number, z: number)
	local m12 = 2 * (y * z - w * x)
	local pitch, yaw, roll
	if math.abs(m12) < 0.9999999 then
		pitch = math.asin(-m12)
		yaw = math.atan2(2 * (x * z + w * y), 1 - 2 * (x * x + y * y))
		roll = math.atan2(2 * (x * y + w * z), 1 - 2 * (x * x + z * z))
	else
		pitch = math.asin(math.clamp(-m12, -1, 1))
		yaw = math.atan2(-2 * (x * z - w * y), 1 - 2 * (y * y + z * z))
		roll = 0
	end
	-- Tidy away a hair's breadth of difference from whole degrees, and never show -0.
	local function tidy(r: number): number
		local d = math.deg(r)
		local whole = math.round(d)
		if math.abs(d - whole) < 1e-9 then
			d = whole
		end
		return d + 0
	end
	return V.rot(tidy(pitch), tidy(yaw), tidy(roll))
end

-- A rotation `along` of the way from `a` to `b` (0 to 1), turning the short way round.
function V.rot_between(a, b, along: number)
	local aw, ax, ay, az = a.qw, a.qx, a.qy, a.qz
	local bw, bx, by, bz = b.qw, b.qx, b.qy, b.qz
	local d = aw * bw + ax * bx + ay * by + az * bz
	if d < 0 then
		-- The same turn, written the other way: going to it is the shorter way round.
		bw, bx, by, bz, d = -bw, -bx, -by, -bz, -d
	end
	local s, t
	if d > 0.9995 then
		s, t = 1 - along, along
	else
		local angle = math.acos(math.clamp(d, -1, 1))
		local sin = math.sin(angle)
		s, t = math.sin((1 - along) * angle) / sin, math.sin(along * angle) / sin
	end
	local w, x, y, z = s * aw + t * bw, s * ax + t * bx, s * ay + t * by, s * az + t * bz
	local length = math.sqrt(w * w + x * x + y * y + z * z)
	return from_quaternion(w / length, x / length, y / length, z / length)
end

-- The direction a rotation faces: forward ([0, 0, 1]) turned by it.
function V.forward(r)
	local cx, sx, cy, sy = V.cos(r.x), V.sin(r.x), V.cos(r.y), V.sin(r.y)
	return V.v3(cx * sy, -sx + 0, cx * cy)
end

-- The rotation that faces from `from` towards `to`, with no roll.
function V.look_at(from, to)
	local d = V.vsub(to, from)
	local length = V.length(d)
	if length == 0 then
		return V.rot(0, 0, 0)
	end
	local pitch = -math.deg(math.asin(math.clamp(d.y / length, -1, 1)))
	local yaw = math.deg(math.atan2(d.x, d.z))
	return V.rot(pitch + 0, yaw + 0, 0)
end

-- Two rotations are the same when they turn things the same way.
local function same_rotation(a, b): boolean
	local d = a.qw * b.qw + a.qx * b.qx + a.qy * b.qy + a.qz * b.qz
	return math.abs(math.abs(d) - 1) < 1e-9
end

---------------------------------------------------------------------------------------------
-- Colours: red, green, blue and how see-through, each from 0 to 1.

function V.colour(r: number, g: number, b: number, a: number?)
	local alpha = if a == nil then 1 else a
	for _, part in { r, g, b, alpha } do
		if part < 0 or part > 1 then
			stop(
				"A colour's numbers go from 0 to 1, and one of them is "
					.. V.float_text(part)
					.. ". Keep each between 0 and 1, like `[1, 0.5, 0]`; `Maths.clamp(x, 0, 1)` helps."
			)
		end
	end
	return setmetatable({ r = r, g = g, b = b, a = alpha }, colour_meta)
end

-- A colour from its web code: "#87ceeb", or "#87ceeb80" with how see-through.
function V.hex(code: string, where: string)
	local digits = string.match(code, "^#(%x+)$")
	if digits == nil or (#digits ~= 6 and #digits ~= 8) then
		stop(
			where
				.. " is \""
				.. code
				.. "\", which isn't a colour's web code. A web code is `#` and six letters from 0 to 9 and a to f, like \"#87ceeb\", with two more for how see-through."
		)
	end
	local function part(i: number): number
		return (tonumber(string.sub(digits, i, i + 1), 16) :: number) / 255
	end
	return V.colour(part(1), part(3), part(5), if #digits == 8 then part(7) else 1)
end

---------------------------------------------------------------------------------------------
-- Maths, with angles in degrees.

function V.sqrt(x: number, message: string): number
	if x < 0 then
		stop(message)
	end
	return math.sqrt(x)
end

-- A whole number to a whole power.
function V.ipow(a: number, b: number): number
	if b < 0 then
		stop(
			"Maths.pow with two ints gives an int, and a power below 0 ("
				.. V.int_text(b)
				.. ") would give a fraction. Use a float: `Maths.pow(2.0, -1)`."
		)
	end
	return V.whole(a ^ b)
end

function V.fpow(a: number, b: number): number
	local result = a ^ b
	if result ~= result or result == math.huge or result == -math.huge then
		stop(
			"Maths.pow("
				.. V.float_text(a)
				.. ", "
				.. V.float_text(b)
				.. ") has no answer as a number. Check the numbers first: a power of a number below 0 needs a whole power."
		)
	end
	return result
end

function V.clamp(x: number, low: number, high: number): number
	if low > high then
		stop(
			"Maths.clamp keeps a value between a low and a high, and its low ("
				.. V.text(tostring(low))
				.. ") is above its high ("
				.. V.text(tostring(high))
				.. "). Give the lower one first: `Maths.clamp(x, 0, 10)`."
		)
	end
	return math.clamp(x, low, high)
end

function V.lerp(a: number, b: number, t: number): number
	return a + (b - a) * t
end

-- `now` moved towards `target` by at most `step`, never past it.
function V.move_towards(now: number, target: number, step: number): number
	if math.abs(target - now) <= step then
		return target
	end
	return now + math.sign(target - now) * step
end

-- i counted round in a circle from 0 to count - 1.
function V.wrap(i: number, count: number): number
	if count <= 0 then
		stop(
			"Maths.wrap counts round in a circle of "
				.. V.int_text(count)
				.. ", and a circle needs 1 or more. Give it a count like `Maths.wrap(i, 5)`."
		)
	end
	return i % count
end

-- Sine and cosine of an angle in degrees, exact at every quarter turn, so turning by 90
-- gives 0, not 0.0000000000000000612.
local quarter_sines = { [0] = 0, 1, 0, -1 }

function V.sin(x: number): number
	local turns = x / 90
	if turns == math.floor(turns) then
		return quarter_sines[turns % 4]
	end
	return math.sin(math.rad(x))
end

function V.cos(x: number): number
	return V.sin(x + 90)
end

function V.atan2(y: number, x: number): number
	return math.deg(math.atan2(y, x))
end

---------------------------------------------------------------------------------------------
-- Random

-- A whole number from `low` to `high`, both ends included.
function V.random_int(low: number, high: number): number
	if low > high then
		stop(
			"Random.int picks a whole number from a low to a high, and its low ("
				.. V.int_text(low)
				.. ") is above its high ("
				.. V.int_text(high)
				.. "). Give the lower one first: `Random.int(1, 6)`."
		)
	end
	return low + math.floor(math.random() * (high - low + 1))
end

function V.chance(p: number): boolean
	return math.random() < p
end

-- A direction, length 1, any way round.
function V.direction()
	local z = math.random() * 2 - 1
	local around = math.random() * 2 * math.pi
	local r = math.sqrt(1 - z * z)
	return V.v3(r * math.cos(around), r * math.sin(around), z)
end

math.randomseed(os.time() + math.floor(os.clock() * 1000000))

-- Random.seed(42): random numbers repeat from here on, the same on every computer.
function V.seed(n: number?)
	if n == nil then
		stop("The seed is nothing, so random numbers can't start from it. Give it a whole number, like `Random.seed(42);`.")
	end
	math.randomseed(n % 2147483647)
end

V.same_rotation = same_rotation
