use cef::MainArgs;

#[unsafe(no_mangle)]
unsafe extern "C" fn RunWinMain(
    instance: cef::sys::HINSTANCE,
    _command_line: *const u8,
    _command_show: i32,
    sandbox_info: *mut u8,
) -> i32 {
    let main_args = MainArgs { instance };
    match crate::run_oxyn(&main_args, sandbox_info) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("[oxyn] Fatal error: {err}");
            1
        }
    }
}
