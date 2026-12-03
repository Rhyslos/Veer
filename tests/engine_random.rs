//! An engine may give the runtime its own random numbers, so a game plays the same every run.
//! Every random number a program asks for must then come from the engine's, and the runtime
//! must never reach for Luau's own, or the computer's clock.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use veer::mlua::{Lua, Table, Value};

/// Runs `source` the way an engine would: Luau without the clock or its own random numbers,
/// and the engine's random numbers given as `chance`. Gives what it printed and the seeds it
/// was given.
fn run_in_engine(source: &str, start: u64) -> (String, Vec<f64>) {
    let program = veer::translate(source).expect("the program has no mistakes");
    let lua = Lua::new();
    let globals = lua.globals();
    globals.set("os", Value::Nil).unwrap();
    let math: Table = globals.get("math").unwrap();
    math.set("random", Value::Nil).unwrap();
    math.set("randomseed", Value::Nil).unwrap();

    let printed = Rc::new(RefCell::new(String::new()));
    let seeds = Rc::new(RefCell::new(Vec::new()));
    let state = Rc::new(Cell::new(start));
    let write = {
        let printed = Rc::clone(&printed);
        lua.create_function(move |_, text: String| {
            printed.borrow_mut().push_str(&text);
            Ok(())
        })
        .unwrap()
    };
    let chance = lua.create_table().unwrap();
    {
        let state = Rc::clone(&state);
        chance
            .set(
                "float",
                lua.create_function(move |_, ()| {
                    let mut n = state.get();
                    n ^= n << 13;
                    n ^= n >> 7;
                    n ^= n << 17;
                    state.set(n);
                    Ok((n >> 11) as f64 / (1u64 << 53) as f64)
                })
                .unwrap(),
            )
            .unwrap();
    }
    {
        let seeds = Rc::clone(&seeds);
        chance
            .set(
                "seed",
                lua.create_function(move |_, n: f64| {
                    seeds.borrow_mut().push(n);
                    Ok(())
                })
                .unwrap(),
            )
            .unwrap();
    }
    let store = lua.create_table().unwrap();
    let helpers: Table = lua
        .load(veer::luau::RUNTIME)
        .call((write, store, Value::Nil, chance))
        .expect("the runtime loads without the clock or Luau's random numbers");
    lua.load(&program)
        .call::<()>(helpers)
        .expect("the program runs");
    let printed = printed.borrow().clone();
    let seeds = seeds.borrow().clone();
    (printed, seeds)
}

const PROGRAM: &str = r#"
Array(int) loot: [1, 2, 3, 4, 5, 6, 7, 8];
print(Random.int(1, 1000));
print(Random.pick(loot));
print(Random.chance(0.5));
print(loot.shuffle());
Random.seed(42);
end
"#;

#[test]
fn every_random_number_comes_from_the_engine() {
    let (first, seeds) = run_in_engine(PROGRAM, 7);
    let (again, _) = run_in_engine(PROGRAM, 7);
    let (other, _) = run_in_engine(PROGRAM, 99);
    assert_eq!(first, again, "the same engine numbers give the same game");
    assert_ne!(
        first, other,
        "the numbers come from the engine, not elsewhere"
    );
    assert_eq!(seeds, vec![42.0], "Random.seed reaches the engine");
}
