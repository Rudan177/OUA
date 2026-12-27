// 发布构建下不弹 Windows 控制台窗口（CLI 通过继承的标准输出仍可输出）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ouax_lib::run()
}
