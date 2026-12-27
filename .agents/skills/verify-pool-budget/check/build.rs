use std::{env, fs, path::PathBuf};

fn main() {
    let path = "../../../../src/agent.rs";
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap();
    let start = source.find("pub(crate) struct LivePoolBudget {").unwrap();
    let end = source[start..]
        .find("\n}\n\n#[derive(Clone, Copy)]\npub(crate) struct PoolBudgetWatch")
        .expect("review LivePoolBudget extraction after source change");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("budget.rs"), &source[start..start + end + 2]).unwrap();
}
