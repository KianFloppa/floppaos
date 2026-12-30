use serde_json::{Value, json};
use std::io::{BufRead, Write};
fn main() { let _ = (json!(1), Value::Null, std::io::stdin().lock().lines().next(), std::io::stdout().flush()); }
