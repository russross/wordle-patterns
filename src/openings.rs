use super::{
    Dictionary, Pool,
    tail::{Metric, Mode, TailSearch},
};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::path::Path;

// Reject malformed containers rather than replacing unrelated data.
fn read_file(path: &Path) -> Result<Value, String> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(json!([])),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let value: Value = serde_json::from_slice(&data)
        .map_err(|error| format!("{}: invalid JSON: {error}", path.display()))?;
    if !value.is_array() {
        return Err(format!(
            "{}: expected an array of opening suggestion sets",
            path.display()
        ));
    }
    Ok(value)
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "normal",
        Mode::Hard => "hard",
        Mode::Strict => "strict",
    }
}

pub fn update(
    d: &Dictionary,
    path: &Path,
    pool: Pool,
    (mode, metric): (Mode, Metric),
    effort: NonZeroUsize,
    suggestions: NonZeroUsize,
    progress: bool,
) -> Result<(), String> {
    read_file(path)?;
    let all: Vec<_> = (0..d.words().len()).collect();
    let (guesses, answers, _) = super::select_pool(d, pool, &all, &all);
    let mut stderr = io::stderr().lock();
    let mut progress_error = None;
    let rows = TailSearch::new(d, mode, effort).with_scoring(metric, 0).opening_suggestions(
        guesses,
        answers,
        suggestions,
        |root_index, root, group_index, group_count, child_index, child| {
            if progress && progress_error.is_none() {
                let root = std::str::from_utf8(&d.words()[root]).unwrap();
                let child = std::str::from_utf8(&d.words()[child]).unwrap();
                progress_error =
                    write!(stderr, "\r{root_index:02}:{root} {group_index:03}/{group_count:03} {child_index:02}:{child}")
                        .and_then(|()| stderr.flush())
                        .err();
            }
        },
    );
    if progress {
        writeln!(stderr).map_err(|error| format!("stderr: {error}"))?;
    }
    if let Some(error) = progress_error {
        return Err(format!("stderr: {error}"));
    }
    let rows: Vec<_> = rows.into_iter().map(|row| {
        json!({"word": std::str::from_utf8(&d.words()[row.guess]).unwrap(), "counts": row.counts})
    }).collect();
    // A separate, persistent lock file remains stable when the cache is renamed.
    // Re-read under the lock so concurrent computations merge their results.
    let mut lock_path = path.as_os_str().to_os_string();
    lock_path.push(".lock");
    let lock_path = Path::new(&lock_path);
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|error| format!("{}: {error}", lock_path.display()))?;
    lock.lock()
        .map_err(|error| format!("{}: {error}", lock_path.display()))?;
    let mut file = read_file(path)?;

    // Replace only the matching dictionary, mode and metric.
    let sets = file.as_array_mut().unwrap();
    let dictionary = pool.name();
    let mode = mode_name(mode);
    let metric = metric.name();
    if let Some(entry) = sets.iter_mut().find(|entry| {
        entry["dictionary"] == dictionary && entry["mode"] == mode && entry["metric"] == metric
    }) {
        entry["suggestions"] = Value::Array(rows);
    } else {
        sets.push(json!({
            "dictionary": dictionary, "mode": mode, "metric": metric, "suggestions": rows
        }));
    }
    write_file(path, &file).map_err(|error| format!("{}: {error}", path.display()))
}

// Keep each opening record together while indenting the surrounding structure.
fn write_json(output: &mut impl Write, value: &Value, depth: usize) -> io::Result<()> {
    match value {
        Value::Object(entries) if !entries.is_empty() => {
            writeln!(output, "{{")?;
            for (index, (key, value)) in entries.iter().enumerate() {
                write!(output, "{:indent$}", "", indent = (depth + 1) * 2)?;
                serde_json::to_writer(&mut *output, key)?;
                write!(output, ": ")?;
                write_json(output, value, depth + 1)?;
                writeln!(
                    output,
                    "{}",
                    if index + 1 < entries.len() { "," } else { "" }
                )?;
            }
            write!(output, "{:indent$}}}", "", indent = depth * 2)
        }
        Value::Array(entries) if !entries.is_empty() => {
            let rows = entries
                .iter()
                .all(|entry| entry.get("word").is_some() && entry.get("counts").is_some());
            writeln!(output, "[")?;
            for (index, entry) in entries.iter().enumerate() {
                write!(output, "{:indent$}", "", indent = (depth + 1) * 2)?;
                if rows {
                    serde_json::to_writer(&mut *output, entry)?;
                } else {
                    write_json(output, entry, depth + 1)?;
                }
                writeln!(
                    output,
                    "{}",
                    if index + 1 < entries.len() { "," } else { "" }
                )?;
            }
            write!(output, "{:indent$}]", "", indent = depth * 2)
        }
        _ => serde_json::to_writer(output, value).map_err(io::Error::other),
    }
}

