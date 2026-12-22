//! An ordinary Rust program. The only DOS line is the one that links the runtime.
use dos_rt as _;
use std::collections::HashMap;

fn main() {
    println!("Hello from Rust std on DOS!");
    let args: Vec<String> = std::env::args().collect();
    println!("arguments: {args:?}");
    let mut words = HashMap::new();
    for word in "the cat and the dog and the bird".split(' ') {
        *words.entry(word).or_insert(0) += 1;
    }
    println!("\"the\" was seen {} times", words["the"]);
    println!("current directory: {}", std::env::current_dir().unwrap().display());
}
