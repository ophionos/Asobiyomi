//! Reads a backup and writes it again, for tools/mihon-backup/run.sh: `copy-backup IN OUT`.
//! `copy-backup --empty OUT` writes one of each thing with nothing in it, to see what Mihon insists on.

use asobi_core::backup::*;
use std::fs::File;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = args.as_slice() else { panic!("copy-backup IN OUT") };
    let mut writer = Writer::new(File::create(to).unwrap());
    let open = || File::open(from).unwrap();
    let others = if from == "--empty" {
        let chapters = vec![Chapter::default()];
        writer.manga(&Manga { chapters, history: vec![History::default()], ..Manga::default() }).unwrap();
        let kinds = vec![Setting::Int(0), Setting::Long(0), Setting::Float(0.0), Setting::Text(String::new()), Setting::Switch(false)];
        let values = kinds.into_iter().chain([Setting::Texts(Vec::new())]).map(|v| (String::new(), v)).collect();
        Others {
            categories: vec![Category::default()],
            sources: vec![Source::default()],
            stores: vec![Default::default()],
            source_settings: vec![SourceSettings { key: String::new(), values }],
            ..Others::default()
        }
    } else {
        let started = std::time::Instant::now();
        let (count, others) = summary(open()).unwrap();
        eprintln!("{count} manga, read in {} ms", started.elapsed().as_millis());
        let mut reader = Reader::new(open()).unwrap();
        while let Some(manga) = reader.next_manga().unwrap() {
            writer.manga(&manga).unwrap();
        }
        others
    };
    writer.finish(&others).unwrap();
}
