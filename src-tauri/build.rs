fn main() {
    // include_image! 是过程宏，展开时不追踪图片依赖；显式声明图标变更时重跑
    // 构建脚本，否则改了图标后 cargo 会复用旧的目标文件，托盘图标不会更新。
    println!("cargo:rerun-if-changed=icons/raindrops.svg");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    tauri_build::build()
}
