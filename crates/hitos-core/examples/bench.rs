// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Measures scheduling without disk reads: cargo run --release -p hitos-core --example bench -- plan.hitos
use hitos_core::{parse_plan, schedule, Options};
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("falta el archivo");
    let doc = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut parse = vec![];
    let mut calc = vec![];
    for _ in 0..7 {
        let t = Instant::now();
        let (plan, _) = parse_plan(&doc);
        parse.push(t.elapsed().as_secs_f64() * 1000.0);
        let plan = plan.unwrap();
        let t = Instant::now();
        schedule(plan, Options::default()).ok().unwrap();
        calc.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    parse.sort_by(f64::total_cmp);
    calc.sort_by(f64::total_cmp);
    println!("mediana: validación {:.1} ms, cálculo {:.1} ms", parse[3], calc[3]);
}
