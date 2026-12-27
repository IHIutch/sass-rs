//! Compiles the stylesheets given as arguments, the first of which is the
//! entry. gates/size.sh weighs this program.
fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let mut files = sass_rs::FileTree::default();
    for path in &paths {
        files.insert(path.clone(), std::fs::read(path).unwrap());
    }
    match sass_rs::compile(&files, &paths[0], &Default::default()) {
        Ok(output) => print!("{}", output.css),
        Err(e) => eprintln!("{}", e.error.text(&Default::default())),
    }
}
