//! Ferria Engine — исполнение скриптов на LuaJIT через mlua.

use mlua::{Lua, Table};
use std::cell::RefCell;
use std::rc::Rc;

pub struct LuaRuntime {
    lua: Lua,
    logs: Rc<RefCell<Vec<String>>>,
}

impl LuaRuntime {
    pub fn new() -> Result<Self, String> {
        let lua = Lua::new();
        let logs = Rc::new(RefCell::new(Vec::new()));

        // Перехватываем print
        let logs_for_print = logs.clone();
        let print_fn = lua
            .create_function(move |_, args: mlua::Variadic<mlua::Value>| {
                let mut parts = Vec::new();
                for v in args {
                    parts.push(match v {
                        mlua::Value::String(s) => s.to_string_lossy().to_string(),
                        other => format!("{other:?}"),
                    });
                }
                let line = parts.join("\t");
                logs_for_print.borrow_mut().push(format!("[lua] {line}"));
                Ok(())
            })
            .map_err(|e| format!("Не удалось создать print: {e}"))?;
        lua.globals()
            .set("print", print_fn)
            .map_err(|e| format!("Не удалось установить print: {e}"))?;

        // Таблица ferria
        let ferria_tbl: Table = lua
            .create_table()
            .map_err(|e| format!("Не удалось создать ferria: {e}"))?;
        let logs_for_ferria = logs.clone();
        let log_fn = lua
            .create_function(move |_, msg: String| {
                logs_for_ferria.borrow_mut().push(format!("[ferria] {msg}"));
                Ok(())
            })
            .map_err(|e| format!("Не удалось создать ferria.log: {e}"))?;
        ferria_tbl
            .set("log", log_fn)
            .map_err(|e| format!("Не удалось установить ferria.log: {e}"))?;
        lua.globals()
            .set("ferria", ferria_tbl)
            .map_err(|e| format!("Не удалось установить таблицу ferria: {e}"))?;

        Ok(Self { lua, logs })
    }

    pub fn run(&self, code: &str) -> Result<Vec<String>, String> {
        self.logs.borrow_mut().clear();
        self.lua
            .load(code)
            .exec()
            .map_err(|e| format!("Ошибка LuaJIT: {e}"))?;
        let result = self.logs.borrow().clone();
        Ok(result)
    }
}
