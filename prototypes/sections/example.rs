mod model;
use model::{Answer, Desk, File};
fn main() {
    let mut desk = Desk::default();
    let files = [File {
        hit: 9,
        total: 16,
        version: 1,
    }; 4];
    println!("在第 9 行发现调用，输入编号查看。");
    for key in ["1", "+", "+", "-", "-", "-"] {
        match desk.enter(key, &files) {
            Answer::Lines(start, end) => println!("{key} → 第 {start} 至 {end} 行"),
            Answer::Last => println!("已到末段，按 - 看前文。"),
            _ => panic!("unexpected result"),
        }
    }
}
