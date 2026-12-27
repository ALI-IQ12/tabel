use jadwali::{model::*, office::*, reports::*};
use std::fs;
fn main() {
    let dir = std::env::args().nth(1).unwrap_or("target/reports".into());
    fs::create_dir_all(&dir).unwrap();
    let a = School::demo();
    let experimental = format!("{dir}/trial");
    fs::create_dir_all(&experimental).unwrap();
    for (kind, _) in TYPES {
        for model in 1..=if kind == "all" { 6 } else { 1 } {
            let opt = Options {
                model,
                paper: if kind == "all" { 2 } else { 0 },
                ..Options::default()
            };
            let docs = build(&a, kind, 0, &opt);
            let name = if kind == "all" {
                format!("all{model}")
            } else {
                kind.to_string()
            };
            let extra = format!("{dir}/teachers");
            fs::create_dir_all(&extra).unwrap();
            let dir = if kind == "allocations" {
                &extra
            } else if model >= 4 {
                &experimental
            } else {
                &dir
            };
            let write =
                |ext: &str, data: Vec<u8>| fs::write(format!("{dir}/{name}.{ext}"), data).unwrap();
            write("pdf", jadwali::document::pdf(&docs, &opt));
            write("json", serde_json::to_vec(&docs[0].csv_cells()).unwrap());
            write("csv", csv(&docs));
            write("xlsx", excel(&docs, &opt).unwrap());
            write("docx", word(&docs, &opt).unwrap());
        }
    }
}
