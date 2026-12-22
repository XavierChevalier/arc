//! `cargo xtask bench`: how fast the browser is and what it costs, beside another one.
//!
//! Both are seen from outside, as programs that open the same pages: these say when they are on
//! screen and how regularly they are drawn, and the system says what the processes use. Nothing is
//! checked: figures depend on the machine. `docs/performance.md` says how to read them.

mod browser;
mod figures;
mod pages;
mod usage;

use crate::cargo::{self, Build};
use crate::failure::{Failure, Result, run};
use browser::{Browser, Running};
use figures::{Figures, Line, table};
use pages::{Pages, Word};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const LAUNCHES: usize = 7;
const JOURNEYS: usize = 3;
const FEW: usize = 1;
const MANY: usize = 10;
/// For everything that a page starts to be done.
const CALM: Duration = Duration::from_secs(6);
const REST: Duration = Duration::from_secs(8);
/// The tabs of the sidebar whose frames are timed.
const SIDEBARS: [&str; 3] = ["10", "100", "1000"];
const MEGABYTE: f64 = 1_000_000.0;

/// What to compare with, and the options every browser is given.
#[derive(Debug, Default, PartialEq)]
struct Request {
    against: Option<PathBuf>,
    options: Vec<String>,
}

impl Request {
    fn parse(arguments: &[String]) -> Result<Self> {
        let mut request = Self::default();
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--against" => {
                    let program = arguments.next().ok_or_else(|| {
                        Failure::Refused("--against needs the path of a browser".into())
                    })?;
                    request.against = Some(program.into());
                }
                "--no-sandbox" => request.options.push(argument.clone()),
                other => return Err(Failure::Refused(format!("{other} is not an option"))),
            }
        }
        Ok(request)
    }
}

pub(crate) fn bench(arguments: &[String]) -> Result<String> {
    let request = Request::parse(arguments)?;
    let products = cargo::build(&Build {
        programs: &["solstice"],
        release: true,
        linker: &[],
        environment: &[],
    })?;
    let mut browsers = vec![Browser::ours(
        products.program("solstice")?,
        &request.options,
    )];
    if let Some(program) = &request.against {
        browsers.push(Browser::other(program, &request.options)?);
    }
    let pages = Pages::serve().map_err(Failure::at(Path::new("the pages")))?;
    let names: Vec<String> = browsers.iter().map(|it| it.name.clone()).collect();
    let mut lines = first_page(&browsers, &pages)?;
    lines.extend(journeys(&browsers, &pages)?);
    let (memory, _) = at_rest(&browsers, &pages, FEW)?;
    lines.push(memory);
    let (memory, work) = at_rest(&browsers, &pages, MANY)?;
    lines.extend([memory, work]);
    println!("\n{}", table(&names, &lines));
    for tabs in SIDEBARS {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["run", "--quiet", "--release", "--package", "solstice"]);
        run(cargo.args(["--example", "fluidity", "--", tabs]))?;
    }
    Ok(String::new())
}

fn fresh_directory() -> Result<TempDir> {
    tempfile::tempdir().map_err(Failure::at(&std::env::temp_dir()))
}

/// Starts a browser that nobody has used yet.
fn start(browser: &Browser, pages: &Pages, addresses: &[String]) -> Result<(Running, TempDir)> {
    pages.listen_anew();
    let directory = fresh_directory()?;
    Ok((browser.start(directory.path(), addresses)?, directory))
}

fn line(name: &'static str, unit: &'static str, decimals: usize, figures: Vec<Figures>) -> Line {
    Line {
        name,
        unit,
        decimals,
        figures,
    }
}

/// Browsers take turns, so that a machine that slows down does not favour one of them.
fn in_turns(
    browsers: &[Browser],
    times: usize,
    mut measure: impl FnMut(&Browser) -> Result<Vec<f64>>,
) -> Result<Vec<Vec<Figures>>> {
    let mut all: Vec<Vec<Figures>> = Vec::new();
    // The first time warms the machine up and does not count.
    for time in 0..=times {
        for (browser, place) in browsers.iter().zip(0..) {
            let measured = measure(browser)?;
            if time == 0 {
                continue;
            }
            for (kind, figure) in measured.into_iter().enumerate() {
                if all.len() <= kind {
                    all.push(vec![Figures::default(); browsers.len()]);
                }
                all[kind][place].add(figure);
            }
        }
    }
    all.resize(all.len().max(1), vec![Figures::default(); browsers.len()]);
    Ok(all)
}

