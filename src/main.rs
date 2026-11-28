fn main() {
    if let Err(error) = chaonengkeji_native::run_desktop() {
        eprintln!("超能科技启动失败：{error}");
        std::process::exit(1);
    }
}
