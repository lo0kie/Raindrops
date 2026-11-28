// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// 二进制入口：Windows 下隐藏控制台，实际初始化委托给 raindrops_lib::run。
///
/// # 返回
/// 无返回值；事件循环结束后进程退出。
fn main() {
    raindrops_lib::run()
}
