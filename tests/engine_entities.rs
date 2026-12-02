//! Where Veer meets the engine (RULEBOOK section 18): a module put on an entity reaches it
//! through `entity`, and reads the game's actions with `Input`. These run programs the way an
//! engine does, with a small engine of their own made here: entities kept in a table, and
//! actions set by each test.

use mlua::{Function, Lua, Table, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// An entity in the small engine: place, turn (radians, anticlockwise), size and mirrored.
#[derive(Clone, Debug, PartialEq)]
struct Thing {
    x: f64,
    y: f64,
    turn: f64,
    size: f64,
    mirrored: bool,
}

impl Default for Thing {
    fn default() -> Self {
        Thing {
            x: 0.0,
            y: 0.0,
            turn: 0.0,
            size: 1.0,
            mirrored: false,
        }
    }
}

/// The game's actions on one tick: (name, pressed, held, released, axis).
type Actions = Vec<(&'static str, bool, bool, bool, [f64; 2])>;

/// A program running in the small engine.
struct Engine {
    /// Kept so the program lives as long as the engine.
    _lua: Lua,
    helpers: Table,
    things: Rc<RefCell<HashMap<u32, Thing>>>,
    actions: Rc<RefCell<Actions>>,
    printed: Rc<RefCell<String>>,
    problems: Rc<RefCell<Vec<String>>>,
}

impl Engine {
    /// Starts `source`, a program of one file, with entity 1 in the world.
    fn start(source: &str) -> Engine {
        let luau = veer::translate(source).expect("the program has no mistakes");
        Engine::start_luau(&[luau], false)
    }

    /// Starts the program in `chunks`, run as `veer::luau::write_files` says when `several`.
    fn start_luau(chunks: &[String], several: bool) -> Engine {
        let lua = Lua::new();
        let things: Rc<RefCell<HashMap<u32, Thing>>> = Rc::default();
        things.borrow_mut().insert(1, Thing::default());
        let actions: Rc<RefCell<Actions>> = Rc::default();
        let printed: Rc<RefCell<String>> = Rc::default();
        let problems: Rc<RefCell<Vec<String>>> = Rc::default();
        let engine = engine_table(&lua, &things, &actions);
        let write = {
            let printed = Rc::clone(&printed);
            lua.create_function(move |_, text: String| {
                printed.borrow_mut().push_str(&text);
                Ok(())
            })
            .unwrap()
        };
        let problem = {
            let problems = Rc::clone(&problems);
            lua.create_function(move |_, text: String| {
                problems.borrow_mut().push(text);
                Ok(())
            })
            .unwrap()
        };
        let store = lua.create_table().unwrap();
        let helpers: Table = lua
            .load(veer::luau::RUNTIME)
            .call((write, store, problem, Value::Nil, engine))
            .expect("the runtime loads");
        if several {
            let shared: Table = lua.load(&chunks[0]).call(&helpers).unwrap();
            for chunk in &chunks[1..] {
                lua.load(chunk).call::<()>((&helpers, &shared)).unwrap();
            }
        } else {
            lua.load(&chunks[0]).call::<()>(&helpers).unwrap();
        }
        Engine {
            _lua: lua,
            helpers,
            things,
            actions,
            printed,
            problems,
        }
    }

    /// Puts a module of the template `name` on entity `id`.
    fn attach(&self, name: &str, id: u32) -> mlua::Result<()> {
        let attach: Function = self.helpers.get("attach")?;
        attach.call((name, id))
    }

    /// One tick, with these actions.
    fn tick(&self, actions: Actions) {
        *self.actions.borrow_mut() = actions;
        let frame: Function = self.helpers.get("frame").unwrap();
        frame.call::<()>(1.0 / 60.0).unwrap();
    }

    fn thing(&self, id: u32) -> Thing {
        self.things.borrow()[&id].clone()
    }

    fn printed(&self) -> String {
        self.printed.borrow().clone()
    }
}

/// The engine's calls, as the runtime's fifth value.
fn engine_table(
    lua: &Lua,
    things: &Rc<RefCell<HashMap<u32, Thing>>>,
    actions: &Rc<RefCell<Actions>>,
) -> Table {
    let engine = lua.create_table().unwrap();
    macro_rules! get {
        ($name:literal, |$t:ident| $out:expr) => {{
            let things = Rc::clone(things);
            engine
                .set(
                    $name,
                    lua.create_function(move |_, id: u32| {
                        Ok(things.borrow().get(&id).map(|$t| $out))
                    })
                    .unwrap(),
                )
                .unwrap();
        }};
    }
    macro_rules! set {
        ($name:literal, |$t:ident, $v:ident: $ty:ty| $change:expr) => {{
            let things = Rc::clone(things);
            engine
                .set(
                    $name,
                    lua.create_function(move |_, (id, $v): (u32, $ty)| {
                        if let Some($t) = things.borrow_mut().get_mut(&id) {
                            $change;
                        }
                        Ok(())
                    })
                    .unwrap(),
                )
                .unwrap();
        }};
    }
    {
        let things = Rc::clone(things);
        engine
            .set(
                "exists",
                lua.create_function(move |_, id: u32| Ok(things.borrow().contains_key(&id)))
                    .unwrap(),
            )
            .unwrap();
    }
    {
        let things = Rc::clone(things);
        engine
            .set(
                "position",
                lua.create_function(move |_, id: u32| {
                    Ok(match things.borrow().get(&id) {
                        Some(t) => (Some(t.x), Some(t.y)),
                        None => (None, None),
                    })
                })
                .unwrap(),
            )
            .unwrap();
    }
    {
        let things = Rc::clone(things);
        engine
            .set(
                "set_position",
                lua.create_function(move |_, (id, x, y): (u32, f64, f64)| {
                    if let Some(t) = things.borrow_mut().get_mut(&id) {
                        t.x = x;
                        t.y = y;
                    }
                    Ok(())
                })
                .unwrap(),
            )
            .unwrap();
    }
    get!("rotation", |t| t.turn);
    set!("set_rotation", |t, v: f64| t.turn = v);
    get!("scale", |t| t.size);
    set!("set_scale", |t, v: f64| t.size = v);
    get!("flipped", |t| t.mirrored);
    set!("set_flipped", |t, v: bool| t.mirrored = v);
    for (call, which) in [("pressed", 0), ("held", 1), ("released", 2)] {
        let actions = Rc::clone(actions);
        engine
            .set(
                call,
                lua.create_function(move |_, name: String| {
                    Ok(actions
                        .borrow()
                        .iter()
                        .find(|a| a.0 == name)
                        .is_some_and(|a| [a.1, a.2, a.3][which]))
                })
                .unwrap(),
            )
            .unwrap();
    }
    {
        let actions = Rc::clone(actions);
        engine
            .set(
                "axis",
                lua.create_function(move |_, name: String| {
                    let axis = actions
                        .borrow()
                        .iter()
                        .find(|a| a.0 == name)
                        .map_or([0.0, 0.0], |a| a.4);
                    Ok((axis[0], axis[1]))
                })
                .unwrap(),
            )
            .unwrap();
    }
    engine
}

const WALKER: &str = r#"
state Action = [Move, Jump];

module Walker {
    init {
        print("on an entity at", entity.position);
    }

    update {
        entity.position +: Input.axis(Action.Move) * 6 * delta;
        is Input.isPressed(Action.Jump)? then {
            entity.turn +: 90;
            entity.size: 2;
            print("jump");
        }
        is Input.isHeld(Action.Jump)? then {
            print("held");
        }
        is Input.isReleased(Action.Jump)? then {
            entity.mirrored: not entity.mirrored;
            print("let go");
        }
    }
}
end
"#;

#[test]
fn a_module_moves_its_entity() {
    let game = Engine::start(WALKER);
    game.attach("Walker", 1).unwrap();
    assert_eq!(game.printed(), "on an entity at [0.0, 0.0]\n");
    for _ in 0..60 {
        game.tick(vec![("Move", false, false, false, [1.0, -0.5])]);
    }
    let t = game.thing(1);
    assert!((t.x - 6.0).abs() < 1e-9, "a second at 6 a second: {t:?}");
    assert!((t.y + 3.0).abs() < 1e-9, "{t:?}");
}

#[test]
fn turns_are_degrees_in_veer_and_radians_underneath() {
    let game = Engine::start(WALKER);
    game.attach("Walker", 1).unwrap();
    game.tick(vec![("Jump", true, true, false, [0.0, 0.0])]);
    let t = game.thing(1);
    assert!(
        (t.turn - std::f64::consts::FRAC_PI_2).abs() < 1e-12,
        "{t:?}"
    );
    assert_eq!(t.size, 2.0);
    game.tick(vec![("Jump", true, true, false, [0.0, 0.0])]);
    let t = game.thing(1);
    assert!(
        (t.turn - std::f64::consts::PI).abs() < 1e-12,
        "180 degrees: {t:?}"
    );
}

#[test]
fn pressed_held_and_released_are_each_their_own_tick() {
    let game = Engine::start(WALKER);
    game.attach("Walker", 1).unwrap();
    game.tick(vec![("Jump", true, true, false, [0.0, 0.0])]);
    game.tick(vec![("Jump", false, true, false, [0.0, 0.0])]);
    game.tick(vec![("Jump", false, false, true, [0.0, 0.0])]);
    game.tick(vec![]);
    assert_eq!(
        game.printed(),
        "on an entity at [0.0, 0.0]\njump\nheld\nheld\nlet go\n"
    );
    assert!(game.thing(1).mirrored);
}

#[test]
fn each_module_has_its_own_entity() {
    let game = Engine::start(WALKER);
    game.things.borrow_mut().insert(
        2,
        Thing {
            x: 10.0,
            ..Thing::default()
        },
    );
    game.attach("Walker", 1).unwrap();
    game.attach("Walker", 2).unwrap();
    game.tick(vec![("Move", false, false, false, [1.0, 0.0])]);
    assert!((game.thing(1).x - 0.1).abs() < 1e-9);
    assert!((game.thing(2).x - 10.1).abs() < 1e-9);
}

#[test]
fn an_entity_removed_counts_as_nothing() {
    let game = Engine::start(
        r#"
module Watcher {
    update {
        is entity == nothing? then {
            print("gone");
        } or {
            entity.position.x +: 1;
        }
    }
}
end
"#,
    );
    game.attach("Watcher", 1).unwrap();
    game.tick(vec![]);
    assert_eq!(game.thing(1).x, 1.0);
    game.things.borrow_mut().remove(&1);
    game.tick(vec![]);
    assert_eq!(game.printed(), "gone\n");
    assert!(game.problems.borrow().is_empty());
}

#[test]
fn a_one_of_a_kind_module_is_not_put_on_an_entity() {
    let game = Engine::start(
        r#"
module Score {
    has { int points: 0; }
}
end
"#,
    );
    let err = game.attach("Score", 1).unwrap_err().to_string();
    assert!(err.contains("`Score` is one of a kind"), "{err}");
    let err = game.attach("Nope", 1).unwrap_err().to_string();
    assert!(err.contains("There's no module called `Nope`"), "{err}");
}

#[test]
fn a_module_using_entity_is_a_template() {
    let mistakes = veer::check(
        r#"
module Walker {
    update {
        entity.position +: [1, 0] * delta;
    }
}
print(Walker.entity);
end
"#,
    );
    assert!(
        mistakes.iter().any(|m| m.message.contains(
            "`Walker` is a template, since it uses `entity` and the engine puts it on entities"
        )),
        "{mistakes:?}"
    );
}

#[test]
fn the_engines_file_of_actions_is_imported() {
    let mut files = veer::project::InMemory::default();
    files.files.insert(
        "game".to_string(),
        "export state Action = [Move, Jump];\nend\n".to_string(),
    );
    let main = r#"import Action from "game";
module Hopper {
    update {
        is Input.isPressed(Action.Jump)? then {
            entity.position.y +: 1;
        }
    }
}
end
"#;
    let built = veer::project::translate("main.vr", "main", main, &mut files, false);
    let translated = built.result.expect("no mistakes");
    let game = Engine::start_luau(&translated.chunks, translated.several);
    game.attach("Hopper", 1).unwrap();
    game.tick(vec![("Jump", true, true, false, [0.0, 0.0])]);
    game.tick(vec![("Jump", false, true, false, [0.0, 0.0])]);
    assert_eq!(game.thing(1).y, 1.0);

    let wrong = main.replace("Action.Jump", "Action.Jumpp");
    let built = veer::project::translate("main.vr", "main", &wrong, &mut files, false);
    let mistakes = built.result.err().expect("a misspelt action is a mistake");
    assert!(
        mistakes[0]
            .message
            .contains("`Action` has no option called `Jumpp`"),
        "{mistakes:?}"
    );
}

#[test]
fn without_the_engine_nothing_is_down_and_there_is_no_entity() {
    let mut out = Vec::new();
    let program = r#"
state Action = [Jump];
module Hopper {
    method hop() {
        print(Input.isHeld(Action.Jump), Input.axis(Action.Jump));
        print(entity == nothing);
        entity.position.y +: 1;
    }
}
Hopper h: new Hopper;
h.hop();
end
"#;
    let luau = veer::translate(program).unwrap();
    let lua = Lua::new();
    let printed: Rc<RefCell<String>> = Rc::default();
    let problems: Rc<RefCell<Vec<String>>> = Rc::default();
    let write = {
        let printed = Rc::clone(&printed);
        lua.create_function(move |_, text: String| {
            printed.borrow_mut().push_str(&text);
            Ok(())
        })
        .unwrap()
    };
    let problem = {
        let problems = Rc::clone(&problems);
        lua.create_function(move |_, text: String| {
            problems.borrow_mut().push(text);
            Ok(())
        })
        .unwrap()
    };
    let helpers: Table = lua
        .load(veer::luau::RUNTIME)
        .call((write, lua.create_table().unwrap(), problem))
        .unwrap();
    lua.load(&luau).call::<()>(helpers).unwrap();
    out.push(printed.borrow().clone());
    assert_eq!(out[0], "false [0.0, 0.0]\ntrue\n");
    let problems = problems.borrow();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains(
            "entity is nothing, so its position can't be read: this module isn't on an entity"
        ),
        "{problems:?}"
    );
}

#[test]
fn parts_are_read_shown_and_tweened() {
    let game = Engine::start(
        r#"
module Door {
    init {
        print(entity, entity.position.x, entity.turn, entity.size, entity.mirrored);
        print("at {entity.position}");
        tween entity.position: [0, 5] over 1;
        tween entity.turn: 90 over 1;
    }
}
end
"#,
    );
    game.attach("Door", 1).unwrap();
    for _ in 0..61 {
        game.tick(vec![]);
    }
    assert_eq!(game.printed(), "entity 0.0 0.0 1.0 false\nat [0.0, 0.0]\n");
    let t = game.thing(1);
    assert!((t.y - 5.0).abs() < 1e-9, "{t:?}");
    assert!((t.turn - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{t:?}");
    assert!(
        game.problems.borrow().is_empty(),
        "{:?}",
        game.problems.borrow()
    );
}
