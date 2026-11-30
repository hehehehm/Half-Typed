use layout_keeper_core::{layout, layout_model};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--speed") {
        let words = ["ghbdtn", "привет", "kbps", "рф", "Ерукуэы", "hello", "законодательства", "ckjdj,"];
        let n = 1_000_000;
        let t = Instant::now();
        let mut s = 0.0f32;
        for i in 0..n {
            let w = words[i % words.len()];
            let src = layout::detect_script(w).unwrap();
            s += layout_model::p_wrong_layout(w, src, 0.15).unwrap_or(0.0);
        }
        println!("{:.0} ns per word ({s:.0})", t.elapsed().as_nanos() as f64 / n as f64);
        return;
    }
    for w in args {
        let Some(src) = layout::detect_script(&w) else { continue };
        match layout_model::evidence(&w, src) {
            Some(e) => println!("{w}\t{src}\tletters={}\tllr={:.2}\tp50={:.4}\tp05={:.4}", e.letters, e.llr_bits, e.p(0.5), e.p(0.05)),
            None => println!("{w}\t{src}\t-"),
        }
    }
}
