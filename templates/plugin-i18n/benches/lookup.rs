//! Run `cargo bench --bench lookup` with the sample catalogs on the native target.
//! The in-memory baseline excludes Pumpkin host calls and Wasm boundary costs.

use pumpkin_plugin_i18n::Languages;
use std::{collections::HashMap, error::Error, fs, hint::black_box, path::Path, time::Instant};

const ITERATIONS: u32 = 200_000;

/// Report the median per-call duration over nine batches, excluding warm-up.
fn measure<T>(label: &str, mut run: impl FnMut() -> T) {
    for _ in 0..10_000 {
        black_box(run());
    }
    let mut batches: [_; 9] = std::array::from_fn(|_| {
        let start = Instant::now();
        for _ in 0..ITERATIONS {
            black_box(run());
        }
        start.elapsed()
    });
    batches.sort_unstable();
    let nanos = batches[batches.len() / 2].as_secs_f64() * 1e9 / f64::from(ITERATIONS);
    println!("{label:32} {nanos:8.2} ns/op");
}

/// Load the same sample files into both implementations before starting the timer.
fn main() -> Result<(), Box<dyn Error>> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR"));
    let languages = Languages::read_only(data)?;
    let catalog = languages.snapshot();
    let mut raw = HashMap::<_, HashMap<String, String>>::new();
    for locale in ["en_us", "zh_cn"] {
        let file = data.join("lang").join(format!("{locale}.json"));
        raw.insert(locale, serde_json::from_slice(&fs::read(file)?)?);
    }
    let args = [("name", "Alex")];
    let plain = "command.denied";
    let ready = "command.ready";
    let zh = "zh_cn";
    assert_eq!(catalog.text(Some(zh), plain, &[]), raw[zh][plain]);
    assert_eq!(
        catalog.text(Some(zh), ready, &args),
        raw[zh][ready].replace("{name}", "Alex"),
    );
    assert_eq!(catalog.text(Some("fr_ca"), plain, &[]), raw["en_us"][plain]);

    measure("HashMap / plain", || {
        raw[black_box(zh)][black_box(plain)].as_str()
    });
    measure("catalog / plain", || {
        catalog.text(Some(black_box(zh)), black_box(plain), &[])
    });
    measure("HashMap / replace", || {
        raw[black_box(zh)][black_box(ready)].replace("{name}", black_box("Alex"))
    });
    measure("catalog / interpolate", || {
        catalog.text(Some(black_box(zh)), black_box(ready), black_box(&args))
    });
    measure("catalog / fallback to en_us", || {
        catalog.text(Some(black_box("fr_ca")), black_box(plain), &[])
    });
    measure("acquire + drop snapshot", || languages.snapshot());
    Ok(())
}