fn first_page(browsers: &[Browser], pages: &Pages) -> Result<Vec<Line>> {
    let address = [pages.url("/arrival")];
    let figures = in_turns(browsers, LAUNCHES, |browser| {
        let (running, _directory) = start(browser, pages, &address)?;
        let painted = pages.wait_for("/painted");
        let time = painted.map(|word| word.at.duration_since(running.start));
        Ok(time.iter().map(|it| it.as_secs_f64() * 1_000.0).collect())
    })?;
    let figures = figures.into_iter().take(1);
    Ok(figures
        .map(|it| line("From the launch to a page on screen", "ms", 0, it))
        .collect())
}

fn journeys(browsers: &[Browser], pages: &Pages) -> Result<Vec<Line>> {
    let address = [pages.url("/journey")];
    let figures = in_turns(browsers, JOURNEYS, |browser| {
        let (_running, _directory) = start(browser, pages, &address)?;
        let told = pages.wait_for("/scrolled");
        Ok(told.map_or_else(Vec::new, |word| word.figures().to_vec()))
    })?;
    let names = [
        ("Pictures of a page that scrolls", "per second"),
        ("Of which came late", "%"),
    ];
    let lines = names.into_iter().zip(figures);
    Ok(lines
        .map(|((name, unit), figures)| line(name, unit, 1, figures))
        .collect())
}

/// A page on screen costs more than a tab behind it: browsers that do not show as many cannot be
/// compared.
fn one_on_screen(browser: &str, settled: &[Word]) -> Result<()> {
    let shown = settled.iter().filter(|word| word.figures() == [1.0]);
    match (shown.count(), settled.len()) {
        (1, _) => Ok(()),
        (shown, all) => Err(Failure::Refused(format!(
            "{browser} shows {shown} pages of {all} at the same time, instead of one"
        ))),
    }
}

/// The memory taken by some pages, and the work done while nobody touches anything.
fn at_rest(browsers: &[Browser], pages: &Pages, count: usize) -> Result<(Line, Line)> {
    let addresses = pages.articles(count);
    let (mut memory, mut work) = (Vec::new(), Vec::new());
    for browser in browsers {
        let (running, _directory) = start(browser, pages, &addresses)?;
        let (mut taken, mut done) = (Figures::default(), Figures::default());
        let settled: Option<Vec<_>> = (0..count).map(|_| pages.wait_for("/settled")).collect();
        if let Some(settled) = settled {
            one_on_screen(&browser.name, &settled)?;
            sleep(CALM);
            let before = usage::of(running.id())?;
            let start = Instant::now();
            sleep(REST);
            let after = usage::of(running.id())?;
            let share = (after - before).as_secs_f64() / start.elapsed().as_secs_f64();
            taken.add(after.memory as f64 / MEGABYTE);
            done.add(share * 100.0);
        }
        memory.push(taken);
        work.push(done);
    }
    let name = match count {
        FEW => "Memory with one page",
        _ => "Memory with ten pages",
    };
    let work = line("Processor while ten pages rest", "%", 1, work);
    Ok((line(name, "MB", 0, memory), work))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Request> {
        let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        Request::parse(&arguments)
    }

    #[test]
    fn another_browser_and_options_for_both_can_be_given() {
        let request = parse("--against /opt/chromium --no-sandbox").unwrap();
        assert_eq!(request.against, Some("/opt/chromium".into()));
        assert_eq!(request.options, ["--no-sandbox"]);
        assert_eq!(parse("").unwrap(), Request::default());
    }

    #[test]
    fn browsers_that_show_several_pages_at_once_are_not_compared() {
        let settled = |shown: &[f64]| -> Vec<Word> {
            let words = shown.iter().map(|shown| Word::said("/settled", *shown));
            words.collect()
        };
        assert!(one_on_screen("this one", &settled(&[0.0, 1.0, 0.0])).is_ok());
        assert!(one_on_screen("this one", &settled(&[1.0, 1.0, 1.0])).is_err());
        assert!(one_on_screen("this one", &settled(&[0.0, 0.0])).is_err());
    }

    #[test]
    fn what_is_not_understood_is_refused() {
        assert!(parse("--against").is_err());
        assert!(parse("--quick").is_err());
    }
}