// Write beside the destination and rename only after the complete JSON is saved.
fn write_file(path: &Path, value: &Value) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = None;
    for index in 0..100 {
        let candidate = parent.join(format!(".openings-{}-{index}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    let (temp_path, mut output) = temp.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create temporary file",
        )
    })?;
    let result = (|| {
        write_json(&mut output, value, 0)?;
        writeln!(output)?;
        fs::rename(&temp_path, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp_path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words;

    #[test]
    fn concurrent_updates_preserve_each_set() {
        let dir =
            std::env::temp_dir().join(format!("wordle-openings-concurrent-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("openings.json");
        let d = Dictionary::new(words("batch\ncatch\nhatch\nmatch\npatch"));
        d.prepare();
        let pairs = [
            (Mode::Normal, Metric::MinLong),
            (Mode::Hard, Metric::MinLong),
            (Mode::Strict, Metric::MinLong),
            (Mode::Normal, Metric::MaxShort),
            (Mode::Hard, Metric::MaxShort),
            (Mode::Strict, Metric::MaxShort),
        ];
        let barrier = std::sync::Barrier::new(pairs.len());
        std::thread::scope(|scope| {
            for pair in pairs {
                let path = &path;
                let d = &d;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    update(
                        d,
                        path,
                        Pool::Short,
                        pair,
                        NonZeroUsize::MIN,
                        NonZeroUsize::MIN,
                        false,
                    )
                    .unwrap();
                });
            }
        });
        let file = read_file(&path).unwrap();
        let sets = file.as_array().unwrap();
        assert_eq!(sets.len(), pairs.len());
        for (mode, metric) in pairs {
            assert!(
                sets.iter()
                    .any(|entry| entry["mode"] == mode_name(mode)
                        && entry["metric"] == metric.name())
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn update_creates_and_preserves_other_lists() {
        let dir = std::env::temp_dir().join(format!("wordle-openings-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("openings.json");
        let d = Dictionary::new(words("batch\ncatch\nhatch\nmatch\npatch"));
        d.prepare();
        let count = NonZeroUsize::new(2).unwrap();
        update(
            &d,
            &path,
            Pool::Short,
            (Mode::Hard, Metric::MinLong),
            NonZeroUsize::MIN,
            count,
            false,
        )
        .unwrap();
        let listing = fs::read_to_string(&path).unwrap();
        let word_lines: Vec<_> = listing
            .lines()
            .filter(|line| line.contains("\"word\""))
            .collect();
        assert_eq!(word_lines.len(), 2);
        assert!(
            word_lines
                .iter()
                .all(|line| line.contains("\"counts\"") && line.contains(']'))
        );
        let original = read_file(&path).unwrap();
        assert_eq!(original[0]["suggestions"].as_array().unwrap().len(), 2);
        update(
            &d,
            &path,
            Pool::Short,
            (Mode::Hard, Metric::MaxShort),
            NonZeroUsize::MIN,
            NonZeroUsize::MIN,
            false,
        )
        .unwrap();
        let changed = read_file(&path).unwrap();
        assert_eq!(original[0]["suggestions"], changed[0]["suggestions"]);
        assert_eq!(changed[1]["suggestions"].as_array().unwrap().len(), 1);
        fs::write(&path, b"invalid").unwrap();
        assert!(
            update(
                &d,
                &path,
                Pool::Short,
                (Mode::Hard, Metric::MinLong),
                count,
                count,
                false
            )
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_dir_all(dir).unwrap();
    }
}
