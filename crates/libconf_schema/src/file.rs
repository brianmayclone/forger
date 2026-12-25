use anyos_std::json::Value;

fn folder() -> String {
    let mut buf = [0; 1024];
    let len = anyos_std::env::get("HOME", &mut buf) as usize;
    let home = buf.get(..len).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or(".");
    format!("{home}/.forger")
}

pub fn load() -> Value {
    let text = anyos_std::fs::read_to_string(&format!("{}/settings.json", folder())).unwrap_or_default();
    match Value::parse(&text) {
        Ok(all @ Value::Object(_)) => all,
        _ => Value::new_object(),
    }
}

pub fn store(all: &Value) -> std::io::Result<()> {
    let folder = folder();
    std::fs::create_dir_all(&folder)?;
    anyos_std::fs::write_bytes(&format!("{folder}/settings.json"), all.to_json_string_pretty().as_bytes())
}
