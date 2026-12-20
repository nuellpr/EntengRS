fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exit_code = enteng_rs::cli::run(args);
    std::process::exit(exit_code);
}
