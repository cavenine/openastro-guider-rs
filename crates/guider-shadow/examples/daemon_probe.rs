//! Test-only consumer of the pinned daemon trial's binary F/M records.
//! A failed assertion terminates the observer, never the C++ guiding worker.
#[path = "../tests/support/mod.rs"]
mod support;
use std::io::{self, BufRead, Read, Write};

fn record(input: &mut impl BufRead) -> Vec<String> {
    let mut line = String::new();
    input.take(2048).read_line(&mut line).unwrap();
    assert!(line.ends_with('\n'));
    line.split_whitespace().map(String::from).collect()
}

fn main() {
    let expected = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    assert!((1..=24).contains(&expected));
    let mut input = io::stdin().lock();
    let mut check = support::check();
    for n in 1..=expected {
        let f = record(&mut input);
        assert_eq!((&f[0][..], f[1].parse::<usize>().unwrap()), ("F", n));
        assert_eq!(&f[3..5], ["640", "480"]);
        let mut data = vec![0; 614400];
        input.read_exact(&mut data).unwrap();
        let m = record(&mut input);
        assert_eq!(m.len(), 25);
        assert_eq!(m[0], "M");
        assert_eq!(m[1], f[1]);
        assert_eq!((&m[19][..], &m[24][..]), ("0", "0"));
        let csv = [1, 3, 4, 5, 6, 7, 8, 15, 20, 16, 21, 9, 10, 11, 12, 13, 14]
            .map(|i| m[i].as_str())
            .join(",");
        check(&csv, Some(data));
        println!("matched {n}");
        io::stdout().flush().unwrap();
    }
    assert!(input.fill_buf().unwrap().is_empty());
}
