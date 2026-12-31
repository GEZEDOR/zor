use std::time::{SystemTime, UNIX_EPOCH};

fn build_date_ymd() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:02}.{:02}.{:04}", d, m, year)
}

fn main() {
    println!("cargo:rustc-env=ZOR_BUILD_DATE={}", build_date_ymd());
    println!("cargo:rerun-if-changed=zor_res.o");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let obj_path = std::path::Path::new(&manifest_dir).join("zor_res.o");
    if obj_path.exists() {
        println!("cargo:rustc-link-arg-bins={}", obj_path.display());
    }
}
