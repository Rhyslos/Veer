//! Veer's ready-made tools, by the type they're used on, for an editor's suggestions after a
//! `.`: `scores.` offers the array tools, `Maths.` the maths tools. `T` stands for the type of
//! an array's or grid's items, and `V` for the vector's own type.

/// One ready-made tool: the type it's used on, its name, how it's written and what it does.
pub struct Tool {
    pub on: &'static str,
    pub name: &'static str,
    pub signature: &'static str,
    pub help: &'static str,
}

const fn tool(
    on: &'static str,
    name: &'static str,
    signature: &'static str,
    help: &'static str,
) -> Tool {
    Tool {
        on,
        name,
        signature,
        help,
    }
}

/// Every tool, grouped by what it's used on: `int`, `float`, `string`, `Array`, `Grid`,
/// `Vector2`, `Vector3`, `Rotation`, `Timer`, `Cooldown`, `Task`, and the tool boxes `Maths`,
/// `Random`, `Save`, `Vector3`, `Rotation`, `Grid` and `Ease` (used by name, as in
/// `Maths.sqrt(16)`; those have `"box": true` in the JSON).
#[rustfmt::skip]
pub const TOOLS: &[Tool] = &[
    // Numbers.
    tool("int", "decimals", "method string decimals(int count)", "the number as text with that many decimals: \"3.00\""),
    tool("int", "padded", "method string padded(int width)", "the number as text, filled with zeros in front: \"007\""),
    tool("float", "round", "method int round()", "the nearest whole number"),
    tool("float", "floor", "method int floor()", "the whole number below"),
    tool("float", "ceil", "method int ceil()", "the whole number above"),
    tool("float", "decimals", "method string decimals(int count)", "the number as text with that many decimals: \"3.14\""),
    // Text.
    tool("string", "count", "method int count()", "how many letters"),
    tool("string", "upper", "method string upper()", "in capitals"),
    tool("string", "lower", "method string lower()", "in small letters"),
    tool("string", "contains", "method bool contains(string part)", "whether that text is in it"),
    tool("string", "split", "method Array(string) split(string between)", "the pieces between each split"),
    tool("string", "trim", "method string trim()", "without spaces at either end"),
    tool("string", "int", "method int int()", "the text read as a whole number, or nothing"),
    tool("string", "float", "method float float()", "the text read as a number, or nothing"),
    // Arrays.
    tool("Array", "add", "method add(T value)", "adds to the end, with the next whole-number key"),
    tool("Array", "remove", "method remove(key k) or remove(T value)", "removes the item with that key (key:) or the first that is that value (value:)"),
    tool("Array", "has", "method bool has(key k) or has(T value)", "whether there's that key (key:) or that value (value:)"),
    tool("Array", "get", "method T get(key k, T fallback: nothing)", "the item with that key, or the fallback (nothing when left out) when there's none"),
    tool("Array", "count", "method int count(method bool(T item) rule)", "how many items (with a rule: how many it says yes to)"),
    tool("Array", "clear", "method clear()", "removes every item"),
    tool("Array", "find", "method Array(T) find(method bool(T item) rule)", "a new list of the items the rule says yes to"),
    tool("Array", "first", "method T first(method bool(T item) rule)", "the first item (with a rule: the first it says yes to), or nothing"),
    tool("Array", "last", "method T last()", "the last item, or nothing"),
    tool("Array", "any", "method bool any(method bool(T item) rule)", "whether any item gets a yes"),
    tool("Array", "all", "method bool all(method bool(T item) rule)", "whether every item gets a yes"),
    tool("Array", "sort", "method Array(T) sort()", "a new list from smallest to largest, or alphabetically"),
    tool("Array", "sortBy", "method Array(T) sortBy(method bool(T a, T b) rule)", "a new list, a before b whenever the rule says yes"),
    tool("Array", "sum", "method T sum()", "the numbers added up"),
    tool("Array", "min", "method T min()", "the smallest"),
    tool("Array", "max", "method T max()", "the largest"),
    tool("Array", "shuffle", "method Array(T) shuffle()", "a new list in a random order"),
    // Grids.
    tool("Grid", "width", "method int width()", "how many squares across"),
    tool("Grid", "height", "method int height()", "how many squares down"),
    tool("Grid", "get", "method T get(int x, int y, T fallback: nothing)", "the square at that place, or the fallback (nothing when left out) when it's outside the grid"),
    // Vectors.
    tool("Vector2", "x", "float x", "the first part"),
    tool("Vector2", "y", "float y", "the second part"),
    tool("Vector3", "x", "float x", "the first part"),
    tool("Vector3", "y", "float y", "the second part"),
    tool("Vector3", "z", "float z", "the third part"),
    tool("Vector2", "length", "method float length()", "how long it is"),
    tool("Vector2", "normalized", "method V normalized()", "the same direction, length 1"),
    tool("Vector2", "distanceTo", "method float distanceTo(V other)", "how far apart two places are"),
    tool("Vector2", "dot", "method float dot(V other)", "how alike two directions are"),
    tool("Vector2", "lerp", "method V lerp(V target, float t)", "a place between: halfway when t is 0.5"),
    tool("Vector2", "moveTowards", "method V moveTowards(V target, float step)", "moved towards target by at most step"),
    tool("Vector2", "angleTo", "method float angleTo(V other)", "the angle between two directions, in degrees"),
    tool("Vector3", "length", "method float length()", "how long it is"),
    tool("Vector3", "normalized", "method V normalized()", "the same direction, length 1"),
    tool("Vector3", "distanceTo", "method float distanceTo(V other)", "how far apart two places are"),
    tool("Vector3", "dot", "method float dot(V other)", "how alike two directions are"),
    tool("Vector3", "cross", "method Vector3 cross(Vector3 other)", "the direction at right angles to both"),
    tool("Vector3", "lerp", "method V lerp(V target, float t)", "a place between: halfway when t is 0.5"),
    tool("Vector3", "moveTowards", "method V moveTowards(V target, float step)", "moved towards target by at most step"),
    tool("Vector3", "angleTo", "method float angleTo(V other)", "the angle between two directions, in degrees"),
    // Rotations.
    tool("Rotation", "forward", "method Vector3 forward()", "the direction it faces"),
    // Timers, cooldowns and tasks.
    tool("Timer", "stop", "method stop()", "stops it"),
    tool("Timer", "left", "method float left()", "seconds until it next runs"),
    tool("Cooldown", "ready", "method bool ready()", "whether it's ready"),
    tool("Cooldown", "start", "method start()", "starts the wait again"),
    tool("Cooldown", "left", "method float left()", "seconds left"),
    tool("Task", "stop", "method stop()", "stops it where it is"),
    // Tool boxes, used by their names.
    tool("Maths", "sqrt", "method float sqrt(float x)", "the square root"),
    tool("Maths", "pow", "method float pow(float x, float power)", "a power: Maths.pow(2, 3) is 8"),
    tool("Maths", "abs", "method float abs(float x)", "without its sign"),
    tool("Maths", "sign", "method int sign(float x)", "which way: -1, 0 or 1"),
    tool("Maths", "min", "method float min(float a, float b)", "the smaller"),
    tool("Maths", "max", "method float max(float a, float b)", "the larger"),
    tool("Maths", "clamp", "method float clamp(float x, float low, float high)", "x kept between low and high"),
    tool("Maths", "lerp", "method float lerp(float a, float b, float t)", "a value between a and b: halfway when t is 0.5"),
    tool("Maths", "inverseLerp", "method float inverseLerp(float a, float b, float x)", "how far x is from a to b"),
    tool("Maths", "remap", "method float remap(float x, float fromLow, float fromHigh, float toLow, float toHigh)", "x moved from one range to another"),
    tool("Maths", "moveTowards", "method float moveTowards(float now, float target, float step)", "now moved towards target by at most step"),
    tool("Maths", "wrap", "method int wrap(int i, int count)", "i counted round in a circle from 0 to count - 1"),
    tool("Maths", "sin", "method float sin(float degrees)", "the sine of an angle in degrees"),
    tool("Maths", "cos", "method float cos(float degrees)", "the cosine of an angle in degrees"),
    tool("Maths", "atan2", "method float atan2(float y, float x)", "the angle of a direction, in degrees"),
    tool("Maths", "noise", "method float noise(float x, float y, float z)", "smooth noise from -1 to 1, along a line, a plane or a space (y and z can be left out)"),
    tool("Maths", "pi", "float pi", "3.14159…"),
    tool("Random", "int", "method int int(int low, int high)", "a whole number from low to high"),
    tool("Random", "float", "method float float()", "a number from 0 up to 1"),
    tool("Random", "chance", "method bool chance(float chance)", "true that often: 0.25 is one time in four"),
    tool("Random", "pick", "method T pick(Array(T) items)", "one item from an array"),
    tool("Random", "weighted", "method key weighted(Array(float) weights)", "one key, each as likely as its number says"),
    tool("Random", "direction", "method Vector3 direction()", "a direction, length 1"),
    tool("Random", "seed", "method seed(int seed)", "makes the random numbers from here on repeat"),
    tool("Save", "write", "method write(string name, T value)", "keeps a value under that name"),
    tool("Save", "read", "method T read(string name)", "the value kept under that name, or nothing"),
    tool("Save", "has", "method bool has(string name)", "whether there's a save of that name"),
    tool("Save", "delete", "method delete(string name)", "removes that save"),
    tool("Vector3", "up", "Vector3 up", "the direction up, length 1"),
    tool("Vector3", "forward", "Vector3 forward", "the direction forward, length 1"),
    tool("Vector3", "right", "Vector3 right", "the direction right, length 1"),
    tool("Rotation", "lookAt", "method Rotation lookAt(Vector3 from, Vector3 target)", "the turn needed to face target"),
    tool("Grid", "filled", "method Grid(T) filled(int width, int height, T value)", "a grid with every square that value"),
    tool("Ease", "Linear", "Ease Linear", "even speed (the default)"),
    tool("Ease", "In", "Ease In", "starts slow"),
    tool("Ease", "Out", "Ease Out", "ends slow"),
    tool("Ease", "InOut", "Ease InOut", "starts and ends slow"),
    tool("Ease", "Bounce", "Ease Bounce", "bounces at the end"),
    tool("Ease", "Elastic", "Ease Elastic", "springs past and back"),
    tool("Ease", "Back", "Ease Back", "overshoots a little, then settles"),
];

/// Whether a tool is used on a tool box by its name (`Maths.sqrt`), rather than on a value.
pub fn on_a_box(t: &Tool) -> bool {
    matches!(t.on, "Maths" | "Random" | "Save" | "Ease")
        || matches!(
            (t.on, t.name),
            ("Vector3", "up" | "forward" | "right") | ("Rotation", "lookAt") | ("Grid", "filled")
        )
}
